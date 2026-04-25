use clap::Subcommand;
use serde::de::DeserializeOwned;

/// CLI subcommands — one per MCP tool + instructions.
#[derive(Subcommand)]
pub enum Command {
    // -- Contacts --
    ListContacts {
        #[arg(long)]
        params: Option<String>,
    },
    GetContact {
        #[arg(long)]
        params: Option<String>,
    },
    CreateContact {
        #[arg(long)]
        params: Option<String>,
    },
    UpdateContact {
        #[arg(long)]
        params: Option<String>,
    },
    DeleteContact {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Reference Data --
    ListTaxes {
        #[arg(long)]
        params: Option<String>,
    },
    ListExpensesAccounts {
        #[arg(long)]
        params: Option<String>,
    },
    CreateExpensesAccount {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Documents --
    ListDocuments {
        #[arg(long)]
        params: Option<String>,
    },
    GetDocument {
        #[arg(long)]
        params: Option<String>,
    },
    SendDocument {
        #[arg(long)]
        params: Option<String>,
    },
    UpdateDocument {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Numbering Series --
    ListNumberingSeries {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Treasuries & Payments --
    ListTreasuries {
        #[arg(long)]
        params: Option<String>,
    },
    PayDocument {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Utility --
    Calculate {
        #[arg(long)]
        params: Option<String>,
    },
    GetExchangeRate {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Composite: Invoice Upload --
    BeginInvoiceUpload {
        #[arg(long)]
        params: Option<String>,
    },
    FinishInvoiceUpload {
        #[arg(long)]
        params: Option<String>,
    },
    FindOrCreateSupplier {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Composite: Recreate --
    BeginRecreate {
        #[arg(long)]
        params: Option<String>,
    },
    FinishRecreate {
        #[arg(long)]
        params: Option<String>,
    },
    // -- PDF --
    RenderPdf {
        #[arg(long)]
        params: Option<String>,
    },
    // -- Instructions (prompts) --
    Instructions {
        /// Prompt name (e.g., "process-invoice"). Omit to list all prompts.
        name: Option<String>,
        #[arg(long)]
        params: Option<String>,
    },
}

/// Errors during CLI startup (printed to stderr, not JSON).
#[derive(Debug)]
pub enum CliError {
    /// Parameter deserialization failed.
    Startup(String),
}

impl std::fmt::Display for CliError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CliError::Startup(msg) => write!(f, "{}", msg),
        }
    }
}

/// Deserialize `--params` JSON into a typed struct, or try to deserialize `{}` if None.
///
/// For types with all-optional/defaulted fields, `{}` will use serde defaults.
/// For types with required fields, omitting `--params` will produce a clear error.
pub fn deserialize_params<T: DeserializeOwned>(
    params: Option<String>,
) -> Result<T, CliError> {
    let json = params.as_deref().unwrap_or("{}");
    serde_json::from_str(json).map_err(|e| {
        CliError::Startup(format!("Invalid --params JSON: {}", e))
    })
}

/// Wrapper for params types that need special handling (bare string wrapping).
#[derive(serde::Deserialize)]
pub struct PdfPathParams {
    pub pdf_path: String,
}

/// Wrapper for begin_invoice_upload params.
#[derive(serde::Deserialize)]
pub struct BeginInvoiceUploadParams {
    pub pdf_path: String,
}

// -- Session persistence for CLI begin/finish pairs --

const SESSIONS_DIR: &str = "/tmp/holded-mcp-sessions";
pub const SESSION_TTL_SECS: u64 = 1800;

/// Metadata stored alongside session PDF.
#[derive(serde::Serialize, serde::Deserialize)]
pub struct SessionMeta {
    pub uuid: String,
    pub filename: String,
    pub created_at: u64,
    /// Only present for recreate sessions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub doc_type: Option<String>,
    /// Only present for recreate sessions.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,
}

/// Data read back from a session directory.
pub struct SessionData {
    pub pdf_bytes: Vec<u8>,
    pub filename: String,
    pub doc_type: Option<String>,
    pub document_id: Option<String>,
}

/// Create a session directory with PDF, metadata, and rendered page PNGs.
///
/// Returns the session directory path.
pub fn create_session_dir(
    uuid: uuid::Uuid,
    pdf_bytes: &[u8],
    filename: &str,
    pages: &[Vec<u8>],
    doc_type: Option<&str>,
    document_id: Option<&str>,
) -> Result<std::path::PathBuf, String> {
    let dir = std::path::PathBuf::from(SESSIONS_DIR).join(uuid.to_string());
    std::fs::create_dir_all(&dir)
        .map_err(|e| format!("Failed to create session dir: {}", e))?;

    // Write meta.json
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    let meta = SessionMeta {
        uuid: uuid.to_string(),
        filename: filename.to_string(),
        created_at: now,
        doc_type: doc_type.map(String::from),
        document_id: document_id.map(String::from),
    };

    let meta_json = serde_json::to_string(&meta)
        .map_err(|e| format!("Failed to serialize session meta: {}", e))?;
    std::fs::write(dir.join("meta.json"), meta_json)
        .map_err(|e| format!("Failed to write meta.json: {}", e))?;

    // Write source.pdf
    std::fs::write(dir.join("source.pdf"), pdf_bytes)
        .map_err(|e| format!("Failed to write source.pdf: {}", e))?;

    // Write page PNGs
    for (i, png) in pages.iter().enumerate() {
        std::fs::write(dir.join(format!("page-{}.png", i + 1)), png)
            .map_err(|e| format!("Failed to write page-{}.png: {}", i + 1, e))?;
    }

    Ok(dir)
}

/// Read session data from a session directory.
pub fn read_session(uuid: uuid::Uuid) -> Result<SessionData, String> {
    let dir = std::path::PathBuf::from(SESSIONS_DIR).join(uuid.to_string());

    if !dir.exists() {
        return Err(format!(
            "Session {} not found. The session may have expired or been cleaned up.",
            uuid
        ));
    }

    let meta_bytes = std::fs::read(dir.join("meta.json"))
        .map_err(|e| format!("Failed to read session meta.json: {}", e))?;
    let meta: SessionMeta = serde_json::from_slice(&meta_bytes)
        .map_err(|e| format!("Failed to parse session meta.json: {}", e))?;

    let pdf_bytes = std::fs::read(dir.join("source.pdf"))
        .map_err(|e| format!("Failed to read session source.pdf: {}", e))?;

    Ok(SessionData {
        pdf_bytes,
        filename: meta.filename,
        doc_type: meta.doc_type,
        document_id: meta.document_id,
    })
}

/// Remove a session directory.
pub fn cleanup_session(uuid: uuid::Uuid) -> Result<(), String> {
    let dir = std::path::PathBuf::from(SESSIONS_DIR).join(uuid.to_string());
    if dir.exists() {
        std::fs::remove_dir_all(&dir)
            .map_err(|e| format!("Failed to remove session dir: {}", e))?;
    }
    Ok(())
}

/// Scan sessions directory and remove any older than TTL. Non-fatal errors logged via tracing.
pub fn cleanup_stale_sessions(ttl_secs: u64) {
    let sessions_dir = std::path::Path::new(SESSIONS_DIR);
    if !sessions_dir.exists() {
        return;
    }

    let entries = match std::fs::read_dir(sessions_dir) {
        Ok(e) => e,
        Err(e) => {
            tracing::warn!(error = %e, "Failed to read sessions dir for cleanup");
            return;
        }
    };

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();

    for entry in entries {
        let entry = match entry {
            Ok(e) => e,
            Err(e) => {
                tracing::warn!(error = %e, "Failed to read session dir entry");
                continue;
            }
        };

        let meta_path = entry.path().join("meta.json");
        let meta_bytes = match std::fs::read(&meta_path) {
            Ok(b) => b,
            Err(_) => continue, // Not a valid session dir, skip
        };

        let meta: SessionMeta = match serde_json::from_slice(&meta_bytes) {
            Ok(m) => m,
            Err(_) => continue,
        };

        if now.saturating_sub(meta.created_at) > ttl_secs {
            if let Err(e) = std::fs::remove_dir_all(entry.path()) {
                tracing::warn!(
                    error = %e,
                    uuid = %meta.uuid,
                    "Failed to remove stale session"
                );
            } else {
                tracing::info!(uuid = %meta.uuid, "Cleaned up stale CLI session");
            }
        }
    }
}

/// Collect PNG file paths from a session directory (for JSON output).
pub fn session_image_paths(session_dir: &std::path::Path, page_count: usize) -> Vec<String> {
    (1..=page_count)
        .map(|i| {
            session_dir
                .join(format!("page-{}.png", i))
                .to_string_lossy()
                .to_string()
        })
        .collect()
}
