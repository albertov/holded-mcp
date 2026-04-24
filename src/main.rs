use std::process;

use clap::Parser;
use rmcp::service::ServiceExt;

use holded_mcp::holded::client::HoldedClient;
use holded_mcp::server::HoldedMcp;

#[derive(Parser)]
#[command(name = "holded-mcp", about = "Holded MCP server")]
struct Cli {
    #[arg(long, env = "HOLDED_API_KEY")]
    api_key: Option<String>,
}

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .init();

    let cli = Cli::parse();

    let api_key = match cli.api_key {
        Some(key) if !key.is_empty() => key,
        _ => {
            eprintln!("Error: HOLDED_API_KEY environment variable is required.");
            process::exit(1);
        }
    };

    match holded_mcp::pdf::verify_pdfium() {
        Ok(()) => tracing::info!("Pdfium initialized successfully"),
        Err(error) => tracing::warn!(
            error = %error,
            "Pdfium not available at startup; PDF tools will fail until libpdfium is discoverable"
        ),
    }

    let exchange_client = std::env::var("CURRENCYLAYER_API_KEY")
        .ok()
        .filter(|k| !k.is_empty())
        .map(|api_key| {
            let cache_dir = std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join("forex-prices");
            if !cache_dir.exists() {
                std::fs::create_dir_all(&cache_dir).ok();
            }
            let cache = holded_mcp::exchange::FileSystemForexCache::new(cache_dir);
            tracing::info!("CurrencyLayer exchange rate client configured");
            holded_mcp::exchange::ExchangeRateClient::new(
                api_key,
                Box::new(cache),
            )
        });
    if exchange_client.is_none() {
        tracing::warn!(
            "CURRENCYLAYER_API_KEY not set — non-EUR invoice creation will be rejected"
        );
    }

    let client = HoldedClient::new(api_key);
    let server = HoldedMcp::new(client, exchange_client);
    server.spawn_cleanup_task();

    tracing::info!("Starting holded-mcp server on stdio");

    let (stdin, stdout) = (tokio::io::stdin(), tokio::io::stdout());
    let serve_future = server.serve((stdin, stdout));
    tokio::pin!(serve_future);

    let running = tokio::select! {
        biased;

        _ = shutdown_signal() => {
            tracing::info!("Shutdown signal received before initialization");
            return;
        }

        result = &mut serve_future => {
            match result {
                Ok(running) => running,
                Err(e) => {
                    tracing::error!(error = %e, "Server initialization failed");
                    process::exit(1);
                }
            }
        }
    };

    if let Err(e) = running.waiting().await {
        tracing::error!(error = %e, "Server task join error");
        process::exit(1);
    }
}

#[cfg(unix)]
async fn shutdown_signal() {
    use tokio::signal::unix::{SignalKind, signal};

    let mut sigterm = signal(SignalKind::terminate()).expect("failed to install SIGTERM handler");
    let mut sigint = signal(SignalKind::interrupt()).expect("failed to install SIGINT handler");

    tokio::select! {
        _ = sigterm.recv() => {}
        _ = sigint.recv() => {}
    }
}

#[cfg(not(unix))]
async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
