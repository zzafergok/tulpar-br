use std::time::Duration;

use secrecy::ExposeSecret as _;
use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use tulpar_shared::config::DatabaseSettings;

pub async fn connect(settings: &DatabaseSettings) -> anyhow::Result<PgPool> {
    let timeout_val = settings.statement_timeout_ms.to_string();
    let pool = PgPoolOptions::new()
        .max_connections(settings.max_connections)
        .min_connections(settings.min_connections)
        .acquire_timeout(Duration::from_secs(settings.acquire_timeout_secs))
        .idle_timeout(Duration::from_secs(settings.idle_timeout_secs))
        .after_connect(move |conn, _meta| {
            let val = timeout_val.clone();
            Box::pin(async move {
                sqlx::query("SELECT set_config('statement_timeout', $1, false)")
                    .bind(val)
                    .execute(conn)
                    .await?;
                Ok(())
            })
        })
        .connect(settings.url.expose_secret())
        .await?;

    Ok(pool)
}
