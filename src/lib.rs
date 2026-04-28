pub mod cli;
pub mod date;
pub mod exchange;
pub mod holded;
pub mod lsi;
pub mod normalize;
pub mod pdf;
pub mod server;
pub mod tools;

/// Build the shared runtime: creates HoldedClient, ExchangeRateClient, verifies pdfium.
///
/// Tracing init is NOT included — the caller initializes tracing before calling this
/// (so it works for both `--mcp` and CLI mode).
pub fn build_runtime(api_key: String) -> server::HoldedMcp {
    match pdf::verify_pdfium() {
        Ok(()) => tracing::info!("Pdfium initialized successfully"),
        Err(error) => tracing::warn!(
            error = %error,
            "Pdfium not available at startup; PDF tools will fail until libpdfium is discoverable"
        ),
    }

    let exchange_client = std::env::var("CURRENCYLAYER_API_KEY")
        .ok()
        .filter(|k| !k.is_empty())
        .map(|key| {
            let cache_dir = std::env::current_dir()
                .unwrap_or_else(|_| std::path::PathBuf::from("."))
                .join("forex-prices");
            if !cache_dir.exists() {
                std::fs::create_dir_all(&cache_dir).ok();
            }
            let cache = exchange::FileSystemForexCache::new(cache_dir);
            tracing::info!("CurrencyLayer exchange rate client configured");
            exchange::ExchangeRateClient::new(key, Box::new(cache))
        });
    if exchange_client.is_none() {
        tracing::warn!("CURRENCYLAYER_API_KEY not set — non-EUR invoice creation will be rejected");
    }

    let client = holded::client::HoldedClient::new(api_key);
    server::HoldedMcp::new(client, exchange_client)
}

/// Common return type for tool core logic, shared by MCP and CLI wrappers.
pub enum ToolOutput {
    /// Pure text/JSON output (most tools).
    Text(String),
    /// Text metadata + raw PNG page images (image-bearing tools).
    TextWithImages { text: String, images: Vec<Vec<u8>> },
}

// -- Prompt Resolution (shared by MCP and CLI) --

/// Metadata about a prompt for listing.
pub struct PromptInfo {
    pub name: &'static str,
    pub description: &'static str,
    pub arguments: Vec<PromptArgInfo>,
}

pub struct PromptArgInfo {
    pub name: &'static str,
    pub description: &'static str,
    pub required: bool,
}

/// Resolved prompt output.
pub struct PromptOutput {
    pub description: String,
    pub text: String,
}

/// List all available prompt metadata.
pub fn list_prompts_metadata() -> Vec<PromptInfo> {
    vec![
        PromptInfo {
            name: "process_invoice",
            description: "Full two-phase workflow for processing invoices from PDF to Holded",
            arguments: vec![],
        },
        PromptInfo {
            name: "invoice_loop",
            description: "Process invoices from a directory one at a time: import into Holded, hide processed file, compress context. Designed for autonomous loop iteration.",
            arguments: vec![PromptArgInfo {
                name: "invoice_dir",
                description: "Absolute path to the directory containing invoice PDFs",
                required: true,
            }],
        },
        PromptInfo {
            name: "review_loop",
            description: "Review purchase invoices for a date range: visually verify each against its PDF, check contact data, report and fix discrepancies. Designed for autonomous loop iteration.",
            arguments: vec![
                PromptArgInfo {
                    name: "date_from",
                    description: "Start date in ISO format (YYYY-MM-DD)",
                    required: true,
                },
                PromptArgInfo {
                    name: "date_to",
                    description: "End date in ISO format (YYYY-MM-DD)",
                    required: true,
                },
                PromptArgInfo {
                    name: "output_file",
                    description: "If provided, run non-interactively: log discrepancies to this file instead of pausing for confirmation",
                    required: false,
                },
            ],
        },
    ]
}

