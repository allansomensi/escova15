//! `escova-server` binary: reads the configuration from the environment, serves until
//! SIGTERM/SIGINT, then saves everything and exits.

use std::process::ExitCode;

use escova_server::Config;
use tracing_subscriber::filter::Targets;
use tracing_subscriber::prelude::*;

fn init_logs() {
    // RUST_LOG accepts "level" and "target=level" lists, e.g. "info,escova_server=debug".
    let filter = std::env::var("RUST_LOG")
        .ok()
        .and_then(|s| s.parse::<Targets>().ok())
        .unwrap_or_else(|| Targets::new().with_default(tracing::Level::INFO));
    tracing_subscriber::registry()
        .with(
            tracing_subscriber::fmt::layer()
                .with_ansi(false)
                .with_target(false),
        )
        .with(filter)
        .init();
}

async fn shutdown_signal() -> &'static str {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        match signal(SignalKind::terminate()) {
            Ok(mut term) => tokio::select! {
                _ = term.recv() => "SIGTERM",
                _ = tokio::signal::ctrl_c() => "SIGINT",
            },
            Err(_) => {
                let _ = tokio::signal::ctrl_c().await;
                "SIGINT"
            }
        }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
        "Ctrl-C"
    }
}

fn main() -> ExitCode {
    init_logs();
    let cfg = Config::from_env();
    let runtime = match tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .max_blocking_threads(4)
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            tracing::error!("cannot start the async runtime: {e}");
            return ExitCode::FAILURE;
        }
    };
    runtime.block_on(async move {
        let server = match escova_server::start(cfg).await {
            Ok(s) => s,
            Err(e) => {
                tracing::error!("startup failed: {e}");
                return ExitCode::FAILURE;
            }
        };
        let why = shutdown_signal().await;
        tracing::info!("{why} received, shutting down");
        match server.shutdown().await {
            Ok(()) => {
                tracing::info!("bye");
                ExitCode::SUCCESS
            }
            Err(e) => {
                tracing::error!("{e}");
                ExitCode::FAILURE
            }
        }
    })
}
