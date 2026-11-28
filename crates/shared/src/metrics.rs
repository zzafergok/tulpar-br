use std::sync::OnceLock;

use metrics_exporter_prometheus::{PrometheusBuilder, PrometheusHandle};

static PROMETHEUS_HANDLE: OnceLock<PrometheusHandle> = OnceLock::new();

#[derive(Debug, thiserror::Error)]
pub enum MetricsError {
    #[error("failed to install prometheus recorder: {0}")]
    Recorder(String),
}

pub fn init_metrics() -> Result<PrometheusHandle, MetricsError> {
    if let Some(handle) = PROMETHEUS_HANDLE.get() {
        return Ok(handle.clone());
    }

    let handle = PrometheusBuilder::new()
        .install_recorder()
        .map_err(|err| MetricsError::Recorder(err.to_string()))?;

    let _ = PROMETHEUS_HANDLE.set(handle.clone());
    Ok(handle)
}

pub fn record_http_request(method: &str, path: &str, status: u16, elapsed_secs: f64) {
    let status_label = status.to_string();
    metrics::counter!(
        "http_requests_total",
        "method" => method.to_owned(),
        "path" => path.to_owned(),
        "status" => status_label
    )
    .increment(1);
    metrics::histogram!(
        "http_request_duration_seconds",
        "method" => method.to_owned(),
        "path" => path.to_owned()
    )
    .record(elapsed_secs);
}
