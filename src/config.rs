use anyhow::{Result, bail};
use std::env;

pub const DEFAULT_DATABASE_PATH: &str = "data/bot_data.db";
pub const DEFAULT_LOG_DIR: &str = "logs";
pub const DEFAULT_LOG_RETENTION_DAYS: u64 = 14;

#[derive(Debug, Clone)]
pub struct LogConfig {
    pub dir: String,
    pub retention_days: u64,
}

impl LogConfig {
    pub fn from_env() -> Self {
        let _ = dotenvy::dotenv();

        let dir = AppConfig::optional_str("LOG_DIR").unwrap_or_else(|| DEFAULT_LOG_DIR.to_string());
        let retention_days = parse_retention_days(AppConfig::optional_str("LOG_RETENTION_DAYS"));

        Self {
            dir,
            retention_days,
        }
    }
}

#[derive(Debug, Clone)]
pub struct AppConfig {
    pub discord_token: String,
    pub database_path: String,
}

impl AppConfig {
    pub fn from_env() -> Result<Self> {
        let _ = dotenvy::dotenv();

        let discord_token = match Self::optional_str("DISCORD_TOKEN") {
            Some(val) => val,
            None => bail!("Missing DISCORD_TOKEN in environment variables or .env file"),
        };

        let database_path = Self::optional_str("DATABASE_PATH")
            .unwrap_or_else(|| DEFAULT_DATABASE_PATH.to_string());

        Ok(Self {
            discord_token,
            database_path,
        })
    }

    pub fn optional_str(key: &str) -> Option<String> {
        env::var(key)
            .ok()
            .map(|v| v.trim().to_string())
            .filter(|v| !v.is_empty() && !v.starts_with("your_") && !v.starts_with("YOUR_"))
    }
}

fn parse_retention_days(raw: Option<String>) -> u64 {
    raw.and_then(|v| v.parse::<u64>().ok())
        .unwrap_or(DEFAULT_LOG_RETENTION_DAYS)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_log_retention_days_with_safe_fallback() {
        assert_eq!(parse_retention_days(None), DEFAULT_LOG_RETENTION_DAYS);
        assert_eq!(parse_retention_days(Some("30".to_string())), 30);
        assert_eq!(parse_retention_days(Some("0".to_string())), 0);
        assert_eq!(
            parse_retention_days(Some("invalid".to_string())),
            DEFAULT_LOG_RETENTION_DAYS
        );
    }
}
