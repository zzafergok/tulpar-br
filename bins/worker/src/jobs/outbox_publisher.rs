use tulpar_application::ports::outbox::OutboxRepository as _;
use tulpar_infrastructure::persistence::outbox_repo::PgOutboxRepository;

pub async fn run_outbox_tick(repo: &PgOutboxRepository) {
    match repo.fetch_pending(50).await {
        Ok(events) => {
            for event in events {
                tracing::info!(
                    outbox_id = %event.id,
                    event_type = %event.event_type,
                    "published transactional outbox event"
                );
                if let Err(err) = repo.mark_processed(event.id).await {
                    tracing::warn!(error = %err, outbox_id = %event.id, "failed to mark outbox processed");
                }
            }
        }
        Err(err) => {
            tracing::warn!(error = %err, "failed to poll outbox");
        }
    }
}
