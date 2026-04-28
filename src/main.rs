use std::process;

use clap::{FromArgMatches, Parser};
use rmcp::service::ServiceExt;

use holded_mcp::cli::Command;

#[derive(Parser)]
#[command(
    name = "holded-mcp",
    about = "Holded MCP server and CLI tools",
    subcommand_required = false
)]
struct Cli {
    #[arg(long, env = "HOLDED_API_KEY")]
    api_key: Option<String>,

    /// Run as MCP server on stdio
    #[arg(long)]
    mcp: bool,

    #[command(subcommand)]
    command: Option<Command>,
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

    let cmd = holded_mcp::cli::augment_subcommands(Cli::command());
    let matches = cmd.get_matches();
    let cli = Cli::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());

    // --mcp takes precedence: start MCP server
    if cli.mcp {
        let api_key = require_api_key(cli.api_key);
        let server = holded_mcp::build_runtime(api_key);
        server.spawn_cleanup_task();
        run_mcp_server(server).await;
        return;
    }

    // CLI subcommand
    if let Some(command) = cli.command {
        // Instructions doesn't need API key or runtime
        if let Command::Instructions { name, params } = command {
            run_instructions(name, params);
            return;
        }
        let api_key = require_api_key(cli.api_key);
        let server = holded_mcp::build_runtime(api_key);
        // NO spawn_cleanup_task for CLI mode
        run_cli(server, command).await;
        return;
    }

    // Neither --mcp nor subcommand: print help
    use clap::CommandFactory;
    Cli::command().print_help().ok();
    println!();
}

fn require_api_key(api_key: Option<String>) -> String {
    match api_key {
        Some(key) if !key.is_empty() => key,
        _ => {
            eprintln!("Error: HOLDED_API_KEY environment variable is required.");
            process::exit(1);
        }
    }
}

/// Print a tool error and exit with code 1.
fn cli_error(msg: String) -> ! {
    println!("{}", serde_json::json!({ "error": msg }));
    process::exit(1);
}

