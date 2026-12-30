use std::sync::Arc;
use tokio_util::task::TaskTracker;

use crate::ApiConfig;

/// Shared by every handler. Cheap to clone: everything inside is reference counted.
#[derive(Clone)]
pub struct AppState {
    pub config: Arc<ApiConfig>,
    /// Background work spawned by handlers. `serve` waits for it on shutdown.
    pub tasks: TaskTracker,
}
