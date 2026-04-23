use std::process;

use clap::Parser;
use rmcp::service::ServiceExt;
use tokio::signal;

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

    holded_mcp::pdf::verify_pdfium();
    tracing::info!("Pdfium initialized successfully");

    let client = HoldedClient::new(api_key);
    let server = HoldedMcp::new(client);
    server.spawn_cleanup_task();

    tracing::info!("Starting holded-mcp server on stdio");

    // Graceful shutdown on SIGTERM/SIGINT
    let serve_future = async {
        let (stdin, stdout) = (tokio::io::stdin(), tokio::io::stdout());
        server.serve((stdin, stdout)).await
    };

    let shutdown = async {
        let _ = signal::ctrl_c().await;
        tracing::info!("Shutdown signal received");
    };

    tokio::select! {
        result = serve_future => {
            if let Err(e) = result {
                tracing::error!(error = %e, "Server error");
                process::exit(1);
            }
        }
        _ = shutdown => {
            tracing::info!("Server shutting down gracefully");
        }
    }
}
