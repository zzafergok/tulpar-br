use std::sync::Arc;

use tulpar_domain::audit::repository::AuditRepository;
use tulpar_domain::auth::repository::SessionRepository;
use tulpar_domain::common::error::RepoError;
use tulpar_domain::user::repository::UserRepository;

use crate::ports::outbox::OutboxRepository;

pub trait TransactionRepos: Send + Sync {
    fn users(&self) -> &dyn UserRepository;
    fn sessions(&self) -> &dyn SessionRepository;
    fn audits(&self) -> &dyn AuditRepository;
    fn outbox(&self) -> &dyn OutboxRepository;
}

pub type TxCallback<'a, T> = Box<
    dyn FnOnce(
            &dyn TransactionRepos,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<Output = Result<T, crate::error::AppServiceError>>
                    + Send
                    + '_,
            >,
        > + Send
        + 'a,
>;

#[async_trait::async_trait]
pub trait UnitOfWork: Send + Sync {
    async fn run_json(
        &self,
        f: Box<
            dyn for<'a> FnOnce(
                    &'a dyn TransactionRepos,
                ) -> std::pin::Pin<
                    Box<
                        dyn std::future::Future<
                                Output = Result<serde_json::Value, crate::error::AppServiceError>,
                            > + Send
                            + 'a,
                    >,
                > + Send,
        >,
    ) -> Result<serde_json::Value, crate::error::AppServiceError>;

    async fn ping(&self) -> Result<(), RepoError>;
}

pub async fn run_in_tx<T, F>(
    uow: &Arc<dyn UnitOfWork>,
    f: F,
) -> Result<T, crate::error::AppServiceError>
where
    T: serde::Serialize + serde::de::DeserializeOwned + Send + 'static,
    F: for<'a> FnOnce(
            &'a dyn TransactionRepos,
        ) -> std::pin::Pin<
            Box<
                dyn std::future::Future<Output = Result<T, crate::error::AppServiceError>>
                    + Send
                    + 'a,
            >,
        > + Send
        + 'static,
{
    let val = uow
        .run_json(Box::new(move |repos| {
            Box::pin(async move {
                let res = f(repos).await?;
                serde_json::to_value(res)
                    .map_err(|e| crate::error::AppServiceError::Internal(e.to_string()))
            })
        }))
        .await?;
    serde_json::from_value(val).map_err(|e| crate::error::AppServiceError::Internal(e.to_string()))
}
