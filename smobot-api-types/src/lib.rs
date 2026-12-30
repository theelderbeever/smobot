//! Request and response bodies of the `smobot` HTTP API, shared by the server and its
//! clients.

use serde::{Deserialize, Serialize};

/// `POST /api/datapoint/{id}` body. Field names are the firmware's.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Datapoint {
    /// Grill temperature.
    pub grl: f64,
    /// Target grill temperature.
    pub set: f64,
    /// Food probes.
    pub fd1: Option<f64>,
    pub fd2: Option<f64>,
    /// `set - grl`.
    pub err: Option<f64>,
    /// Damper opening.
    pub dpr: Option<f64>,
    pub p: Option<f64>,
    pub i: Option<f64>,
    pub d: Option<f64>,
    pub kp: Option<f64>,
    pub ki: Option<f64>,
    pub kd: Option<f64>,
    /// Meaning unknown, as are `ds`, `sot` and `flg`.
    pub ld: Option<f64>,
    pub ds: Option<f64>,
    pub sot: Option<f64>,
    pub flg: Option<f64>,
}

/// Body of every error response.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorResponse {
    pub error: ErrorBody,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ErrorBody {
    /// Stable machine-readable code, e.g. `not_found`.
    pub code: String,
    /// Generic human-readable text. Never contains internal details.
    pub message: String,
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