/// Resolve a prompt by name with arguments. Returns the rendered prompt text.
///
/// Name normalization: hyphens are converted to underscores.
pub fn resolve_prompt(
    name: &str,
    arguments: &std::collections::HashMap<String, String>,
) -> Result<PromptOutput, String> {
    use server::{
        INVOICE_LOOP_PROMPT, PROCESS_INVOICE_PROMPT, REVIEW_LOOP_PROMPT, STEP4_INTERACTIVE,
        STEP4_NON_INTERACTIVE, STEP5_INTERACTIVE,
    };

    let normalized = name.replace('-', "_");

    match normalized.as_str() {
        "process_invoice" => Ok(PromptOutput {
            description: "Full two-phase workflow for processing invoices from PDF to Holded"
                .to_string(),
            text: PROCESS_INVOICE_PROMPT.to_string(),
        }),
        "invoice_loop" => {
            let invoice_dir = arguments
                .get("invoice_dir")
                .ok_or_else(|| "missing required argument: invoice_dir".to_string())?;
            let prompt_text = INVOICE_LOOP_PROMPT.replace("${INVOICE_DIR}", invoice_dir);
            Ok(PromptOutput {
                description:
                    "Process invoices from a directory one at a time: import, hide, compress"
                        .to_string(),
                text: prompt_text,
            })
        }
        "review_loop" => {
            let date_from = arguments
                .get("date_from")
                .ok_or_else(|| "missing required argument: date_from".to_string())?;
            let date_to = arguments
                .get("date_to")
                .ok_or_else(|| "missing required argument: date_to".to_string())?;
            let output_file = arguments.get("output_file");

            let (
                interactive_label,
                mode_instructions,
                step4_block,
                step5_block,
                checklist_item,
                report_file,
            ) = if let Some(file) = output_file {
                (
                    "Non-interactive",
                    "**NEVER stop, pause, or ask for confirmation.** Process every invoice in the date range \
                     from first to last without interruption. The ONLY reason to stop is a fatal error that \
                     prevents the loop from continuing (e.g. server unreachable). Discrepancies are expected — \
                     log them to the report file and move on. When discrepancies are found, append them to the \
                     report file and continue to the next document. Do NOT pause for user input. Do NOT apply fixes.",
                    STEP4_NON_INTERACTIVE,
                    "",
                    "- [ ] Discrepancies were appended to report file; no fixes applied",
                    file.as_str(),
                )
            } else {
                (
                    "Interactive",
                    "When discrepancies are found, **pause and present a report** to the user. \
                     Wait for confirmation before applying any fixes.",
                    STEP4_INTERACTIVE,
                    STEP5_INTERACTIVE,
                    "- [ ] Discrepancies were reported to user; fixes applied only after confirmation",
                    "",
                )
            };

            let prompt_text = REVIEW_LOOP_PROMPT
                .replace("${DATE_FROM}", date_from)
                .replace("${DATE_TO}", date_to)
                .replace("${INTERACTIVE_LABEL}", interactive_label)
                .replace("${MODE_INSTRUCTIONS}", mode_instructions)
                .replace("${STEP4_REPORT_BLOCK}", step4_block)
                .replace("${STEP5_FIX_BLOCK}", step5_block)
                .replace("${CHECKLIST_MODE_ITEM}", checklist_item)
                .replace("${REPORT_FILE}", report_file);

            Ok(PromptOutput {
                description: "Review purchase invoices for a date range: verify against PDF, check contacts, fix discrepancies".to_string(),
                text: prompt_text,
            })
        }
        _ => Err(format!("Unknown prompt: {}", normalized)),
    }
}

impl ToolOutput {
    /// Convert to MCP `CallToolResult`, base64-encoding any images.
    pub fn into_call_tool_result(self) -> rmcp::model::CallToolResult {
        use base64::Engine;
        use rmcp::model::{CallToolResult, Content};

        match self {
            ToolOutput::Text(text) => CallToolResult::success(vec![Content::text(text)]),
            ToolOutput::TextWithImages { text, images } => {
                let mut content = Vec::with_capacity(images.len() + 1);
                content.push(Content::text(text));
                for png_bytes in images {
                    let b64 = base64::engine::general_purpose::STANDARD.encode(png_bytes);
                    content.push(Content::image(b64, "image/png"));
                }
                CallToolResult::success(content)
            }
        }
    }
}
