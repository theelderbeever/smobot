//! Runs the real server on an ephemeral port (`127.0.0.1:0`) and talks to it over HTTP. Every
//! store handle is built without connecting, so this needs no external services.

#![allow(clippy::unwrap_used)]

use std::sync::Arc;

use serde_json::json;
use smobot_api::{ApiConfig, AppState, serve};
use tokio_util::{sync::CancellationToken, task::TaskTracker};

fn config() -> ApiConfig {
    let config = json!({ "bind": "127.0.0.1:0", "request_timeout": "5s" });
    serde_json::from_value(config).unwrap()
}

fn state() -> AppState {
    let config = config();
    AppState {
        config: Arc::new(config),
        tasks: TaskTracker::new(),
    }
}

#[tokio::test]
async fn serves_on_an_ephemeral_port() {
    let shutdown = CancellationToken::new();
    let server = serve(state(), shutdown.clone()).await.unwrap();
    let base = format!("http://{}", server.local_addr());
    let client = smobot_core::tls::http_client().unwrap();

    let health = client.get(format!("{base}/healthz")).send().await.unwrap();
    assert_eq!(health.status().as_u16(), 200);

    // Captured from a real device, which speaks HTTP/1.0.
    let body = r#"{"time":"00:00:00","grl":307,"fd1":48,"fd2":999,"err":43,"p":47,"i":45,"d":0,"dpr":93,"ld":1,"set":350,"ds":1,"sot":0,"kp":110,"ki":50,"kd":100,"flg":70}"#;
    let response = client
        .post(format!("{base}/api/datapoint/12709560"))
        .version(reqwest::Version::HTTP_10)
        .header("content-type", "application/json")
        .body(body)
        .send()
        .await
        .unwrap();
    assert_eq!(response.status().as_u16(), 200);

    shutdown.cancel();
    server.wait().await.unwrap();
}
