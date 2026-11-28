use std::sync::Arc;

use apalis::prelude::Data;
use tulpar_application::ports::job_queue::BackgroundJob;
use tulpar_application::ports::mailer::{MailMessage, Mailer};

#[derive(Clone)]
pub struct WorkerMailContext {
    pub mailer: Arc<dyn Mailer>,
}

pub async fn handle_background_job(
    job: BackgroundJob,
    ctx: Data<WorkerMailContext>,
) -> Result<(), anyhow::Error> {
    match job {
        BackgroundJob::SendWelcomeEmail {
            user_id,
            email,
            display_name,
        } => {
            ctx.mailer
                .send(MailMessage {
                    to: email,
                    subject: String::from("Welcome to TULPAR-BR"),
                    text_body: format!("Hi {display_name}, your account ({user_id}) is ready."),
                })
                .await?;
        }
        BackgroundJob::SendPasswordResetEmail { email, reset_token } => {
            ctx.mailer
                .send(MailMessage {
                    to: email,
                    subject: String::from("Reset your TULPAR-BR password"),
                    text_body: format!("Use this one-time token: {reset_token}"),
                })
                .await?;
        }
    }
    Ok(())
}
