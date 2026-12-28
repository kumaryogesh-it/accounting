use std::{
    fs::{self, OpenOptions},
    io,
    net::SocketAddr,
    path::Path,
    sync::{Arc, Mutex},
};

use accounting_backend::{
    api::build_router,
    config::AppConfig,
    database::{create_pool, run_migrations},
    mcp::server::run_stdio_server,
    middleware::auth::AppState,
    modules::demo::service::DemoCompanyService,
};
use tracing::level_filters::LevelFilter;
use tracing_subscriber::{
    fmt::MakeWriter, layer::SubscriberExt, util::SubscriberInitExt, EnvFilter, Layer,
};

/// Thread-safe append-only log file writer implementing `MakeWriter` for `tracing_subscriber`.
#[derive(Clone)]
struct SharedFileWriter {
    file: Arc<Mutex<fs::File>>,
}

struct LockedFileGuard<'a>(std::sync::MutexGuard<'a, fs::File>);

impl io::Write for LockedFileGuard<'_> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl<'a> MakeWriter<'a> for SharedFileWriter {
    type Writer = LockedFileGuard<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        LockedFileGuard(self.file.lock().expect("log file mutex poisoned"))
    }
}

fn open_log_file(dir: &Path, name: &str) -> anyhow::Result<SharedFileWriter> {
    fs::create_dir_all(dir)?;
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(dir.join(name))?;
    Ok(SharedFileWriter {
        file: Arc::new(Mutex::new(file)),
    })
}

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let stdio_mode = args.iter().any(|a| a == "--stdio");

    let log_dir = std::env::var("LOG_DIR").unwrap_or_else(|_| {
        if Path::new("migrations").exists() {
            "logs".to_string()
        } else {
            "../logs".to_string()
        }
    });
    let log_path = Path::new(&log_dir);
    let all_writer = open_log_file(log_path, "backend.log")?;
    let err_writer = open_log_file(log_path, "error.log")?;

    // Persist panics into logs/error.log so crashes are always diagnosable.
    let panic_err_writer = err_writer.clone();
    std::panic::set_hook(Box::new(move |info| {
        use std::io::Write;
        let msg = format!("PANIC: {}\n", info);
        eprintln!("{}", msg);
        if let Ok(mut f) = panic_err_writer.file.lock() {
            let _ = f.write_all(msg.as_bytes());
            let _ = f.flush();
        }
    }));

    // In STDIO MCP mode, console logs must go to stderr so stdout stays clean JSON-RPC 2.0.
    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,accounting_backend=debug,tower_http=info"));

    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_target(false);

    let all_file_layer = tracing_subscriber::fmt::layer()
        .json()
        .with_writer(all_writer)
        .with_ansi(false);

    let err_file_layer = tracing_subscriber::fmt::layer()
        .json()
        .with_writer(err_writer)
        .with_ansi(false)
        .with_filter(LevelFilter::WARN);

    tracing_subscriber::registry()
        .with(filter)
        .with(stderr_layer)
        .with(all_file_layer)
        .with(err_file_layer)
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

    if let Err(err) = DemoCompanyService::ensure_seeded(&pool, &config).await {
        tracing::warn!(error = %err, "Failed to ensure shared demo company seed on startup");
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
