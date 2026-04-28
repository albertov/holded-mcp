use clap::Subcommand;
use schemars::JsonSchema;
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
    // -- LSI Generation --
    GenerateLsi {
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
pub fn deserialize_params<T: DeserializeOwned>(params: Option<String>) -> Result<T, CliError> {
    let json = params.as_deref().unwrap_or("{}");
    serde_json::from_str(json)
        .map_err(|e| CliError::Startup(format!("Invalid --params JSON: {}", e)))
}

/// Wrapper for params types that need special handling (bare string wrapping).
#[derive(serde::Deserialize, JsonSchema)]
pub struct PdfPathParams {
    pub pdf_path: String,
}

/// Wrapper for begin_invoice_upload params.
#[derive(serde::Deserialize, JsonSchema)]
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
    std::fs::create_dir_all(&dir).map_err(|e| format!("Failed to create session dir: {}", e))?;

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

// -- Schema-based --help augmentation --

use crate::tools::{composite, escape_hatch, utility};

/// Generate a human-readable schema string for a `--params` payload type.
fn params_help<T: JsonSchema>() -> String {
    let root = schemars::SchemaGenerator::default().into_root_schema_for::<T>();
    let root_json = serde_json::to_value(&root).expect("schema serialization");
    let mut out = String::from("--params schema:\n");
    let mut nested: Vec<(String, serde_json::Value)> = Vec::new();
    format_object_fields(&root_json, &root_json, &mut out, "  ", &mut nested);
    for (name, def) in &nested {
        out.push_str(&format!("\n  {}:\n", name));
        let mut ignore = Vec::new();
        format_object_fields(def, &root_json, &mut out, "    ", &mut ignore);
    }
    out
}

/// Format the properties of a JSON Schema object into aligned rows.
fn format_object_fields(
    schema: &serde_json::Value,
    root: &serde_json::Value,
    out: &mut String,
    prefix: &str,
    nested_out: &mut Vec<(String, serde_json::Value)>,
) {
    let resolved = resolve_schema_ref(schema, root);
    let properties = match resolved.get("properties").and_then(|v| v.as_object()) {
        Some(p) => p,
        None => return,
    };
    let required: std::collections::HashSet<&str> = resolved
        .get("required")
        .and_then(|v| v.as_array())
        .map(|arr| arr.iter().filter_map(|v| v.as_str()).collect())
        .unwrap_or_default();

    // Collect rows: (label, type, description)
    let mut rows: Vec<(String, String, String)> = Vec::new();
    for (name, prop) in properties {
        let is_required = required.contains(name.as_str());
        let label = if is_required {
            name.clone()
        } else {
            format!("{}?", name)
        };
        let (type_str, ref_name) = schema_type_label(prop, root);
        // Collect nested definitions for display
        if let Some(ref ref_name) = ref_name {
            let already_listed = nested_out.iter().any(|(n, _)| n == ref_name);
            if !already_listed {
                if let Some(def) = get_definition(root, ref_name) {
                    // Only show nested objects (not simple types)
                    if def.get("properties").is_some() {
                        nested_out.push((ref_name.clone(), def.clone()));
                    }
                }
            }
        }
        let desc = prop_description(prop, root);
        rows.push((label, type_str, desc));
    }

    let max_name = rows.iter().map(|(n, _, _)| n.len()).max().unwrap_or(0);
    let max_type = rows.iter().map(|(_, t, _)| t.len()).max().unwrap_or(0);

    for (label, ty, desc) in &rows {
        if desc.is_empty() {
            out.push_str(&format!(
                "{}{:<wn$}  {}\n",
                prefix,
                label,
                ty,
                wn = max_name,
            ));
        } else {
            out.push_str(&format!(
                "{}{:<wn$}  {:<wt$}  {}\n",
                prefix,
                label,
                ty,
                desc,
                wn = max_name,
                wt = max_type,
            ));
        }
    }
}

/// Look up a definition by name in `$defs` (schemars 1.x) or `definitions` (0.8).
fn get_definition<'a>(root: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
    root.get("$defs")
        .and_then(|d| d.get(name))
        .or_else(|| root.get("definitions").and_then(|d| d.get(name)))
}

/// Strip the `$ref` prefix to get the bare definition name.
fn strip_ref_prefix(r: &str) -> &str {
    r.strip_prefix("#/$defs/")
        .or_else(|| r.strip_prefix("#/definitions/"))
        .unwrap_or(r)
}

/// Follow a `$ref` pointer to its definition, or return the schema as-is.
fn resolve_schema_ref<'a>(
    schema: &'a serde_json::Value,
    root: &'a serde_json::Value,
) -> &'a serde_json::Value {
    schema
        .get("$ref")
        .and_then(|v| v.as_str())
        .and_then(|r| get_definition(root, strip_ref_prefix(r)))
        .unwrap_or(schema)
}

