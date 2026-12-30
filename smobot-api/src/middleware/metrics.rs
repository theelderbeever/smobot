//! Request count and latency by method, matched route and status. Installed with
//! `route_layer`, so the matched route template (not the raw path) is the label. Timeouts are
//! applied inside this layer, so a timed-out request is recorded with its `408`
//! (or `DEADLINE_EXCEEDED`) response.

use std::time::Instant;

use axum::{
    extract::{MatchedPath, Request},
    middleware::Next,
    response::Response,
};

pub async fn track(request: Request, next: Next) -> Response {
    let mut recorder = Recorder {
        start: Instant::now(),
        method: request.method().as_str().to_owned(),
        route: request
            .extensions()
            .get::<MatchedPath>()
            .map_or_else(|| "unmatched".to_owned(), |path| path.as_str().to_owned()),
        status: None,
    };
    let response = next.run(request).await;
    recorder.status = Some(response.status().as_u16().to_string());
    response
}

/// Records on drop, so a request whose future is dropped before it responds (the client
/// disconnected) is still counted.
struct Recorder {
    start: Instant,
    method: String,
    route: String,
    status: Option<String>,
}

/// nginx's "client closed request": the client went away before a response was ready.
const CLIENT_CLOSED_REQUEST: &str = "499";

impl Drop for Recorder {
    fn drop(&mut self) {
        let status = self
            .status
            .take()
            .unwrap_or_else(|| CLIENT_CLOSED_REQUEST.to_owned());
        let method = std::mem::take(&mut self.method);
        let route = std::mem::take(&mut self.route);
        metrics::counter!(
            "http_requests_total",
            "method" => method.clone(),
            "route" => route.clone(),
            "status" => status,
        )
        .increment(1);
        metrics::histogram!("http_request_duration_seconds", "method" => method, "route" => route)
            .record(self.start.elapsed().as_secs_f64());
    }
}
