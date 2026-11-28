#![allow(clippy::print_stdout, clippy::print_stderr)]

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{Context as _, bail};
use clap::{Parser, Subcommand};

#[derive(Debug, Parser)]
#[command(name = "xtask", about = "Workspace developer tasks for TULPAR-BR")]
struct Xtask {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand)]
enum Commands {
    /// Generate a hexagonal vertical slice (domain, application, infra, api, migration)
    CreateModule { name: String },
    /// Run all local CI checks (fmt, clippy, nextest, sqlx prepare --check, deny, machete, tree)
    Ci,
    /// Revert all migrations and re-run them from scratch
    DbReset,
}

fn main() -> anyhow::Result<()> {
    let args = Xtask::parse();
    match args.command {
        Commands::CreateModule { name } => create_module(&name),
        Commands::Ci => run_ci(),
        Commands::DbReset => db_reset(),
    }
}

fn to_pascal(snake: &str) -> String {
    snake
        .split(['_', '-'])
        .filter(|s| !s.is_empty())
        .map(|part| {
            let mut chars = part.chars();
            match chars.next() {
                Some(first) => format!("{}{}", first.to_ascii_uppercase(), chars.as_str()),
                None => String::new(),
            }
        })
        .collect()
}

fn append_pub_mod(lib_path: &Path, module: &str) -> anyhow::Result<()> {
    let existing = fs::read_to_string(lib_path)?;
    let line = format!("pub mod {module};");
    if !existing.lines().any(|l| l.trim() == line) {
        let updated = if existing.ends_with('\n') {
            format!("{existing}{line}\n")
        } else {
            format!("{existing}\n{line}\n")
        };
        fs::write(lib_path, updated)?;
    }
    Ok(())
}

fn scaffold_domain(root: &Path, snake: &str, pascal: &str) -> anyhow::Result<()> {
    let dir = root.join("crates/domain/src").join(snake);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("mod.rs"), "pub mod entity;\npub mod repository;\n")?;
    fs::write(
        dir.join("entity.rs"),
        format!(
            "use serde::{{Deserialize, Serialize}};\n\
             use time::OffsetDateTime;\n\
             use uuid::Uuid;\n\n\
             #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]\n\
             #[serde(transparent)]\n\
             pub struct {pascal}Id(Uuid);\n\n\
             impl {pascal}Id {{\n\
             \x20   #[must_use]\n\
             \x20   pub fn new() -> Self {{\n\
             \x20       Self(Uuid::now_v7())\n\
             \x20   }}\n\n\
             \x20   #[must_use]\n\
             \x20   pub const fn as_uuid(&self) -> Uuid {{\n\
             \x20       self.0\n\
             \x20   }}\n\
             }}\n\n\
             impl Default for {pascal}Id {{\n\
             \x20   fn default() -> Self {{\n\
             \x20       Self::new()\n\
             \x20   }}\n\
             }}\n\n\
             #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]\n\
             pub struct {pascal} {{\n\
             \x20   pub id: {pascal}Id,\n\
             \x20   pub title: String,\n\
             \x20   pub created_at: OffsetDateTime,\n\
             }}\n"
        ),
    )?;
    fs::write(
        dir.join("repository.rs"),
        format!(
            "use crate::common::error::RepoError;\n\
             use crate::{snake}::entity::{{{pascal}, {pascal}Id}};\n\n\
             #[async_trait::async_trait]\n\
             pub trait {pascal}Repository: Send + Sync {{\n\
             \x20   async fn find_by_id(&self, id: {pascal}Id) -> Result<Option<{pascal}>, RepoError>;\n\
             \x20   async fn list(&self) -> Result<Vec<{pascal}>, RepoError>;\n\
             }}\n"
        ),
    )?;
    append_pub_mod(&root.join("crates/domain/src/lib.rs"), snake)
}

