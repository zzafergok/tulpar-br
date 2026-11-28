#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::fs;
use std::path::PathBuf;

use clap::{Parser, Subcommand};
use secrecy::SecretString;
use tulpar_application::ports::password_hasher::PasswordHasher as _;
use tulpar_domain::common::display_name::DisplayName;
use tulpar_domain::common::email::Email;
use tulpar_domain::common::ids::UserId;
use tulpar_domain::common::password::RawPassword;
use tulpar_domain::user::entity::{NewUser, Role};
use tulpar_domain::user::repository::UserRepository as _;
use tulpar_infrastructure::persistence::user_repo::PgUserRepository;
use tulpar_infrastructure::security::argon2_hasher::Argon2Hasher;

#[derive(Debug, Parser)]
#[command(name = "tulpar-cli", about = "Administrative CLI for TULPAR-BR")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Run pending PostgreSQL migrations
    Migrate,
    /// Seed demo & admin accounts idempotently
    Seed,
    /// Create an admin account interactively via args
    CreateAdmin {
        #[arg(long)]
        email: String,
        #[arg(long)]
        password: String,
        #[arg(long, default_value = "Tulpar Admin")]
        display_name: String,
    },
    /// Export `OpenAPI` JSON schema to file
    OpenapiExport {
        #[arg(long, default_value = "docs/api/openapi.json")]
        out: PathBuf,
    },
    /// Verify database connectivity (used as Docker HEALTHCHECK)
    Healthcheck,
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::OpenapiExport { out } => {
            if let Some(parent) = out.parent() {
                fs::create_dir_all(parent)?;
            }
            let json = serde_json::to_string_pretty(&tulpar_api::openapi::document())?;
            fs::write(&out, json)?;
            println!("Exported OpenAPI spec to {}", out.display());
        }
        Commands::Migrate => {
            let settings = tulpar_shared::config::load()?;
            let pool =
                tulpar_infrastructure::persistence::pool::connect(&settings.database).await?;
            sqlx::migrate!("../../migrations").run(&pool).await?;
            pool.close().await;
            println!("Migrations applied successfully");
        }
        Commands::Seed => {
            let settings = tulpar_shared::config::load()?;
            let pool =
                tulpar_infrastructure::persistence::pool::connect(&settings.database).await?;
            let repo = PgUserRepository::new(pool.clone());
            let hasher = Argon2Hasher;
            let pw_hash = hasher.hash(SecretString::from("Password123!")).await?;

            for (email_raw, name_raw, role) in [
                ("demo@tulpar.dev", "Zafer Demo", Role::User),
                ("admin@tulpar.dev", "Tulpar Admin", Role::Admin),
            ] {
                let email = Email::parse(email_raw)?;
                if repo.find_by_email(&email).await?.is_none() {
                    let user = repo
                        .create(NewUser {
                            id: UserId::new(),
                            email,
                            password_hash: pw_hash.clone(),
                            display_name: DisplayName::parse(name_raw)?,
                            role,
                        })
                        .await?;
                    repo.mark_email_verified(user.id).await?;
                }
            }
            pool.close().await;
            println!("Seeded demo@tulpar.dev and admin@tulpar.dev");
        }
        Commands::CreateAdmin {
            email,
            password,
            display_name,
        } => {
            let settings = tulpar_shared::config::load()?;
            let pool =
                tulpar_infrastructure::persistence::pool::connect(&settings.database).await?;
            let repo = PgUserRepository::new(pool.clone());
            let email = Email::parse(email)?;
            let raw_pw = RawPassword::parse(password)?;
            let pw_hash = Argon2Hasher
                .hash(SecretString::from(raw_pw.as_str().to_owned()))
                .await?;
            let user = repo
                .create(NewUser {
                    id: UserId::new(),
                    email,
                    password_hash: pw_hash,
                    display_name: DisplayName::parse(display_name)?,
                    role: Role::Admin,
                })
                .await?;
            repo.mark_email_verified(user.id).await?;
            pool.close().await;
            println!("Created admin user {}", user.id);
        }
        Commands::Healthcheck => {
            let settings = tulpar_shared::config::load()?;
            let pool =
                tulpar_infrastructure::persistence::pool::connect(&settings.database).await?;
            sqlx::query("SELECT 1").execute(&pool).await?;
            pool.close().await;
            println!("ok");
        }
    }

    Ok(())
}
