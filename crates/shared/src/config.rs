use figment::{
    Figment,
    providers::{Env, Format, Toml},
};
use secrecy::SecretString;
use serde::Deserialize;

#[derive(Debug, Clone, Deserialize)]
pub struct Settings {
    pub app: AppSettings,
    pub database: DatabaseSettings,
    pub redis: RedisSettings,
    pub jwt: JwtSettings,
    pub smtp: SmtpSettings,
    pub s3: S3Settings,
    pub otel: OtelSettings,
}

#[derive(Debug, Clone, Deserialize)]
pub struct AppSettings {
    pub name: String,
    pub host: String,
    pub port: u16,
    pub auto_migrate: bool,
    pub enable_openapi: bool,
    pub expose_metrics: bool,
    pub cors_origins: Vec<String>,
    pub request_timeout_secs: u64,
    pub body_limit_bytes: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct DatabaseSettings {
    pub url: SecretString,
    pub max_connections: u32,
    pub min_connections: u32,
    pub acquire_timeout_secs: u64,
    pub idle_timeout_secs: u64,
    pub statement_timeout_ms: u64,
}

#[derive(Debug, Clone, Deserialize)]
pub struct RedisSettings {
    pub url: SecretString,
    pub max_size: usize,
}

#[derive(Debug, Clone, Deserialize)]
pub struct JwtSettings {
    pub access_secret: SecretString,
    pub refresh_secret: SecretString,
    pub access_ttl_secs: u64,
    pub refresh_ttl_secs: u64,
    pub issuer: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    pub from: String,
    pub enabled: bool,
}

#[derive(Debug, Clone, Deserialize)]
pub struct S3Settings {
    pub endpoint: String,
    pub region: String,
    pub bucket: String,
    pub access_key: SecretString,
    pub secret_key: SecretString,
    pub public_base_url: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct OtelSettings {
    pub endpoint: String,
    pub service_name: String,
    pub json_logs: bool,
}

pub fn load() -> Result<Settings, Box<figment::Error>> {
    let env_name = std::env::var("APP_ENV").unwrap_or_else(|_| String::from("local"));
    let config_dir = std::env::var("APP_CONFIG_DIR").unwrap_or_else(|_| String::from("config"));

    Figment::new()
        .merge(Toml::file(format!("{config_dir}/base.toml")))
        .merge(Toml::file(format!("{config_dir}/{env_name}.toml")))
        .merge(Env::prefixed("APP__").split("__"))
        .extract()
        .map_err(Box::new)
}
