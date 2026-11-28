use tulpar_infrastructure::persistence::session_repo::PgSessionRepository;

pub async fn run_cleanup(repo: &PgSessionRepository) {
    match repo.cleanup_expired().await {
        Ok(removed) if removed > 0 => {
            tracing::info!(removed, "cleaned up expired/revoked sessions");
        }
        Ok(_) => {}
        Err(err) => {
            tracing::warn!(error = %err, "session cleanup failed");
        }
    }
}
