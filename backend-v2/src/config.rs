use std::env;

#[derive(Clone, Debug)]
pub struct AppConfig {
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub db_max_connections: u32,
    pub cors_allowed_origins: Vec<String>,
    pub qris_service_url: String,
    pub email_webhook_url: Option<String>,
    pub email_api_key: Option<String>,
    pub email_from: String,
    pub pii_encryption_key: String,
    pub public_order_qris_enabled: bool,
}

impl AppConfig {
    pub fn from_env() -> Result<Self, String> {
        let host = env::var("HOST").unwrap_or_else(|_| "127.0.0.1".to_string());
        let port = env::var("PORT")
            .unwrap_or_else(|_| "8090".to_string())
            .parse::<u16>()
            .map_err(|_| "PORT must be a valid u16 integer".to_string())?;

        let database_url = env::var("DATABASE_URL").unwrap_or_else(|_| {
            "postgres://postgres:postgres@127.0.0.1:5432/sewaroeng".to_string()
        });

        let db_max_connections = env::var("DB_MAX_CONNECTIONS")
            .unwrap_or_else(|_| "20".to_string())
            .parse::<u32>()
            .map_err(|_| "DB_MAX_CONNECTIONS must be a positive integer".to_string())?;

        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| {
                "http://localhost:8787,http://127.0.0.1:8787,https://sewaroeng.neuracakrawira.asia"
                    .to_string()
            })
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let qris_service_url = env::var("QRIS_SERVICE_URL")
            .unwrap_or_else(|_| "http://127.0.0.1:8091".to_string())
            .trim_end_matches('/')
            .to_string();

        let email_webhook_url = env::var("EMAIL_WEBHOOK_URL")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let email_api_key = env::var("EMAIL_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let email_from = env::var("EMAIL_FROM")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "SeWaroeng <noreply@sewaroeng.id>".to_string());
        let pii_encryption_key = env::var("PII_ENCRYPTION_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| s.len() >= 16)
            .unwrap_or_else(|| format!("uupdp-v1::{database_url}"));

        let public_order_qris_enabled = env::var("PUBLIC_ORDER_QRIS_ENABLED")
            .ok()
            .map(|s| {
                let norm = s.trim().to_ascii_lowercase();
                norm == "true" || norm == "1"
            })
            .unwrap_or(false);

        Ok(Self {
            host,
            port,
            database_url,
            db_max_connections,
            cors_allowed_origins,
            qris_service_url,
            email_webhook_url,
            email_api_key,
            email_from,
            pii_encryption_key,
            public_order_qris_enabled,
        })
    }
}
