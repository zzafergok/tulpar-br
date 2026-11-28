use std::fmt;

use lettre::message::header::ContentType;
use lettre::{AsyncSmtpTransport, AsyncTransport as _, Message, Tokio1Executor};
use tulpar_application::error::PortError;
use tulpar_application::ports::mailer::{MailMessage, Mailer};
use tulpar_shared::config::SmtpSettings;

#[derive(Clone)]
pub struct SmtpMailer {
    from: String,
    transport: AsyncSmtpTransport<Tokio1Executor>,
}

impl fmt::Debug for SmtpMailer {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpMailer")
            .field("from", &self.from)
            .finish_non_exhaustive()
    }
}

impl SmtpMailer {
    pub fn new(settings: &SmtpSettings) -> anyhow::Result<Self> {
        let transport = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)
            .port(settings.port)
            .build();
        Ok(Self {
            from: settings.from.clone(),
            transport,
        })
    }
}

#[async_trait::async_trait]
impl Mailer for SmtpMailer {
    async fn send(&self, message: MailMessage) -> Result<(), PortError> {
        let email = Message::builder()
            .from(
                self.from
                    .parse()
                    .map_err(|e| PortError::Mail(format!("invalid from address: {e}")))?,
            )
            .to(message
                .to
                .parse()
                .map_err(|e| PortError::Mail(format!("invalid recipient: {e}")))?)
            .subject(message.subject)
            .header(ContentType::TEXT_PLAIN)
            .body(message.text_body)
            .map_err(|e| PortError::Mail(e.to_string()))?;

        self.transport
            .send(email)
            .await
            .map_err(|e| PortError::Mail(e.to_string()))?;
        Ok(())
    }
}
