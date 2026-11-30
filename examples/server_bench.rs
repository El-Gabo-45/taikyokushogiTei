// Benchmarks/tools: panic-on-failure is intentional for a diagnostic.
#![allow(clippy::unwrap_used, clippy::expect_used, clippy::cast_precision_loss)]

//! In-process HTTP benchmark for the same Axum router exercised by
//! `tests/server_api.rs`. This isolates routing/serialization and the real
//! blocking search path without network or TCP variability.
//!
//! Run with: `cargo run --release --example server_bench -- [iterations]`.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request};
use http_body_util::BodyExt;
use std::time::Instant;
use taikyokushogi::server::{build_router, new_state};
use tower::ServiceExt;

async fn bench<F, Fut>(iterations: u32, mut request: F) -> f64
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = ()>,
{
    for _ in 0..8 {
        request().await;
    }
    let started = Instant::now();
    for _ in 0..iterations {
        request().await;
    }
    started.elapsed().as_secs_f64() * 1e6 / f64::from(iterations)
}

async fn get(app: &Router, uri: &'static str) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri(uri)
                .body(Body::empty())
                .expect("valid GET request"),
        )
        .await
        .expect("router call failed");
    assert!(response.status().is_success());
    let _ = response
        .into_body()
        .collect()
        .await
        .expect("response body failed");
}

async fn search(app: &Router) {
    let response = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/api/search")
                .header("content-type", "application/json")
                .body(Body::from(r#"{"depth":1,"time_limit":5000}"#))
                .expect("valid search request"),
        )
        .await
        .expect("router call failed");
    assert!(response.status().is_success());
    let _ = response
        .into_body()
        .collect()
        .await
        .expect("response body failed");
}

#[tokio::main(flavor = "multi_thread", worker_threads = 2)]
async fn main() {
    let iterations = std::env::args()
        .nth(1)
        .map_or(20, |value| {
            value.parse::<u32>().expect("iterations must be an integer")
        })
        .max(1);
    let app = build_router(new_state());

    println!("simd backend: {}", taikyokushogi::nnue::simd_backend());
    println!(
        "api health: {:.3} us/call",
        bench(iterations, || get(&app, "/api/health")).await
    );
    println!(
        "api debug: {:.3} us/call",
        bench(iterations, || get(&app, "/api/debug")).await
    );
    println!(
        "api search depth1: {:.3} us/call",
        bench(iterations, || search(&app)).await
    );
}
