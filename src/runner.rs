use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tokio::task::spawn_blocking;

use pf_core::interpreter::PathingMapString;
use pf_core::pathingmap::PathingMap;
use pf_core::status::RunResult::{FailedRun, SuccessfulRun};

use astar::astar::run;
use astar::heuristic::Heuristic::{self, Dijkstra, Euclidean, Manhattan};

pub enum StudioResult {
  Win { pmap: PathingMap, timing_opts: Vec<Option<usize>> },
  Fail { pmap: PathingMap },
}

struct Result {
  heuristic: Heuristic,
  pmap: PathingMap,
  duration_opt: Option<Duration>,
}

const HEURISTICS: [Heuristic; 3] = [Euclidean, Manhattan, Dijkstra];

pub async fn run_astars(ascii_map: &str) -> StudioResult {
  let purified_ascii = ascii_map.replace('\n', "");
  let pms_arc = Arc::new(PathingMapString { contents: purified_ascii, delim: "|".to_string() });

  let num_attempts = 1000 * HEURISTICS.len();

  let handles = (0..num_attempts)
    .map(|i| {
      let pms = Arc::clone(&pms_arc);
      spawn_blocking(move || {
        let heuristic = HEURISTICS[i % HEURISTICS.len()].clone();

        let start = Instant::now();
        let (run_result, step_data) = run(&pms, heuristic.clone());
        let elapsed = start.elapsed();

        let duration_opt = match run_result {
          FailedRun => None,
          SuccessfulRun => Some(elapsed),
        };
        Result { heuristic, pmap: step_data.pathing_map, duration_opt }
      })
    })
    .collect::<Vec<_>>();

  let mut results = Vec::new();

  for handle in handles {
    let result = handle.await.unwrap();
    results.push(result);
  }

  if results.iter().any(|result| result.duration_opt.is_some()) {
    let (exemplar, timing_opts) = gather_stats(results, num_attempts);
    StudioResult::Win { pmap: exemplar, timing_opts }
  } else {
    let pmap = results.into_iter().next().expect("There had to be at least one result").pmap;
    StudioResult::Fail { pmap }
  }
}

fn gather_stats(results: Vec<Result>, num_attempts: usize) -> (PathingMap, Vec<Option<usize>>) {
  #[derive(Clone)]
  struct Candidate {
    heuristic: Heuristic,
    time: usize,
  }

  let mut times: HashMap<Heuristic, usize> = HashMap::new();
  let mut exemplars: HashMap<Heuristic, PathingMap> = HashMap::new();

  for Result { heuristic, pmap, duration_opt } in results {
    if let Some(duration) = duration_opt {
      let d = duration.as_nanos() as usize;
      times.entry(heuristic.clone()).and_modify(|time| *time += d).or_insert(d);
    }
    exemplars.entry(heuristic).or_insert(pmap);
  }

  let mut fastest_opt: Option<Candidate> = None;
  let mut timing_opts: Vec<Option<usize>> = Vec::new();

  for heuristic in HEURISTICS {
    if let Some(sum) = times.get(&heuristic) {
      let average = sum / (num_attempts / HEURISTICS.len());
      if average <= fastest_opt.clone().map_or(usize::MAX, |c| c.time) {
        fastest_opt = Some(Candidate { heuristic, time: average });
      }
      timing_opts.push(Some(average));
    } else {
      timing_opts.push(None);
    }
  }

  let fastest = fastest_opt.expect("There had to be a fastest run.");
  let exemplar = exemplars.remove(&fastest.heuristic).expect("There had to be an exemplar");

  (exemplar, timing_opts)
}