async fn run_cli(server: holded_mcp::server::HoldedMcp, command: Command) {
    use holded_mcp::ToolOutput;
    use holded_mcp::cli::*;

    let result: Result<ToolOutput, String> = match command {
        // -- Text-only tools (19 tools) --
        Command::ListContacts { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.list_contacts(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::GetContact { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.get_contact(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::CreateContact { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.create_contact(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::UpdateContact { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.update_contact(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::DeleteContact { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.delete_contact(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::ListTaxes { .. } => Ok(ToolOutput::Text(server.list_taxes().await)),
        Command::ListExpensesAccounts { .. } => {
            Ok(ToolOutput::Text(server.list_expenses_accounts().await))
        }
        Command::CreateExpensesAccount { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.create_expenses_account(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::ListDocuments { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.list_documents(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::SendDocument { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.send_document(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::UpdateDocument { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.update_document(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::ListNumberingSeries { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.list_numbering_series(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::ListTreasuries { .. } => Ok(ToolOutput::Text(server.list_treasuries().await)),
        Command::PayDocument { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.pay_document(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::Calculate { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.calculate(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::GetExchangeRate { params } => match deserialize_params(params) {
            Ok(p) => Ok(ToolOutput::Text(server.get_exchange_rate(p).await)),
            Err(e) => cli_error(e.to_string()),
        },
        Command::FinishInvoiceUpload { params } => {
            let p: holded_mcp::tools::composite::FinishInvoiceParams =
                match deserialize_params(params) {
                    Ok(p) => p,
                    Err(e) => cli_error(e.to_string()),
                };
            let uuid = match uuid::Uuid::parse_str(&p.uuid) {
                Ok(u) => u,
                Err(e) => {
                    cli_error(format!("Invalid UUID: {}", e));
                }
            };
            let session = match holded_mcp::cli::read_session(uuid) {
                Ok(s) => s,
                Err(e) => {
                    cli_error(e);
                }
            };
            match server
                .finish_purchase_upload_impl(&p, session.pdf_bytes, session.filename)
                .await
            {
                Ok(s) => {
                    holded_mcp::cli::cleanup_session(uuid).ok();
                    Ok(ToolOutput::Text(s))
                }
                Err(e) => Err(e),
            }
        }
        Command::FinishRecreate { params } => {
            let p: holded_mcp::tools::composite::FinishRecreateParams =
                match deserialize_params(params) {
                    Ok(p) => p,
                    Err(e) => cli_error(e.to_string()),
                };
            let uuid = match uuid::Uuid::parse_str(&p.uuid) {
                Ok(u) => u,
                Err(e) => {
                    cli_error(format!("Invalid UUID: {}", e));
                }
            };
            let session = match holded_mcp::cli::read_session(uuid) {
                Ok(s) => s,
                Err(e) => {
                    cli_error(e);
                }
            };
            let session_doc_type = session.doc_type.unwrap_or_default();
            let session_document_id = session.document_id.unwrap_or_default();
            match server
                .finish_recreate_impl(
                    &p,
                    session.pdf_bytes,
                    session.filename,
                    session_doc_type,
                    session_document_id,
                )
                .await
            {
                Ok(s) => {
                    holded_mcp::cli::cleanup_session(uuid).ok();
                    Ok(ToolOutput::Text(s))
                }
                Err(e) => Err(e),
            }
        }

        // -- Image-returning tools (4 tools) --
        Command::RenderPdf { params } => {
            let p: PdfPathParams = match deserialize_params(params) {
                Ok(p) => p,
                Err(e) => cli_error(e.to_string()),
            };
            match server.render_pdf_core(&p.pdf_path) {
                Ok(output) => Ok(output),
                Err(e) => Err(format!("{}", e)),
            }
        }
        Command::BeginInvoiceUpload { params } => {
            let p: BeginInvoiceUploadParams = match deserialize_params(params) {
                Ok(p) => p,
                Err(e) => cli_error(e.to_string()),
            };
            match server.begin_invoice_upload_core(&p.pdf_path) {
                Ok((uuid, pdf_bytes, output)) => {
                    // Extract pages from the ToolOutput for session persistence
                    let (text, pages) = match &output {
                        ToolOutput::TextWithImages { text, images } => {
                            (text.clone(), images.clone())
                        }
                        ToolOutput::Text(t) => (t.clone(), vec![]),
                    };
                    holded_mcp::cli::cleanup_stale_sessions(holded_mcp::cli::SESSION_TTL_SECS);
                    let session_dir = match holded_mcp::cli::create_session_dir(
                        uuid,
                        &pdf_bytes,
                        &p.pdf_path,
                        &pages,
                        None,
                        None,
                    ) {
                        Ok(d) => d,
                        Err(e) => {
                            cli_error(e);
                        }
                    };

                    // Build output with session dir and image paths
                    let image_paths =
                        holded_mcp::cli::session_image_paths(&session_dir, pages.len());
                    let mut json: serde_json::Value = serde_json::from_str(&text)
                        .unwrap_or_else(|_| serde_json::json!({ "text": text }));
                    json["sessionDir"] = serde_json::json!(session_dir.to_string_lossy());
                    json["images"] = serde_json::json!(image_paths);
                    Ok(ToolOutput::Text(json.to_string()))
                }
                Err(e) => Err(format!("{}", e)),
            }
        }
        Command::BeginRecreate { params } => {
            let p: holded_mcp::tools::composite::BeginRecreateParams =
                match deserialize_params(params) {
                    Ok(p) => p,
                    Err(e) => cli_error(e.to_string()),
                };
            match server.begin_recreate_core(&p).await {
                Ok((uuid, doc_type, document_id, pdf_bytes, filename, _doc, output)) => {
                    let (text, pages) = match &output {
                        ToolOutput::TextWithImages { text, images } => {
                            (text.clone(), images.clone())
                        }
                        ToolOutput::Text(t) => (t.clone(), vec![]),
                    };
                    holded_mcp::cli::cleanup_stale_sessions(holded_mcp::cli::SESSION_TTL_SECS);
                    let session_dir = match holded_mcp::cli::create_session_dir(
                        uuid,
                        &pdf_bytes,
                        &filename,
                        &pages,
                        Some(&doc_type),
                        Some(&document_id),
                    ) {
                        Ok(d) => d,
                        Err(e) => {
                            cli_error(e);
                        }
                    };

                    let image_paths =
                        holded_mcp::cli::session_image_paths(&session_dir, pages.len());
                    let mut json: serde_json::Value = serde_json::from_str(&text)
                        .unwrap_or_else(|_| serde_json::json!({ "text": text }));
                    json["sessionDir"] = serde_json::json!(session_dir.to_string_lossy());
                    json["images"] = serde_json::json!(image_paths);
                    Ok(ToolOutput::Text(json.to_string()))
                }
                Err(e) => Err(format!("{}", e)),
            }
        }
        Command::GetDocument { params } => {
            let p: holded_mcp::tools::escape_hatch::GetDocumentParams =
                match deserialize_params(params) {
                    Ok(p) => p,
                    Err(e) => cli_error(e.to_string()),
                };
            match server.get_document_core(&p).await {
                Ok(output) => Ok(output),
                Err(e) => Err(format!("{}", e)),
            }
        }

        // -- LSI Generation --
        Command::GenerateLsi { params } => match deserialize_params(params) {
            Ok(p) => match server.generate_lsi_impl(&p).await {
                Ok(s) => Ok(ToolOutput::Text(s)),
                Err(e) => Err(format!("{}", e)),
            },
            Err(e) => cli_error(e.to_string()),
        },

        // Instructions is handled before run_cli (doesn't need API key/runtime)
        Command::Instructions { .. } => unreachable!(),
    };

    // Output handling
    match result {
        Ok(output) => output_tool_result(output),
        Err(e) => {
            println!("{}", serde_json::json!({ "error": e }));
            process::exit(1);
        }
    }
}

fn output_tool_result(output: holded_mcp::ToolOutput) {
    match output {
        holded_mcp::ToolOutput::Text(text) => {
            // Check if the text already contains an error (tools return {"error":...})
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(&text) {
                if parsed.get("error").is_some() {
                    println!("{}", text);
                    process::exit(1);
                }
            }
            println!("{}", text);
        }
        holded_mcp::ToolOutput::TextWithImages { text, images } => {
            // Create temp dir, write PNGs, merge paths into JSON
            let temp_dir = match tempfile::Builder::new().prefix("holded-mcp-").tempdir() {
                Ok(d) => d,
                Err(e) => {
                    println!(
                        "{}",
                        serde_json::json!({ "error": format!("Failed to create temp dir: {}", e) })
                    );
                    process::exit(1);
                }
            };

            let mut image_paths = Vec::with_capacity(images.len());
            for (i, png_bytes) in images.iter().enumerate() {
                let path = temp_dir.path().join(format!("page-{}.png", i + 1));
                if let Err(e) = std::fs::write(&path, png_bytes) {
                    println!(
                        "{}",
                        serde_json::json!({ "error": format!("Failed to write PNG: {}", e) })
                    );
                    process::exit(1);
                }
                image_paths.push(path.to_string_lossy().to_string());
            }

            // Parse text as JSON, merge images array
            let mut json: serde_json::Value =
                serde_json::from_str(&text).unwrap_or_else(|_| serde_json::json!({ "text": text }));
            json["images"] = serde_json::json!(image_paths);

            println!("{}", json);

            // Persist temp dir (don't let it be cleaned up)
            let path = temp_dir.keep();
            tracing::debug!(?path, "Temp dir persisted");
        }
    }
}

fn run_instructions(name: Option<String>, params: Option<String>) {
    match name {
        None => {
            // List mode
            let meta = holded_mcp::list_prompts_metadata();
            let list: Vec<serde_json::Value> = meta
                .into_iter()
                .map(|p| {
                    serde_json::json!({
                        "name": p.name,
                        "description": p.description,
                    })
                })
                .collect();
            println!("{}", serde_json::Value::Array(list));
        }
        Some(name) => {
            // Render mode
            let arguments: std::collections::HashMap<String, String> = match params {
                None => std::collections::HashMap::new(),
                Some(json) => match serde_json::from_str(&json) {
                    Ok(m) => m,
                    Err(e) => cli_error(format!("Invalid --params JSON: {}", e)),
                },
            };

            match holded_mcp::resolve_prompt(&name, &arguments) {
                Ok(output) => {
                    println!(
                        "{}",
                        serde_json::json!({
                            "description": output.description,
                            "text": output.text,
                        })
                    );
                }
                Err(e) => {
                    println!("{}", serde_json::json!({ "error": e }));
                    process::exit(1);
                }
            }
        }
    }
}

async fn run_mcp_server(server: holded_mcp::server::HoldedMcp) {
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
