//! Routes under `/api`, matching the paths the Smobot firmware posts to.

mod datapoint;

use axum::Router;

use crate::AppState;

pub fn router() -> Router<AppState> {
    Router::new().merge(datapoint::router())
}
