use std::net::SocketAddr;

use accounting_backend::{
    api::build_router,
    config::AppConfig,
    database::{create_pool, run_migrations},
    mcp::server::run_stdio_server,
    middleware::auth::AppState,
};
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt, EnvFilter};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let stdio_mode = args.iter().any(|a| a == "--stdio");

    // In STDIO MCP mode, logs must go to stderr so stdout stays clean JSON-RPC 2.0.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,accounting_backend=debug,tower_http=info"));
    tracing_subscriber::registry()
        .with(filter)
        .with(
            tracing_subscriber::fmt::layer()
                .with_writer(std::io::stderr)
                .with_target(false),
        )
        .init();

    let config = AppConfig::from_env()?;
    let pool = create_pool(&config.database_url, config.database_max_connections).await?;
    run_migrations(&pool).await?;

    if stdio_mode {
        let token = std::env::var("MCP_AUTH_TOKEN").ok().or_else(|| {
            args.windows(2)
                .find(|w| w[0] == "--token")
                .map(|w| w[1].clone())
        });
        tracing::info!("Starting Accounting Platform MCP server over STDIO");
        return run_stdio_server(pool, config, token).await;
    }

    let state = AppState {
        pool,
        config: config.clone(),
    };

    let app = build_router(state, &config);
    let addr: SocketAddr = format!("{}:{}", config.host, config.port).parse()?;
    let listener = tokio::net::TcpListener::bind(addr).await?;
    tracing::info!("Accounting Platform backend listening on http://{}", addr);

    axum::serve(listener, app).await?;
    Ok(())
}