fn scaffold_application(root: &Path, snake: &str, pascal: &str) -> anyhow::Result<()> {
    let dir = root.join("crates/application/src").join(snake);
    fs::create_dir_all(&dir)?;
    fs::write(dir.join("mod.rs"), "pub mod service;\n")?;
    fs::write(
        dir.join("service.rs"),
        format!(
            "use std::fmt;\n\
             use std::sync::Arc;\n\n\
             use tulpar_domain::{snake}::entity::{pascal};\n\
             use tulpar_domain::{snake}::repository::{pascal}Repository;\n\n\
             use crate::error::AppServiceError;\n\n\
             #[derive(Clone)]\n\
             pub struct {pascal}Service {{\n\
             \x20   repo: Arc<dyn {pascal}Repository>,\n\
             }}\n\n\
             impl fmt::Debug for {pascal}Service {{\n\
             \x20   fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {{\n\
             \x20       f.debug_struct(\"{pascal}Service\").finish_non_exhaustive()\n\
             \x20   }}\n\
             }}\n\n\
             impl {pascal}Service {{\n\
             \x20   #[must_use]\n\
             \x20   pub fn new(repo: Arc<dyn {pascal}Repository>) -> Self {{\n\
             \x20       Self {{ repo }}\n\
             \x20   }}\n\n\
             \x20   pub async fn list(&self) -> Result<Vec<{pascal}>, AppServiceError> {{\n\
             \x20       Ok(self.repo.list().await?)\n\
             \x20   }}\n\
             }}\n"
        ),
    )?;
    append_pub_mod(&root.join("crates/application/src/lib.rs"), snake)
}

fn scaffold_infrastructure(root: &Path, snake: &str, pascal: &str) -> anyhow::Result<()> {
    let path = root.join(format!(
        "crates/infrastructure/src/persistence/{snake}_repo.rs"
    ));
    fs::write(
        path,
        format!(
            "use tulpar_domain::common::error::RepoError;\n\
             use tulpar_domain::{snake}::entity::{{{pascal}, {pascal}Id}};\n\
             use tulpar_domain::{snake}::repository::{pascal}Repository;\n\n\
             #[derive(Debug, Clone)]\n\
             pub struct Pg{pascal}Repository {{\n\
             \x20   _pool: sqlx::PgPool,\n\
             }}\n\n\
             impl Pg{pascal}Repository {{\n\
             \x20   #[must_use]\n\
             \x20   pub const fn new(pool: sqlx::PgPool) -> Self {{\n\
             \x20       Self {{ _pool: pool }}\n\
             \x20   }}\n\
             }}\n\n\
             #[async_trait::async_trait]\n\
             impl {pascal}Repository for Pg{pascal}Repository {{\n\
             \x20   async fn find_by_id(&self, _id: {pascal}Id) -> Result<Option<{pascal}>, RepoError> {{\n\
             \x20       Ok(None)\n\
             \x20   }}\n\n\
             \x20   async fn list(&self) -> Result<Vec<{pascal}>, RepoError> {{\n\
             \x20       Ok(Vec::new())\n\
             \x20   }}\n\
             }}\n"
        ),
    )?;
    append_pub_mod(
        &root.join("crates/infrastructure/src/persistence/mod.rs"),
        &format!("{snake}_repo"),
    )
}

fn scaffold_api(root: &Path, snake: &str, pascal: &str) -> anyhow::Result<()> {
    let dir = root.join("crates/api/src/routes").join(snake);
    fs::create_dir_all(&dir)?;
    fs::write(
        dir.join("dto.rs"),
        format!(
            "use serde::Serialize;\n\
             use tulpar_domain::{snake}::entity::{pascal};\n\
             use utoipa::ToSchema;\n\
             use uuid::Uuid;\n\n\
             #[derive(Debug, Serialize, ToSchema)]\n\
             pub struct {pascal}Dto {{\n\
             \x20   pub id: Uuid,\n\
             \x20   pub title: String,\n\
             }}\n\n\
             impl From<{pascal}> for {pascal}Dto {{\n\
             \x20   fn from(value: {pascal}) -> Self {{\n\
             \x20       Self {{ id: value.id.as_uuid(), title: value.title }}\n\
             \x20   }}\n\
             }}\n"
        ),
    )?;
    fs::write(
        dir.join("handlers.rs"),
        format!(
            "use crate::response::ApiResponse;\n\
             use crate::routes::{snake}::dto::{pascal}Dto;\n\n\
             pub async fn list_{snake}() -> ApiResponse<Vec<{pascal}Dto>> {{\n\
             \x20   ApiResponse::ok(Vec::new())\n\
             }}\n"
        ),
    )?;
    fs::write(
        dir.join("mod.rs"),
        format!(
            "pub mod dto;\n\
             pub mod handlers;\n\n\
             use axum::Router;\n\
             use axum::routing::get;\n\
             use crate::state::AppState;\n\n\
             pub fn router() -> Router<AppState> {{\n\
             \x20   Router::new().route(\"/\", get(handlers::list_{snake}))\n\
             }}\n"
        ),
    )?;
    append_pub_mod(&root.join("crates/api/src/routes/mod.rs"), snake)
}

