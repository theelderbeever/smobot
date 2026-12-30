//! Readings posted by a Smobot, exported as gauges labelled with the device `id`.

use std::time::{SystemTime, UNIX_EPOCH};

use axum::{Router, http::StatusCode, routing::post};
use smobot_api_types::Datapoint;

use crate::{
    AppState,
    extract::{Json, Path},
};

/// What the firmware sends for a food probe that isn't plugged in.
const PROBE_UNPLUGGED: f64 = 999.0;

pub fn router() -> Router<AppState> {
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
