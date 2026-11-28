mod jobs;

use std::sync::Arc;
use std::time::Duration;

use apalis::prelude::{Monitor, WorkerBuilder};
use secrecy::ExposeSecret as _;
use tokio::sync::watch;
use tulpar_application::ports::mailer::Mailer;
use tulpar_infrastructure::mail::console::ConsoleMailer;
use tulpar_infrastructure::mail::smtp::SmtpMailer;
use tulpar_infrastructure::persistence::outbox_repo::PgOutboxRepository;
use tulpar_infrastructure::persistence::session_repo::PgSessionRepository;
use tulpar_infrastructure::queue::apalis::ApalisJobQueue;

use crate::jobs::cleanup_expired_sessions::run_cleanup;
use crate::jobs::outbox_publisher::run_outbox_tick;
use crate::jobs::send_email::{WorkerMailContext, handle_background_job};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let settings = tulpar_shared::config::load()?;
    let _telemetry = tulpar_shared::telemetry::init(&settings)?;
    let pool = tulpar_infrastructure::persistence::pool::connect(&settings.database).await?;

    let mailer: Arc<dyn Mailer> = if settings.smtp.enabled {
        Arc::new(SmtpMailer::new(&settings.smtp)?)
    } else {
        Arc::new(ConsoleMailer)
    };

    let queue = ApalisJobQueue::connect(settings.redis.url.expose_secret()).await?;
    let mail_ctx = WorkerMailContext { mailer };
    let session_repo = PgSessionRepository::new(pool.clone());
    let outbox_repo = PgOutboxRepository::new(pool.clone());

    let (shutdown_tx, mut shutdown_rx) = watch::channel(false);

    let maintenance_task = tokio::spawn(async move {
        let mut interval = tokio::time::interval(Duration::from_secs(15));
        loop {
            tokio::select! {
                _ = interval.tick() => {
                    run_outbox_tick(&outbox_repo).await;
                    run_cleanup(&session_repo).await;
                }
                _ = shutdown_rx.changed() => {
                    if *shutdown_rx.borrow() {
                        break;
                    }
                }
            }
        }
    });

    tracing::info!("tulpar-worker running");
    Monitor::new()
        .register(move |index| {
            WorkerBuilder::new(format!("tulpar-email-worker-{index}"))
                .backend(queue.storage_clone())
                .data(mail_ctx.clone())
                .build(handle_background_job)
        })
        .run_with_signal(async move {
            shutdown_signal().await;
            let _ = shutdown_tx.send(true);
            Ok(())
        })
        .await?;

    let _ = maintenance_task.await;
    pool.close().await;
    tracing::info!("tulpar-worker drained and stopped");
    Ok(())
}

async fn shutdown_signal() {
    let ctrl_c = async {
        let _ = tokio::signal::ctrl_c().await;
    };

    #[cfg(unix)]
    let term = async {
        if let Ok(mut sig) =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
        {
            sig.recv().await;
        }
    };

    #[cfg(not(unix))]
    let term = std::future::pending::<()>();

    tokio::select! {
        () = ctrl_c => {},
        () = term => {},
    }
}