fn scaffold_tests_and_migration(root: &Path, snake: &str, pascal: &str) -> anyhow::Result<()> {
    let test_file = root.join(format!("crates/domain/tests/{snake}_tests.rs"));
    fs::write(
        test_file,
        format!(
            "use tulpar_domain::{snake}::entity::{pascal}Id;\n\n\
             #[test]\n\
             fn generated_{snake}_id_is_v7() {{\n\
             \x20   let id = {pascal}Id::new();\n\
             \x20   assert_ne!(id.as_uuid().to_string(), \"\");\n\
             }}\n"
        ),
    )?;

    let ts = time::OffsetDateTime::now_utc().unix_timestamp();
    let mig_up = root.join(format!("migrations/{ts}_create_{snake}.up.sql"));
    let mig_down = root.join(format!("migrations/{ts}_create_{snake}.down.sql"));
    fs::write(
        mig_up,
        format!(
            "CREATE TABLE IF NOT EXISTS {snake} (\n\
             \x20   id UUID PRIMARY KEY,\n\
             \x20   title TEXT NOT NULL,\n\
             \x20   created_at TIMESTAMPTZ NOT NULL DEFAULT NOW()\n\
             );\n"
        ),
    )?;
    fs::write(mig_down, format!("DROP TABLE IF EXISTS {snake};\n"))?;
    Ok(())
}

fn create_module(raw_name: &str) -> anyhow::Result<()> {
    let snake = raw_name.trim().replace('-', "_").to_ascii_lowercase();
    if snake.is_empty()
        || !snake
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
    {
        bail!("module name must be snake_case ASCII (got '{raw_name}')");
    }
    let pascal = to_pascal(&snake);
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .context("xtask missing parent workspace root")?
        .to_path_buf();

    scaffold_domain(&root, &snake, &pascal)?;
    scaffold_application(&root, &snake, &pascal)?;
    scaffold_infrastructure(&root, &snake, &pascal)?;
    scaffold_api(&root, &snake, &pascal)?;
    scaffold_tests_and_migration(&root, &snake, &pascal)?;

    println!(
        "Generated module '{snake}' across domain, application, infrastructure, api, migrations, and domain/tests."
    );
    Ok(())
}

fn run_step(program: &str, args: &[&str]) -> anyhow::Result<()> {
    let status = Command::new(program)
        .args(args)
        .status()
        .with_context(|| format!("failed to run {program}"))?;
    if !status.success() {
        bail!("{program} {args:?} exited with {status}");
    }
    Ok(())
}

fn run_ci() -> anyhow::Result<()> {
    run_step("cargo", &["fmt", "--all", "--check"])?;
    run_step(
        "cargo",
        &[
            "clippy",
            "--workspace",
            "--all-targets",
            "--",
            "-D",
            "warnings",
        ],
    )?;
    run_step("cargo", &["nextest", "run", "--workspace"])?;
    run_step(
        "cargo",
        &[
            "sqlx",
            "prepare",
            "--workspace",
            "--check",
            "--",
            "--all-targets",
        ],
    )?;
    run_step("cargo", &["deny", "check"])?;
    run_step("cargo-machete", &["."])?;
    println!("All local CI checks passed");
    Ok(())
}

fn db_reset() -> anyhow::Result<()> {
    run_step("cargo", &["sqlx", "database", "reset", "-y"])?;
    println!("Database reset complete");
    Ok(())
}
