//! Readings posted by a Smobot, exported as gauges labelled with the device `id`.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{Router, http::StatusCode, routing::post};
use serde::Deserialize;

use super::extract::{Json, Path};

/// What the firmware sends for a food probe that isn't plugged in.
const PROBE_UNPLUGGED: f64 = 999.0;

/// `POST /api/datapoint/{id}` body. Field names are the firmware's.
#[derive(Debug, Clone, PartialEq, Deserialize)]
struct Datapoint {
    /// Grill temperature.
    grl: f64,
    /// Target grill temperature.
    set: f64,
    /// Food probes.
    fd1: Option<f64>,
    fd2: Option<f64>,
    /// `set - grl`.
    err: Option<f64>,
    /// Damper opening.
    dpr: Option<f64>,
    p: Option<f64>,
    i: Option<f64>,
    d: Option<f64>,
    kp: Option<f64>,
    ki: Option<f64>,
    kd: Option<f64>,
    /// Meaning unknown, as are `ds`, `sot` and `flg`.
    ld: Option<f64>,
    ds: Option<f64>,
    sot: Option<f64>,
    flg: Option<f64>,
}

pub fn router() -> Router {
    Router::new().route("/datapoint/{id}", post(create))
}

async fn create(Path(id): Path<u64>, Json(datapoint): Json<Datapoint>) -> StatusCode {
    record(&id.to_string(), &datapoint);
    StatusCode::OK
}

fn record(id: &str, datapoint: &Datapoint) {
    let gauges = [
        ("smobot_grill_temperature", Some(datapoint.grl)),
        ("smobot_setpoint_temperature", Some(datapoint.set)),
        ("smobot_temperature_error", datapoint.err),
        ("smobot_damper_percent", datapoint.dpr),
        ("smobot_pid_p", datapoint.p),
        ("smobot_pid_i", datapoint.i),
        ("smobot_pid_d", datapoint.d),
        ("smobot_pid_kp", datapoint.kp),
        ("smobot_pid_ki", datapoint.ki),
        ("smobot_pid_kd", datapoint.kd),
        ("smobot_ld", datapoint.ld),
        ("smobot_ds", datapoint.ds),
        ("smobot_sot", datapoint.sot),
        ("smobot_flags", datapoint.flg),
    ];
    for (name, value) in gauges {
        if let Some(value) = value {
            metrics::gauge!(name, "id" => id.to_owned()).set(value);
        }
    }

    for (probe, value) in [("1", datapoint.fd1), ("2", datapoint.fd2)] {
        if let Some(value) = value {
            // `NaN` stops an unplugged probe showing its last reading until the gauge idles out.
            let value = if value == PROBE_UNPLUGGED {
                f64::NAN
            } else {
                value
            };
            metrics::gauge!("smobot_probe_temperature", "id" => id.to_owned(), "probe" => probe)
                .set(value);
        }
    }

    metrics::counter!("smobot_datapoints_total", "id" => id.to_owned()).increment(1);
    // Gauges keep their last value until `metrics.gauge_idle_timeout`; this shows how old they are.
    if let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) {
        metrics::gauge!("smobot_last_datapoint_timestamp_seconds", "id" => id.to_owned())
            .set(now.as_secs_f64());
    }
}

#[cfg(test)]
mod tests {
    use metrics_exporter_prometheus::PrometheusBuilder;

    use super::*;

    #[test]
    fn readings_become_labelled_gauges() {
        let recorder = PrometheusBuilder::new().build_recorder();
        // Captured from a real device.
        let datapoint: Datapoint = serde_json::from_str(
            r#"{"time":"00:00:00","grl":307,"fd1":48,"fd2":999,"err":43,"p":47,"i":45,"d":0,"dpr":93,"ld":1,"set":350,"ds":1,"sot":0,"kp":110,"ki":50,"kd":100,"flg":70}"#,
        )
        .unwrap();
        metrics::with_local_recorder(&recorder, || record("12709560", &datapoint));

        let output = recorder.handle().render();
        for line in [
            r#"smobot_grill_temperature{id="12709560"} 307"#,
            r#"smobot_setpoint_temperature{id="12709560"} 350"#,
            r#"smobot_temperature_error{id="12709560"} 43"#,
            r#"smobot_damper_percent{id="12709560"} 93"#,
            r#"smobot_probe_temperature{id="12709560",probe="1"} 48"#,
            r#"smobot_probe_temperature{id="12709560",probe="2"} NaN"#,
            r#"smobot_datapoints_total{id="12709560"} 1"#,
        ] {
            assert!(
                output.lines().any(|l| l == line),
                "missing {line} in:\n{output}"
            );
        }
    }
}
