use std::env;

/// Application configuration loaded from environment variables.
#[derive(Debug, Clone)]
pub struct AppConfig {
    pub app_env: String,
    pub host: String,
    pub port: u16,
    pub database_url: String,
    pub database_max_connections: u32,
    pub jwt_secret: String,
    pub jwt_access_ttl_seconds: i64,
    pub jwt_refresh_ttl_seconds: i64,
    pub cors_allowed_origins: Vec<String>,
    pub object_storage_dir: String,
    pub openrouter_api_key: Option<String>,
    pub openrouter_base_url: String,
    pub openrouter_default_model: String,
    pub openrouter_site_url: String,
    pub openrouter_site_name: String,
}

impl AppConfig {
    /// Loads configuration from environment variables (reading `.env` if present).
    pub fn from_env() -> anyhow::Result<Self> {
        let _ = dotenvy::dotenv();

        let app_env = env::var("APP_ENV").unwrap_or_else(|_| "development".to_string());
        let host = env::var("APP_HOST").unwrap_or_else(|_| "0.0.0.0".to_string());
        let port = env::var("APP_PORT")
            .unwrap_or_else(|_| "8080".to_string())
            .parse::<u16>()?;
        let database_url = env::var("DATABASE_URL")
            .unwrap_or_else(|_| "postgres://postgres@localhost:5432/accounting_dev".to_string());
        let database_max_connections = env::var("DATABASE_MAX_CONNECTIONS")
            .unwrap_or_else(|_| "20".to_string())
            .parse::<u32>()?;
        let jwt_secret = env::var("JWT_SECRET")
            .unwrap_or_else(|_| "dev-only-jwt-secret-change-before-production-32chars".to_string());
        let jwt_access_ttl_seconds = env::var("JWT_ACCESS_TTL_SECONDS")
            .unwrap_or_else(|_| "900".to_string())
            .parse::<i64>()?;
        let jwt_refresh_ttl_seconds = env::var("JWT_REFRESH_TTL_SECONDS")
            .unwrap_or_else(|_| "604800".to_string())
            .parse::<i64>()?;
        let cors_allowed_origins = env::var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|_| "http://localhost:5173,http://localhost:3000".to_string())
            .split(',')
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect();

        let object_storage_dir =
            env::var("OBJECT_STORAGE_DIR").unwrap_or_else(|_| "./storage/documents".to_string());

        let openrouter_api_key = env::var("OPENROUTER_API_KEY")
            .ok()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty());
        let openrouter_base_url = env::var("OPENROUTER_BASE_URL")
            .unwrap_or_else(|_| "https://openrouter.ai/api/v1".to_string())
            .trim_end_matches('/')
            .to_string();
        let openrouter_default_model = env::var("OPENROUTER_DEFAULT_MODEL")
            .unwrap_or_else(|_| "openai/gpt-4o".to_string());
        let openrouter_site_url = env::var("OPENROUTER_SITE_URL")
            .unwrap_or_else(|_| "http://localhost:5173".to_string());
        let openrouter_site_name = env::var("OPENROUTER_SITE_NAME")
            .unwrap_or_else(|_| "LedgerAI Accounting Platform".to_string());

        Ok(Self {
            app_env,
            host,
            port,
            database_url,
            database_max_connections,
            jwt_secret,
            jwt_access_ttl_seconds,
            jwt_refresh_ttl_seconds,
            cors_allowed_origins,
            object_storage_dir,
            openrouter_api_key,
            openrouter_base_url,
            openrouter_default_model,
            openrouter_site_url,
            openrouter_site_name,
        })
    }
}
