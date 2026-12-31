use std::{error::Error, fmt};

use axum::{
    Json,
    http::StatusCode,
    response::{IntoResponse, Response},
};
use serde::Serialize;

/// An API error with a generic public message and a stable machine code. Diagnostic context is
/// logged where the error is built, for server errors only.
#[derive(Debug)]
pub struct ApiError {
    status: StatusCode,
    source: Option<Box<dyn Error + Send + Sync>>,
}

impl ApiError {
    /// An error whose public message is the status's canonical reason. Only 5xx statuses are
    /// logged; `log` adds diagnostic context to that log line.
    ///
    /// ```
    /// use axum::{http::StatusCode, response::IntoResponse};
    /// use smobot::api::ApiError;
    ///
    /// let error = ApiError::from_status(StatusCode::NOT_FOUND, Some("example missing"));
    /// assert_eq!(error.to_string(), "Not Found");
    /// assert_eq!(error.into_response().status(), StatusCode::NOT_FOUND);
    /// ```
    pub fn from_status(status: StatusCode, log: Option<&str>) -> Self {
        if status.is_server_error() {
            tracing::error!(status = status.as_u16(), detail = log, "API request failed");
        }
        Self {
            status,
            source: None,
        }
    }

    /// Logs an internal error and keeps its source without exposing it to clients.
    ///
    /// ```
    /// use axum::http::StatusCode;
    ///
    /// let error = smobot::api::ApiError::internal(std::io::Error::other("backend details"));
    /// assert_eq!(error.status(), StatusCode::INTERNAL_SERVER_ERROR);
    /// assert_eq!(error.to_string(), "Internal Server Error");
    /// ```
    pub fn internal(source: impl Error + Send + Sync + 'static) -> Self {
        tracing::error!(status = 500, error = ?source, "API request failed");
        Self {
            status: StatusCode::INTERNAL_SERVER_ERROR,
            source: Some(Box::new(source)),
        }
    }

    pub fn status(&self) -> StatusCode {
        self.status
    }

    /// Generic public text.
    pub fn message(&self) -> &'static str {
        self.status.canonical_reason().unwrap_or("Request Failed")
    }

    /// Stable machine code.
    pub fn code(&self) -> &'static str {
        match self.status {
            StatusCode::BAD_REQUEST => "bad_request",
            StatusCode::UNAUTHORIZED => "unauthorized",
            StatusCode::FORBIDDEN => "forbidden",
            StatusCode::NOT_FOUND => "not_found",
            StatusCode::CONFLICT => "conflict",
            StatusCode::PAYLOAD_TOO_LARGE => "payload_too_large",
            StatusCode::UNSUPPORTED_MEDIA_TYPE => "unsupported_media_type",
            StatusCode::UNPROCESSABLE_ENTITY => "unprocessable_entity",
            StatusCode::TOO_MANY_REQUESTS => "too_many_requests",
            StatusCode::INTERNAL_SERVER_ERROR => "internal_error",
            StatusCode::BAD_GATEWAY => "bad_gateway",
            StatusCode::SERVICE_UNAVAILABLE => "service_unavailable",
            StatusCode::GATEWAY_TIMEOUT => "gateway_timeout",
            _ => "http_error",
        }
    }
}

impl fmt::Display for ApiError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl Error for ApiError {
    fn source(&self) -> Option<&(dyn Error + 'static)> {
        self.source.as_deref().map(|source| source as &dyn Error)
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        let body = ErrorResponse {
            error: ErrorBody {
                code: self.code().to_owned(),
                message: self.message().to_owned(),
            },
        };
        (self.status, Json(body)).into_response()
    }
}

/// Body of every error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct ErrorResponse {
    error: ErrorBody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
struct ErrorBody {
    /// Stable machine-readable code, e.g. `not_found`.
    code: String,
    /// Generic human-readable text. Never contains internal details.
    message: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn error_response_shape_is_stable() {
        let body = ErrorResponse {
            error: ErrorBody {
                code: "not_found".to_owned(),
                message: "Not Found".to_owned(),
            },
        };
        assert_eq!(
            serde_json::to_string(&body).unwrap(),
            r#"{"error":{"code":"not_found","message":"Not Found"}}"#
        );
    }
}
