use axum::{
  Json, Router,
  routing::{get, post},
};

use serde::Serialize;

use tower_serve_static::{ServeFile, include_file};

use testset::{PathingMapTest, all_maps};

mod runner;
use crate::runner::StudioResult::{Fail, Win};
use crate::runner::run_astars;

#[derive(Serialize)]
struct SendableTest {
  name: String,
  delim: String,
  content: String,
}

#[tokio::main]
async fn main() {
  let app = Router::new()
    .route_service("/", ServeFile::new(include_file!("/frontend/index.html")))
    .route("/example-maps", get(example_maps_handler))
    .route("/find-me-a-path", post(pathfinding_handler));

  let port_num = 3000;
  let listener = tokio::net::TcpListener::bind(format!("0.0.0.0:{port_num}")).await.unwrap();
  println!("Pathfinding server running on port {port_num}");
  axum::serve(listener, app).await.unwrap();
}

async fn example_maps_handler() -> Json<Vec<SendableTest>> {
  let sendables: Vec<SendableTest> = all_maps()
    .iter()
    .enumerate()
    .map(|(i, PathingMapTest { mapstring, .. })| SendableTest {
      name: format!("Example #{:?}", i + 1),
      delim: mapstring.delim.clone(),
      content: mapstring.contents.clone(),
    })
    .collect();

  Json(sendables)
}

async fn pathfinding_handler(body: String) -> String {
  let result = run_astars(&body).await;
  match result {
    Win { pmap, timing_opts } => {
      let timings: Vec<_> =
        timing_opts.iter().map(|topt| topt.map_or("-1".to_string(), |t| t.to_string())).collect();
      format!("0,{},{}", timings.join("&"), pmap.as_string())
    },
    Fail { pmap } => format!("1,{}", pmap.as_string()),
  }
}
