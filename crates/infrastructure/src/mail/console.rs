use tulpar_application::error::PortError;
use tulpar_application::ports::mailer::{MailMessage, Mailer};

#[derive(Debug, Clone, Copy, Default)]
pub struct ConsoleMailer;

#[async_trait::async_trait]
impl Mailer for ConsoleMailer {
    async fn send(&self, message: MailMessage) -> Result<(), PortError> {
        tracing::info!(to = %message.to, subject = %message.subject, "console mail dispatched");
        Ok(())
    }
}