/// Derive a compact type label from a JSON Schema property.
/// Returns (display_name, Option<definition_name>) for nested types.
fn schema_type_label(
    schema: &serde_json::Value,
    root: &serde_json::Value,
) -> (String, Option<String>) {
    // Direct $ref
    if let Some(r) = schema.get("$ref").and_then(|v| v.as_str()) {
        let name = strip_ref_prefix(r).to_string();
        return (name.clone(), Some(name));
    }

    // anyOf — schemars uses this for Option<T> (non-nullable mode)
    if let Some(any_of) = schema.get("anyOf").and_then(|v| v.as_array()) {
        let non_null: Vec<&serde_json::Value> = any_of
            .iter()
            .filter(|s| s.get("type").and_then(|t| t.as_str()) != Some("null"))
            .collect();
        if non_null.len() == 1 {
            return schema_type_label(non_null[0], root);
        }
    }

    // type keyword — may be a string or an array (e.g. ["integer", "null"] for Option<T>)
    if let Some(ty) = schema.get("type") {
        let type_str = if let Some(s) = ty.as_str() {
            s.to_string()
        } else if let Some(arr) = ty.as_array() {
            // Filter out "null" (schemars' Option<T> encoding) and take the real type
            arr.iter()
                .filter_map(|v| v.as_str())
                .find(|s| *s != "null")
                .unwrap_or("any")
                .to_string()
        } else {
            return ("any".into(), None);
        };

        match type_str.as_str() {
            "array" => {
                if let Some(items) = schema.get("items") {
                    let (inner, ref_name) = schema_type_label(items, root);
                    (format!("{}[]", inner), ref_name)
                } else {
                    ("array".into(), None)
                }
            }
            _ => (type_str, None),
        }
    } else {
        ("any".into(), None)
    }
}

/// Extract the description from a property schema, resolving $ref if needed.
fn prop_description(schema: &serde_json::Value, root: &serde_json::Value) -> String {
    // Check the property itself first (description may live alongside $ref or anyOf)
    if let Some(d) = schema.get("description").and_then(|v| v.as_str()) {
        return d.to_string();
    }
    // Resolve $ref and check there
    let resolved = resolve_schema_ref(schema, root);
    if !std::ptr::eq(resolved, schema) {
        if let Some(d) = resolved.get("description").and_then(|v| v.as_str()) {
            return d.to_string();
        }
    }
    String::new()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn params_help_resolves_optional_types() {
        let help = params_help::<utility::CalculateParams>();
        assert!(help.contains("expression"), "missing required field");
        assert!(help.contains("string"), "expression should be string");
        assert!(help.contains("roundTo?"), "optional field should have ?");
        assert!(help.contains("integer"), "roundTo should be integer");
        assert!(!help.contains("any"), "no unresolved 'any' types: {}", help);
    }

    #[test]
    fn params_help_shows_nested_definitions() {
        let help = params_help::<composite::FinishInvoiceParams>();
        assert!(help.contains("LineItem"), "should reference LineItem");
        assert!(
            help.contains("LineItem:"),
            "should show LineItem definition"
        );
        assert!(help.contains("unitPrice"), "LineItem should show unitPrice");
    }

    #[test]
    fn params_help_shows_descriptions() {
        let help = params_help::<composite::FinishInvoiceParams>();
        assert!(
            help.contains("Invoice currency"),
            "should show currency description: {}",
            help
        );
    }
}

/// Inject `--params` schema help into each subcommand's `after_long_help`.
pub fn augment_subcommands(mut cmd: clap::Command) -> clap::Command {
    use composite::*;
    use escape_hatch::*;
    use utility::*;

    let schemas: &[(&str, String)] = &[
        ("list-contacts", params_help::<ListContactsParams>()),
        ("get-contact", params_help::<GetContactParams>()),
        ("create-contact", params_help::<CreateContactParams>()),
        ("update-contact", params_help::<UpdateContactParams>()),
        ("delete-contact", params_help::<DeleteContactParams>()),
        (
            "create-expenses-account",
            params_help::<CreateExpensesAccountParams>(),
        ),
        ("list-documents", params_help::<ListDocumentsParams>()),
        ("get-document", params_help::<GetDocumentParams>()),
        ("send-document", params_help::<SendDocumentParams>()),
        ("update-document", params_help::<UpdateDocumentParams>()),
        (
            "list-numbering-series",
            params_help::<ListNumberingSeriesParams>(),
        ),
        ("pay-document", params_help::<PayDocumentParams>()),
        ("calculate", params_help::<CalculateParams>()),
        ("get-exchange-rate", params_help::<GetExchangeRateParams>()),
        (
            "begin-invoice-upload",
            params_help::<BeginInvoiceUploadParams>(),
        ),
        (
            "finish-invoice-upload",
            params_help::<FinishInvoiceParams>(),
        ),
        ("begin-recreate", params_help::<BeginRecreateParams>()),
        ("finish-recreate", params_help::<FinishRecreateParams>()),
        ("render-pdf", params_help::<PdfPathParams>()),
        (
            "generate-lsi",
            params_help::<crate::lsi::types::GenerateLsiParams>(),
        ),
    ];

    for (name, help) in schemas {
        cmd = cmd.mut_subcommand(name, |sub| sub.after_long_help(help.clone()));
    }
    cmd
}
