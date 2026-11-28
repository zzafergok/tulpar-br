mod composition;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let settings = tulpar_shared::config::load()?;
    let _telemetry = tulpar_shared::telemetry::init(&settings)?;
    let pool = tulpar_infrastructure::persistence::pool::connect(&settings.database).await?;

    if settings.app.auto_migrate {
        sqlx::migrate!("../../migrations").run(&pool).await?;
    }

    let host = settings.app.host.clone();
    let port = settings.app.port;
    let state = composition::build_state(settings, pool.clone()).await?;
    let app = tulpar_api::router::build(state);

    let listener = tokio::net::TcpListener::bind((host.as_str(), port)).await?;
    tracing::info!(addr = %listener.local_addr()?, "tulpar-server listening");

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await?;

    pool.close().await;
    tracing::info!("tulpar-server drained and stopped");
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

    tracing::info!("shutdown signal received");
}
