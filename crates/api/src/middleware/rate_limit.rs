use std::sync::Arc;

use axum::Router;
use tower_governor::GovernorLayer;
use tower_governor::governor::GovernorConfigBuilder;
use tower_governor::key_extractor::GlobalKeyExtractor;

pub fn apply_rate_limit(router: Router, per_second: u64, burst_size: u32) -> Router {
    let config = GovernorConfigBuilder::default()
        .per_second(per_second.max(1))
        .burst_size(burst_size.max(1))
        .key_extractor(GlobalKeyExtractor)
        .finish();

    match config {
        Some(cfg) => router.layer(GovernorLayer::new(Arc::new(cfg))),
        None => router,
    }
}
