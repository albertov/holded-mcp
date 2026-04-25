use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use base64::Engine;
use rmcp::handler::server::tool::ToolCallContext;
use rmcp::model::{
    CallToolRequestParam, CallToolResult, Content, GetPromptResult, Implementation,
    InitializeResult, PaginatedRequestParam, ServerCapabilities, ToolsCapability,
};
use rmcp::service::RequestContext;
use rmcp::{RoleServer, ServerHandler, tool};

use crate::date::IsoDate;
use crate::holded::client::HoldedClient;
use crate::holded::types::{
    Address, ContactDefaults, NewContact, NewDocument, NewDocumentItem, NewExpensesAccount,
    NewPayment, SendDocument, Tax, UpdateContact,
};
use crate::tools::composite::{
    DocumentCreationInput, DocumentCreationResult, FinishInvoiceParams, PendingRecreate,
    PendingUpload,
};
use crate::tools::escape_hatch::*;
use crate::tools::utility::{CalculateParams, calculate};

const INSTRUCTIONS: &str = include_str!("../prompts/instructions.md");
const PROCESS_INVOICE_PROMPT: &str = include_str!("../prompts/process-invoice.md");
const INVOICE_LOOP_PROMPT: &str = include_str!("../prompts/invoice-loop.md");
const REVIEW_LOOP_PROMPT: &str = include_str!("../prompts/review-loop.md");

const STEP4_INTERACTIVE: &str = r#"Pause and present this report to the user:

```
## Review: [Invoice Number] — [Supplier Name]

**Invoice:** [Invoice Number](https://app.holded.com/expenses#open:purchase-[doc_id])
**Contact:** [Supplier Name](https://app.holded.com/contacts/[contact_id])
**Status:** ⚠️ Discrepancies found

### Invoice Data
| Field | PDF Value | Stored Value | Match |
|-------|-----------|-------------|-------|
| Invoice # | FAC-2026-042 | FAC-2026-042 | ✅ |
| Date | 2026-02-12 | 2026-02-12 | ✅ |
| Item 1 desc | Consulting | Consultig | ❌ |
| Item 1 price | 100.50 | 100.50 | ✅ |
| Total | 121.61 | 121.61 | ✅ |

### Contact Data
| Field | PDF Value | Stored Value | Match |
|-------|-----------|-------------|-------|
| Name | Acme Corp | Acme Corp | ✅ |
| NIF | B12345678 | B12345678 | ✅ |
| Address | Calle Mayor 1 | Calle Mayor 2 | ❌ |
| Tax Op. | general | general | ✅ |

### Proposed Fixes
- **Document:** Update item 1 description from "Consultig" to "Consulting"
- **Contact:** Update address from "Calle Mayor 2" to "Calle Mayor 1"

**Shall I apply these fixes?** (yes/no/skip)
```

**Wait for user confirmation before making any changes.**"#;

const STEP4_NON_INTERACTIVE: &str = r#"**MANDATORY: WRITE BEFORE MOVING ON.** You MUST append every discrepancy to the report file (`${REPORT_FILE}`) BEFORE compressing or advancing to the next document. Skipping the write is a critical failure — the entire purpose of this loop is to produce the report file. If you move to the next invoice without writing, the discrepancy is lost forever and the report is incomplete. The sequence is always: find discrepancy → write to file → compress → next document. Never reorder, never skip the write.

Do not stop, do not pause, do not ask for confirmation, do not apply fixes. A discrepancy is not an error — it is expected output. Keep going until every document in the date range has been reviewed.

Use the following format — append one block per document with issues:

```
## [Invoice Number] — [Supplier Name]
- **Link:** [Invoice Number](https://app.holded.com/expenses#open:purchase-[doc_id])
- **Contact:** [Supplier Name](https://app.holded.com/contacts/[contact_id])
- **Status:** [draft | approved]

### Document discrepancies
- [field]: PDF shows "[pdf_value]", stored as "[stored_value]"

### Contact discrepancies
- [field]: PDF shows "[pdf_value]", stored as "[stored_value]"
```

If the file does not exist, create it with a header line: `# Review Report — ${DATE_FROM} to ${DATE_TO}`.

At the end of the loop, report how many documents were reviewed, how many had discrepancies, and the path to the report file."#;

const STEP5_INTERACTIVE: &str = r#"### Step 5: Apply Fixes (if confirmed)

#### Fixing Invoice Data

Call `update_document` with the corrected fields:
```
update_document(
  doc_type="invoiceproviders",
  document_id="<doc_id>",
  items=[...corrected items...],
  date="2026-02-12",
  expenses_account="Services"
)
```

**Draft-only limitation:** `update_document` only works on un-approved (draft) documents. If the document is already approved (status ≠ 0), report this to the user:
```
⚠️ Document [doc_id] is approved and cannot be modified via API.
Manual correction needed in Holded UI.
```

#### Fixing Contact Data

Call `update_contact` with only the fields that need correction:
```
update_contact(
  contact_id="<contact_id>",
  address="Calle Mayor 1"
)
```

Contact updates are partial — only the fields you provide are changed. This is safe to apply on any contact regardless of document status."#;


#[derive(Clone)]
pub struct HoldedMcp {
    client: HoldedClient,
    pending_uploads: Arc<Mutex<HashMap<uuid::Uuid, PendingUpload>>>,
    pending_recreates: Arc<Mutex<HashMap<uuid::Uuid, PendingRecreate>>>,
    exchange_client: Option<Arc<crate::exchange::ExchangeRateClient>>,
}

impl HoldedMcp {
    pub fn new(
        client: HoldedClient,
        exchange_client: Option<crate::exchange::ExchangeRateClient>,
    ) -> Self {
        Self {
            client,
            pending_uploads: Arc::new(Mutex::new(HashMap::new())),
            pending_recreates: Arc::new(Mutex::new(HashMap::new())),
            exchange_client: exchange_client.map(Arc::new),
        }
    }

    pub fn spawn_cleanup_task(&self) {
        let uploads = self.pending_uploads.clone();
        let recreates = self.pending_recreates.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                let now = std::time::Instant::now();
                let ttl = std::time::Duration::from_secs(1800);

                {
                    let mut uploads = uploads.lock().unwrap();
                    let expired: Vec<_> = uploads
                        .iter()
                        .filter(|(_, v)| now.duration_since(v.created_at) > ttl)
                        .map(|(k, _)| *k)
                        .collect();
                    for id in &expired {
                        uploads.remove(id);
                        tracing::warn!(?id, "Cleaned up expired upload session");
                    }
                }

                {
                    let mut recreates = recreates.lock().unwrap();
                    let expired: Vec<_> = recreates
                        .iter()
                        .filter(|(_, v)| now.duration_since(v.created_at) > ttl)
                        .map(|(k, _)| *k)
                        .collect();
                    for id in &expired {
                        recreates.remove(id);
                        tracing::warn!(?id, "Cleaned up expired recreate session");
                    }
                }
            }
        });
    }

    pub fn insert_pending_upload_sync(
        &self,
        uuid: uuid::Uuid,
        pdf_bytes: Vec<u8>,
        filename: String,
    ) {
        let mut uploads = self.pending_uploads.lock().unwrap();
        uploads.insert(
            uuid,
            PendingUpload {
                id: uuid,
                pdf_bytes,
                filename,
                created_at: std::time::Instant::now(),
            },
        );
    }

    pub fn has_pending_upload(&self, uuid: &uuid::Uuid) -> bool {
        self.pending_uploads.lock().unwrap().contains_key(uuid)
    }

    pub fn has_pending_recreate(&self, uuid: &uuid::Uuid) -> bool {
        self.pending_recreates.lock().unwrap().contains_key(uuid)
    }

    pub fn insert_pending_recreate_sync(
        &self,
        session: PendingRecreate,
    ) {
        let mut recreates = self.pending_recreates.lock().unwrap();
        recreates.insert(session.id, session);
    }
}

impl ServerHandler for HoldedMcp {
    fn get_info(&self) -> InitializeResult {
        let caps = ServerCapabilities {
            tools: Some(ToolsCapability { list_changed: None }),
            ..Default::default()
        };

        InitializeResult {
            protocol_version: Default::default(),
            capabilities: caps,
            server_info: Implementation {
                name: "holded-mcp".into(),
                version: "0.1.0".into(),
            },
            instructions: Some(INSTRUCTIONS.into()),
        }
    }

    async fn list_tools(
        &self,
        _request: rmcp::model::PaginatedRequestParam,
        _context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::ListToolsResult, rmcp::Error> {
        let tools = vec![
            Self::begin_invoice_upload_tool_attr(),
            Self::finish_invoice_upload_tool_attr(),
            Self::find_or_create_supplier_tool_attr(),
            Self::calculate_tool_attr(),
            Self::list_contacts_tool_attr(),
            Self::get_contact_tool_attr(),
            Self::create_contact_tool_attr(),
            Self::update_contact_tool_attr(),
            Self::delete_contact_tool_attr(),
            Self::list_taxes_tool_attr(),
            Self::list_expenses_accounts_tool_attr(),
            Self::create_expenses_account_tool_attr(),
            Self::list_documents_tool_attr(),
            Self::get_document_tool_attr(),
            Self::send_document_tool_attr(),
            Self::list_numbering_series_tool_attr(),
            Self::list_treasuries_tool_attr(),
            Self::pay_document_tool_attr(),
            Self::render_pdf_tool_attr(),
            Self::update_document_tool_attr(),
            Self::get_exchange_rate_tool_attr(),
            Self::begin_recreate_tool_attr(),
            Self::finish_recreate_tool_attr(),
        ];
        Ok(rmcp::model::ListToolsResult {
            tools,
            next_cursor: None,
        })
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParam,
        context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::CallToolResult, rmcp::Error> {
        let tcc = ToolCallContext::new(self, request, context);
        match tcc.name() {
            "begin_invoice_upload" => Self::begin_invoice_upload_tool_call(tcc).await,
            "finish_invoice_upload" => Self::finish_invoice_upload_tool_call(tcc).await,
            "find_or_create_supplier" => Self::find_or_create_supplier_tool_call(tcc).await,
            "calculate" => Self::calculate_tool_call(tcc).await,
            "list_contacts" => Self::list_contacts_tool_call(tcc).await,
            "get_contact" => Self::get_contact_tool_call(tcc).await,
            "create_contact" => Self::create_contact_tool_call(tcc).await,
            "update_contact" => Self::update_contact_tool_call(tcc).await,
            "delete_contact" => Self::delete_contact_tool_call(tcc).await,
            "list_taxes" => Self::list_taxes_tool_call(tcc).await,
            "list_expenses_accounts" => Self::list_expenses_accounts_tool_call(tcc).await,
            "create_expenses_account" => Self::create_expenses_account_tool_call(tcc).await,
            "list_documents" => Self::list_documents_tool_call(tcc).await,
            "get_document" => Self::get_document_tool_call(tcc).await,
            "send_document" => Self::send_document_tool_call(tcc).await,
            "list_numbering_series" => Self::list_numbering_series_tool_call(tcc).await,
            "list_treasuries" => Self::list_treasuries_tool_call(tcc).await,
            "pay_document" => Self::pay_document_tool_call(tcc).await,
            "render_pdf" => Self::render_pdf_tool_call(tcc).await,
            "update_document" => Self::update_document_tool_call(tcc).await,
            "get_exchange_rate" => Self::get_exchange_rate_tool_call(tcc).await,
            "begin_recreate" => Self::begin_recreate_tool_call(tcc).await,
            "finish_recreate" => Self::finish_recreate_tool_call(tcc).await,
            _ => Err(rmcp::Error::invalid_params("unknown tool", None)),
        }
    }

    async fn list_prompts(
        &self,
        _request: PaginatedRequestParam,
        _context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::ListPromptsResult, rmcp::Error> {
        Ok(rmcp::model::ListPromptsResult {
            prompts: vec![
                rmcp::model::Prompt {
                    name: "process_invoice".into(),
                    description: Some(
                        "Full two-phase workflow for processing invoices from PDF to Holded".into(),
                    ),
                    arguments: None,
                },
                rmcp::model::Prompt {
                    name: "invoice_loop".into(),
                    description: Some(
                        "Process invoices from a directory one at a time: import into Holded, hide processed file, compress context. Designed for autonomous loop iteration."
                            .into(),
                    ),
                    arguments: Some(vec![rmcp::model::PromptArgument {
                        name: "invoice_dir".into(),
                        description: Some(
                            "Absolute path to the directory containing invoice PDFs".into(),
                        ),
                        required: Some(true),
                    }]),
                },
                rmcp::model::Prompt {
                    name: "review_loop".into(),
                    description: Some(
                        "Review purchase invoices for a date range: visually verify each against its PDF, check contact data, report and fix discrepancies. Designed for autonomous loop iteration."
                            .into(),
                    ),
                    arguments: Some(vec![
                        rmcp::model::PromptArgument {
                            name: "date_from".into(),
                            description: Some(
                                "Start date in ISO format (YYYY-MM-DD)".into(),
                            ),
                            required: Some(true),
                        },
                        rmcp::model::PromptArgument {
                            name: "date_to".into(),
                            description: Some(
                                "End date in ISO format (YYYY-MM-DD)".into(),
                            ),
                            required: Some(true),
                        },
                        rmcp::model::PromptArgument {
                            name: "output_file".into(),
                            description: Some(
                                "If provided, run non-interactively: log discrepancies to this file instead of pausing for confirmation"
                                    .into(),
                            ),
                            required: Some(false),
                        },
                    ]),
                },
            ],
            next_cursor: None,
        })
    }

    async fn get_prompt(
        &self,
        request: rmcp::model::GetPromptRequestParam,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResult, rmcp::Error> {
        match request.name.as_str() {
            "process_invoice" => Ok(GetPromptResult {
                description: Some(
                    "Full two-phase workflow for processing invoices from PDF to Holded".into(),
                ),
                messages: vec![rmcp::model::PromptMessage {
                    role: rmcp::model::PromptMessageRole::User,
                    content: rmcp::model::PromptMessageContent::text(PROCESS_INVOICE_PROMPT),
                }],
            }),
            "invoice_loop" => {
                let invoice_dir = request
                    .arguments
                    .as_ref()
                    .and_then(|args| args.get("invoice_dir"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        rmcp::Error::invalid_params(
                            "missing required argument: invoice_dir",
                            None,
                        )
                    })?;

                let prompt_text =
                    INVOICE_LOOP_PROMPT.replace("${INVOICE_DIR}", invoice_dir);

                Ok(GetPromptResult {
                    description: Some(
                        "Process invoices from a directory one at a time: import, hide, compress"
                            .into(),
                    ),
                    messages: vec![rmcp::model::PromptMessage {
                        role: rmcp::model::PromptMessageRole::User,
                        content: rmcp::model::PromptMessageContent::text(prompt_text),
                    }],
                })
            }
            "review_loop" => {
                let date_from = request
                    .arguments
                    .as_ref()
                    .and_then(|args| args.get("date_from"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        rmcp::Error::invalid_params(
                            "missing required argument: date_from",
                            None,
                        )
                    })?;
                let date_to = request
                    .arguments
                    .as_ref()
                    .and_then(|args| args.get("date_to"))
                    .and_then(|v| v.as_str())
                    .ok_or_else(|| {
                        rmcp::Error::invalid_params(
                            "missing required argument: date_to",
                            None,
                        )
                    })?;

                let output_file = request
                    .arguments
                    .as_ref()
                    .and_then(|args| args.get("output_file"))
                    .and_then(|v| v.as_str());

                let (interactive_label, mode_instructions, step4_block, step5_block, checklist_item, report_file) = if let Some(file) = output_file {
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
                        file,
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

                Ok(GetPromptResult {
                    description: Some(
                        "Review purchase invoices for a date range: verify against PDF, check contacts, fix discrepancies"
                            .into(),
                    ),
                    messages: vec![rmcp::model::PromptMessage {
                        role: rmcp::model::PromptMessageRole::User,
                        content: rmcp::model::PromptMessageContent::text(prompt_text),
                    }],
                })
            }
            _ => Err(rmcp::Error::invalid_params("unknown prompt", None)),
        }
    }
}

// -- Composite Tools --

impl HoldedMcp {
    #[tool(name = "begin_invoice_upload", description = "Read a PDF invoice and render pages as images for analysis", vis = pub)]
    pub async fn begin_invoice_upload(
        &self,
        #[tool(param)] pdf_path: String,
    ) -> Result<CallToolResult, rmcp::Error> {
        self.begin_invoice_upload_impl(&pdf_path).await
    }

    async fn begin_invoice_upload_impl(
        &self,
        pdf_path: &str,
    ) -> Result<CallToolResult, rmcp::Error> {
        let pdf_bytes = std::fs::read(pdf_path).map_err(|e| {
            rmcp::Error::invalid_params(format!("Failed to read file '{}': {}", pdf_path, e), None)
        })?;

        if !pdf_bytes.starts_with(b"%PDF") {
            return Err(rmcp::Error::invalid_params("File is not a valid PDF", None));
        }

        let uuid = uuid::Uuid::new_v4();
        let pages = crate::pdf::render_pdf_to_png(&pdf_bytes, 300).map_err(|e| {
            rmcp::Error::invalid_params(format!("Failed to render PDF: {}", e), None)
        })?;

        let page_count = pages.len();

        {
            let mut uploads = self.pending_uploads.lock().unwrap();
            uploads.insert(
                uuid,
                PendingUpload {
                    id: uuid,
                    pdf_bytes,
                    filename: pdf_path.to_string(),
                    created_at: std::time::Instant::now(),
                },
            );
        }

        let metadata = serde_json::json!({
            "uuid": uuid.to_string(),
            "pages": page_count,
        })
        .to_string();

        let mut content = Vec::with_capacity(page_count + 1);
        content.push(Content::text(metadata));

        for page_png in pages {
            let base64_png = base64::engine::general_purpose::STANDARD.encode(page_png);
            content.push(Content::image(base64_png, "image/png"));
        }

        Ok(CallToolResult::success(content))
    }

    #[tool(name = "finish_invoice_upload", description = "Complete purchase invoice upload with extracted data. docType must be 'purchase' (purchase invoice from a supplier) or 'purchaserefund' (refund/credit from a supplier). Sales-side document types are not supported.", vis = pub)]
    pub async fn finish_invoice_upload(
        &self,
        #[tool(param)] params: FinishInvoiceParams,
    ) -> String {
        match self.finish_invoice_upload_impl(&params).await {
            Ok(s) => s,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn finish_invoice_upload_impl(
        &self,
        params: &FinishInvoiceParams,
    ) -> Result<String, String> {
        let uuid =
            uuid::Uuid::parse_str(&params.uuid).map_err(|e| format!("Invalid UUID: {}", e))?;

        let upload = {
            let uploads = self.pending_uploads.lock().unwrap();
            uploads.get(&uuid).cloned().ok_or_else(|| {
                "Upload session not found or expired. Call begin_invoice_upload again.".to_string()
            })?
        };

        // Only purchase-side document types are supported
        if !is_purchase_side(&params.doc_type) {
            return Err(format!(
                "Unsupported docType '{}'. This tool only supports 'purchase' and 'purchaserefund'. \
                 Use the Holded web UI or API directly for sales-side documents.",
                params.doc_type
            ));
        }

        // send_email is not supported for purchase documents
        if params.send_email.is_some() {
            return Err("send_email is not supported for purchase documents. \
                 Use send_document after creation instead."
                .to_string());
        }

        // Build shared input
        let input = DocumentCreationInput {
            doc_type: params.doc_type.clone(),
            contact_name: params.contact_name.clone(),
            contact_nif: params.contact_nif.clone(),
            contact_address: params.contact_address.clone(),
            contact_city: params.contact_city.clone(),
            contact_postal_code: params.contact_postal_code.clone(),
            contact_province: params.contact_province.clone(),
            contact_country: params.contact_country.clone(),
            supplier_invoice_num: Some(params.supplier_invoice_num.clone()),
            date: params.date.clone(),
            due_date: params.due_date.clone(),
            notes: params.notes.clone(),
            items: params.items.clone(),
            expenses_account: params.expenses_account.clone(),
            numbering_series: params.numbering_series.clone(),
            currency: params.currency.clone(),
            total: params.total.clone(),
            pdf_bytes: upload.pdf_bytes.clone(),
            filename: upload.filename.clone(),
        };

        // Run shared pipeline: resolve → create → verify → attach
        let creation = self.create_verify_attach_document(&input).await?;

        // Consume the session so retries don't create duplicates
        {
            self.pending_uploads.lock().unwrap().remove(&uuid);
        }

        // Build response
        let mut result = serde_json::json!({
            "doc_id": creation.doc_id,
            "invoice_num": creation.invoice_num,
            "supplier_invoice_num": params.supplier_invoice_num.clone(),
            "contact_id": creation.contact_id,
            "contact_created": creation.contact_created,
            "total": creation.total,
            "email_sent": null,
            "warnings": creation.warnings,
        });
        if let Some(rate) = creation.currency_change {
            result["currency_change"] = serde_json::json!(rate);
        }
        Ok(result.to_string())
    }

    #[tool(
        name = "begin_recreate",
        description = "Prepare a draft purchase document for recreation. Returns the document's PDF as rendered page images. Use this when a document has incorrect currency, exchange rate, or other immutable fields that cannot be fixed via update_document.\n\n⛔ NEVER call get_document on a document you are recreating — not before begin_recreate, not between begin_recreate and finish_recreate, not at any point during the recreate workflow. The old document's metadata is WRONG (that is why you are recreating it). Reading it will contaminate your extraction with incorrect values. Extract ALL data fresh from the PDF images returned here, then call finish_recreate.",
        vis = pub
    )]
    pub async fn begin_recreate(
        &self,
        #[tool(param)] params: crate::tools::composite::BeginRecreateParams,
    ) -> Result<CallToolResult, rmcp::Error> {
        self.begin_recreate_impl(&params).await
    }

    async fn begin_recreate_impl(
        &self,
        params: &crate::tools::composite::BeginRecreateParams,
    ) -> Result<CallToolResult, rmcp::Error> {
        // Validate doc_type is purchase-side
        if !is_purchase_side(&params.doc_type) {
            return Err(rmcp::Error::invalid_params(
                format!(
                    "begin_recreate only supports purchase-side document types \
                     (purchase, purchaserefund). Got: {}",
                    params.doc_type
                ),
                None,
            ));
        }

        // Fetch document
        let doc = self
            .client
            .get_document(&params.doc_type, &params.document_id)
            .await
            .map_err(|e| {
                rmcp::Error::invalid_params(format!("Failed to get document: {}", e), None)
            })?;

        // Validate draft status
        if doc.status.unwrap_or(0) != 0 {
            return Err(rmcp::Error::invalid_params(
                format!(
                    "Document {} is approved (status {}). Only draft documents (status 0) \
                     can be recreated. Use the Holded UI for approved documents.",
                    params.document_id,
                    doc.status.unwrap_or(0)
                ),
                None,
            ));
        }

        // Download PDF
        let pdf_bytes = self
            .client
            .get_document_pdf(&params.doc_type, &params.document_id)
            .await
            .map_err(|e| {
                rmcp::Error::invalid_params(
                    format!(
                        "Could not download PDF for document {}. The document may not have \
                         an attached PDF. Cannot proceed with recreation without the original \
                         PDF: {}",
                        params.document_id, e
                    ),
                    None,
                )
            })?;

        if pdf_bytes.is_empty() {
            return Err(rmcp::Error::invalid_params(
                format!(
                    "Could not download PDF for document {}. The document may not have \
                     an attached PDF. Cannot proceed with recreation without the original PDF.",
                    params.document_id
                ),
                None,
            ));
        }

        // Render PDF to PNG
        let pages = crate::pdf::render_pdf_to_png(&pdf_bytes, 300).map_err(|e| {
            rmcp::Error::invalid_params(format!("Failed to render PDF: {}", e), None)
        })?;
        let page_count = pages.len();

        // Store recreate session
        let uuid = uuid::Uuid::new_v4();
        let filename = format!("recreate-{}.pdf", params.document_id);
        {
            let mut recreates = self.pending_recreates.lock().unwrap();
            recreates.insert(
                uuid,
                PendingRecreate {
                    id: uuid,
                    doc_type: params.doc_type.clone(),
                    document_id: params.document_id.clone(),
                    pdf_bytes,
                    filename,
                    old_document: doc.clone(),
                    created_at: std::time::Instant::now(),
                },
            );
        }

        let metadata = serde_json::json!({
            "uuid": uuid.to_string(),
            "pages": page_count,
            "instructions": "Extract ALL data from the PDF images below. \
                Do NOT call get_document — the old document's data is wrong. \
                After extraction, call finish_recreate with the corrected values.",
        });

        let mut content = Vec::with_capacity(page_count + 1);
        content.push(Content::text(metadata.to_string()));

        for page_png in pages {
            let base64_png = base64::engine::general_purpose::STANDARD.encode(page_png);
            content.push(Content::image(base64_png, "image/png"));
        }

        Ok(CallToolResult::success(content))
    }

    #[tool(
        name = "finish_recreate",
        description = "Complete draft document recreation. Provide corrected data extracted ONLY from the PDF images returned by begin_recreate.\n\n⛔ NEVER use data from get_document — those return the old WRONG values. Every field you pass here must come from your reading of the PDF images.\n\nCreates a new document with the corrected data, attaches the original PDF, verifies the result, then deletes the old document. Returns the same data as finish_invoice_upload plus old_document_id and old_document_deleted fields.",
        vis = pub
    )]
    pub async fn finish_recreate(
        &self,
        #[tool(param)] params: crate::tools::composite::FinishRecreateParams,
    ) -> String {
        match self.finish_recreate_impl(&params).await {
            Ok(s) => s,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn finish_recreate_impl(
        &self,
        params: &crate::tools::composite::FinishRecreateParams,
    ) -> Result<String, String> {
        let uuid =
            uuid::Uuid::parse_str(&params.uuid).map_err(|e| format!("Invalid UUID: {}", e))?;

        // Validate doc_type is purchase-side
        if !is_purchase_side(&params.doc_type) {
            return Err(format!(
                "finish_recreate only supports purchase-side document types \
                 (purchase, purchaserefund). Got: {}",
                params.doc_type
            ));
        }

        // Retrieve recreate session
        let session = {
            let mut recreates = self.pending_recreates.lock().unwrap();
            recreates.remove(&uuid).ok_or_else(|| {
                "Recreate session not found or expired. Call begin_recreate again.".to_string()
            })?
        };

        // Validate doc_type matches
        if params.doc_type != session.doc_type {
            return Err(format!(
                "doc_type mismatch: begin_recreate used '{}' but finish_recreate received '{}'. \
                 Use the same doc_type for both calls.",
                session.doc_type, params.doc_type
            ));
        }

        // Build shared input from recreate params + session
        let input = DocumentCreationInput {
            doc_type: params.doc_type.clone(),
            contact_name: params.contact_name.clone(),
            contact_nif: params.contact_nif.clone(),
            contact_address: params.contact_address.clone(),
            contact_city: params.contact_city.clone(),
            contact_postal_code: params.contact_postal_code.clone(),
            contact_province: params.contact_province.clone(),
            contact_country: params.contact_country.clone(),
            supplier_invoice_num: params.supplier_invoice_num.clone(),
            date: params.date.clone(),
            due_date: params.due_date.clone(),
            notes: params.notes.clone(),
            items: params.items.clone(),
            expenses_account: params.expenses_account.clone(),
            numbering_series: params.numbering_series.clone(),
            currency: params.currency.clone(),
            total: params.total.clone(),
            pdf_bytes: session.pdf_bytes,
            filename: session.filename,
        };

        // Run shared pipeline: resolve → create → verify → attach
        let creation = self.create_verify_attach_document(&input).await?;

        // Delete old document (only after verification + attachment succeed)
        let (old_document_deleted, warnings) = match self
            .client
            .delete_document(&session.doc_type, &session.document_id)
            .await
        {
            Ok(_) => (true, creation.warnings),
            Err(e) => {
                let mut warnings = creation.warnings;
                warnings.push(format!(
                    "New document created successfully but failed to delete old document {}: {}. \
                     Please delete it manually.",
                    session.document_id, e
                ));
                (false, warnings)
            }
        };

        // Build response
        let mut result = serde_json::json!({
            "doc_id": creation.doc_id,
            "invoice_num": creation.invoice_num,
            "supplier_invoice_num": params.supplier_invoice_num,
            "contact_id": creation.contact_id,
            "contact_created": creation.contact_created,
            "total": creation.total,
            "email_sent": null,
            "warnings": warnings,
            "old_document_id": session.document_id,
            "old_document_deleted": old_document_deleted,
        });
        if let Some(rate) = creation.currency_change {
            result["currency_change"] = serde_json::json!(rate);
        }
        Ok(result.to_string())
    }

    /// Shared pipeline: resolve contact → resolve items → build doc → create → verify → attach PDF.
    ///
    /// Used by both `finish_invoice_upload` and `finish_recreate`. Does NOT handle
    /// email sending or old-document deletion — callers add those steps themselves.
    async fn create_verify_attach_document(
        &self,
        input: &DocumentCreationInput,
    ) -> Result<DocumentCreationResult, String> {
        let mut warnings = Vec::new();

        // Normalize total decimal separator
        let total = input.total.as_ref().map(|t| {
            let (norm, modified) = normalize_decimal(t);
            if modified {
                warnings.push(format!(
                    "Normalized total decimal separator: '{}' → '{}'",
                    t, norm
                ));
            }
            norm
        });

        // Resolve contact
        let (contact_id, contact_created) =
            resolve_or_create_contact_from_input(&self.client, input).await?;

        // Resolve taxes, normalize item decimals, build line items
        let (items, item_warnings, resolved_exp_account_id) = resolve_line_items(
            &self.client,
            &input.doc_type,
            &input.items,
            &input.expenses_account,
        )
        .await?;
        warnings.extend(item_warnings);

        let submitted_items_count = items.len();

        // Resolve numbering series
        let num_serie_id = if let Some(ref series) = input.numbering_series {
            resolve_numbering_series(&self.client, &input.doc_type, series).await?
        } else {
            None
        };

        // Build document
        let invoice_date = IsoDate::parse(&input.date).map_err(|e| e.to_string())?;
        let date_ts = invoice_date.to_timestamp();

        let due_date_ts = input
            .due_date
            .as_ref()
            .and_then(|d| IsoDate::parse(d).ok().map(|d| d.to_timestamp()));

        let invoice_num = input.supplier_invoice_num.clone();

        // Resolve exchange rate for non-EUR currencies
        let currency_upper = input.currency.to_uppercase();
        let currency_change: Option<f64> = if currency_upper != "EUR" {
            let exchange = self.exchange_client.as_ref().ok_or_else(|| {
                "CURRENCYLAYER_API_KEY not set. Cannot create non-EUR invoices \
                 without exchange rate configuration."
                    .to_string()
            })?;
            let currency: crate::exchange::Currency = currency_upper
                .parse()
                .map_err(|e: crate::exchange::ExchangeError| e.to_string())?;
            let change = exchange
                .get_currency_change(invoice_date, currency)
                .await
                .map_err(|e| format!("Failed to fetch exchange rate: {e}"))?;
            let rate = rust_decimal::Decimal::ONE / change;
            warnings.push(format!(
                "Exchange rate for {}: 1 {} = {} EUR (currencyChange={})",
                input.date, currency_upper, rate, change
            ));
            use rust_decimal::prelude::ToPrimitive;
            Some(
                change
                    .to_f64()
                    .ok_or_else(|| "Failed to convert exchange rate to f64".to_string())?,
            )
        } else {
            None
        };

        let new_doc = NewDocument {
            contact_id: contact_id.clone(),
            contact_code: input.contact_nif.clone(),
            contact_name: Some(input.contact_name.clone()),
            date: date_ts,
            due_date: due_date_ts,
            notes: input.notes.clone(),
            items,
            invoice_num,
            num_serie_id,
            currency: Some(input.currency.clone()),
            currency_change,
            apply_contact_defaults: false,
        };

        // Create document
        let doc = self
            .client
            .create_document(&input.doc_type, &new_doc)
            .await
            .map_err(|e| format!("Failed to create document: {}", e))?;

        // Post-creation verification: read back the stored document and compare
        let stored = self
            .client
            .get_document(&input.doc_type, &doc.id)
            .await
            .map_err(|e| {
                format!(
                    "Document created (id={}) but verification read-back failed: {}",
                    doc.id, e
                )
            })?;

        let mut verification_errors = Vec::new();

        // Check items count
        if submitted_items_count > 0 && stored.items.is_empty() {
            verification_errors.push(format!(
                "Items lost: submitted {} item(s) but stored 0",
                submitted_items_count
            ));
        }

        // Check total with precision-safe comparison
        if let Some(ref submitted_total) = total {
            let submitted_dec: Option<rust_decimal::Decimal> = submitted_total.parse().ok();
            let stored_dec: Option<rust_decimal::Decimal> =
                stored.total.as_deref().and_then(|t| t.parse().ok());

            match (submitted_dec, stored_dec) {
                (Some(sub), Some(sto)) => {
                    let (expected_face_value, is_converted) =
                        if let Some(ref rate_str) = stored.currency_change {
                            if let Ok(rate) = rate_str.parse::<rust_decimal::Decimal>() {
                                if rate != rust_decimal::Decimal::ONE {
                                    (sto * rate, true)
                                } else {
                                    (sto, false)
                                }
                            } else {
                                (sto, false)
                            }
                        } else {
                            (sto, false)
                        };

                    let tolerance = if is_converted {
                        // Holded truncates currencyChange to ~2 decimal places,
                        // so round-trip conversion (stored EUR × rate → original
                        // currency) introduces drift proportional to the total.
                        // Use 0.5% of submitted total with a floor of 1.0.
                        let pct = sub.abs() * rust_decimal::Decimal::new(5, 3); // 0.005
                        std::cmp::max(rust_decimal::Decimal::ONE, pct)
                    } else {
                        rust_decimal::Decimal::new(1, 2) // 0.01
                    };

                    if sub != rust_decimal::Decimal::ZERO
                        && expected_face_value == rust_decimal::Decimal::ZERO
                    {
                        verification_errors.push(format!(
                            "Total mismatch: submitted {} but stored 0. Check decimal separator (use '.' not ',')",
                            submitted_total
                        ));
                    } else if (sub - expected_face_value).abs() > tolerance {
                        if is_converted {
                            verification_errors.push(format!(
                                "Total mismatch (currency-converted): submitted {} {} but stored {} EUR \
                                 (face value {} {} via currencyChange={}; diff: {})",
                                submitted_total,
                                input.currency,
                                stored.total.as_deref().unwrap_or("null"),
                                expected_face_value,
                                input.currency,
                                stored.currency_change.as_deref().unwrap_or("?"),
                                (sub - expected_face_value).abs()
                            ));
                        } else {
                            verification_errors.push(format!(
                                "Total mismatch: submitted {} but stored {} (diff: {})",
                                submitted_total,
                                stored.total.as_deref().unwrap_or("null"),
                                (sub - sto).abs()
                            ));
                        }
                    }
                }
                (Some(sub), None) if sub != rust_decimal::Decimal::ZERO => {
                    verification_errors.push(format!(
                        "Total mismatch: submitted {} but stored total is null",
                        submitted_total
                    ));
                }
                _ => {}
            }
        }

        // Check expense account on stored items
        if let Some(ref expected_id) = resolved_exp_account_id {
            for (i, item) in stored.items.iter().enumerate() {
                if item.accounting_account_id.as_deref() != Some(expected_id) {
                    verification_errors.push(format!(
                        "Item {} expense account mismatch: expected '{}' but stored '{}'",
                        i + 1,
                        expected_id,
                        item.accounting_account_id.as_deref().unwrap_or("none")
                    ));
                    break;
                }
            }
        }

        if !verification_errors.is_empty() {
            return Err(format!(
                "VERIFICATION FAILED (doc_id={}): {}. Submitted {} item(s) with total={}, \
                 but stored {} item(s) with total={}. \
                 The document was created but contains incorrect data.",
                doc.id,
                verification_errors.join("; "),
                submitted_items_count,
                total.as_deref().unwrap_or("not provided"),
                stored.items.len(),
                stored.total.as_deref().unwrap_or("null"),
            ));
        }

        // Attach PDF (only after verification passes)
        let attach_result = self
            .client
            .attach_document(
                &input.doc_type,
                &doc.id,
                &input.pdf_bytes,
                &input.filename,
            )
            .await;

        if let Err(e) = attach_result {
            warnings.push(format!("PDF attachment failed: {}", e));
            return Err(format!(
                "Document created (id={}) but PDF attachment failed: {}. You can attach manually or retry.",
                doc.id, e
            ));
        }

        Ok(DocumentCreationResult {
            doc_id: doc.id,
            invoice_num: doc.invoice_num.unwrap_or_default(),
            contact_id,
            contact_created,
            total: stored.total.unwrap_or_else(|| "unknown".to_string()),
            warnings,
            currency_change,
        })
    }

    #[tool(name = "find_or_create_supplier", description = "Search for supplier by NIF or create new one. Note: text fields (especially country) are accent-sensitive upstream — use exact accented forms (e.g. 'España' not 'Espana').", vis = pub)]
    pub async fn find_or_create_supplier(
        &self,
        #[tool(param)] params: crate::tools::composite::FindOrCreateSupplierParams,
    ) -> String {
        match self.find_or_create_supplier_impl(&params).await {
            Ok(s) => s,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn find_or_create_supplier_impl(
        &self,
        params: &crate::tools::composite::FindOrCreateSupplierParams,
    ) -> Result<String, String> {
        let contact = self.client.search_contact_by_nif(&params.nif).await;
        let contact = match contact {
            Some(c) => Some(c),
            None => self.client.search_contact_by_name(&params.name).await,
        };

        match contact {
            Some(c) => Ok(serde_json::json!({
                "id": c.id,
                "name": c.name,
                "code": c.nif,
                "is_new": false,
            })
            .to_string()),
            None => {
                let new_contact = NewContact {
                    r#type: "supplier".to_string(),
                    code: params.nif.clone(),
                    name: params.name.clone(),
                    bill_address: params.address.as_ref().map(|address| Address {
                        address: Some(address.clone()),
                        city: params.city.clone(),
                        postal_code: params.postal_code.clone(),
                        province: params.province.clone(),
                        country: params.country.clone(),
                        country_code: None,
                    }),
                    tax_operation: params.tax_operation.clone(),
                    defaults: params.default_expenses_account.as_ref().map(|name| {
                        ContactDefaults {
                            expenses_account_name: Some(name.clone()),
                            ..Default::default()
                        }
                    }),
                };
                let created = self
                    .client
                    .create_contact(&new_contact)
                    .await
                    .map_err(|e| format!("Failed to create contact: {}", e))?;
                self.client
                    .invalidate_cache(crate::holded::client::CacheKind::Contacts)
                    .await;
                // Use input params for name/code since create response is minimal
                Ok(serde_json::json!({
                    "id": created.id,
                    "name": params.name,
                    "code": params.nif,
                    "is_new": true,
                })
                .to_string())
            }
        }
    }
}

// -- Escape Hatch: Contacts --

impl HoldedMcp {
    #[tool(name = "list_contacts", description = "List contacts from Holded. Supports limit/offset pagination.", vis = pub)]
    pub async fn list_contacts(&self, #[tool(param)] params: ListContactsParams) -> String {
        match self.client.all_contacts().await {
            Ok(all) => {
                let total = all.len();
                let offset = params.offset as usize;
                let limit = params.limit as usize;

                let page: Vec<_> = all.into_iter().skip(offset).take(limit).collect();
                let count = page.len();

                let mut result = serde_json::json!({ "contacts": page });
                result["resultCount"] = serde_json::json!(count);
                result["totalCount"] = serde_json::json!(total);
                if offset + count < total {
                    result["hasMore"] = serde_json::json!(true);
                    result["nextOffset"] = serde_json::json!(offset + count);
                }
                result.to_string()
            }
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "get_contact", description = "Get a contact by ID", vis = pub)]
    pub async fn get_contact(&self, #[tool(param)] params: GetContactParams) -> String {
        match self.client.get_contact(&params.contact_id).await {
            Ok(contact) => serde_json::json!({ "contact": contact }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "delete_contact", description = "Delete a contact by ID. The contact should have no documents associated with it — reassign or delete documents first. Holded may reject deletion if documents still reference this contact.", vis = pub)]
    pub async fn delete_contact(&self, #[tool(param)] params: DeleteContactParams) -> String {
        match self.client.delete_contact(&params.contact_id).await {
            Ok(resp) => serde_json::json!({ "status": resp.status, "info": resp.info }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "create_contact", description = "Create a new contact", vis = pub)]
    pub async fn create_contact(&self, #[tool(param)] params: CreateContactParams) -> String {
        let contact = NewContact {
            r#type: params.r#type.clone(),
            code: params.code.clone(),
            name: params.name.clone(),
            bill_address: params.address.as_ref().map(|address| Address {
                address: Some(address.clone()),
                city: params.city.clone(),
                postal_code: params.postal_code.clone(),
                province: params.province.clone(),
                country: params.country.clone(),
                country_code: None,
            }),
            tax_operation: params.tax_operation.clone(),
            defaults: params
                .expenses_account_name
                .as_ref()
                .map(|name| ContactDefaults {
                    expenses_account_name: Some(name.clone()),
                    ..Default::default()
                }),
        };
        match self.client.create_contact(&contact).await {
            Ok(c) => serde_json::json!({ "contact": c }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(
        name = "update_contact",
        description = "Update an existing contact's fields. Only top-level fields you provide will be updated (partial update). Nested objects (billAddress, defaults, socialNetworks, numberingSeries) replace the entire object — include all fields you want to keep. shippingAddresses replaces the entire array.",
        vis = pub
    )]
    pub async fn update_contact(
        &self,
        #[tool(param)] params: UpdateContactParams,
    ) -> String {
        match self.update_contact_impl(&params).await {
            Ok(json) => json,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn update_contact_impl(
        &self,
        params: &UpdateContactParams,
    ) -> Result<String, String> {
        if params.contact_id.trim().is_empty() {
            return Err("contact_id is required".to_string());
        }

        let has_any_field = params.name.is_some()
            || params.code.is_some()
            || params.trade_name.is_some()
            || params.email.is_some()
            || params.mobile.is_some()
            || params.phone.is_some()
            || params.contact_type.is_some()
            || params.isperson.is_some()
            || params.iban.is_some()
            || params.swift.is_some()
            || params.sepa_ref.is_some()
            || params.sepa_date.is_some()
            || params.client_record.is_some()
            || params.supplier_record.is_some()
            || params.group_id.is_some()
            || params.tax_operation.is_some()
            || params.bill_address.is_some()
            || params.shipping_addresses.is_some()
            || params.defaults.is_some()
            || params.social_networks.is_some()
            || params.numbering_series.is_some();

        if !has_any_field {
            return Err("At least one field to update must be provided".to_string());
        }

        let update = UpdateContact {
            name: params.name.clone(),
            code: params.code.clone(),
            trade_name: params.trade_name.clone(),
            email: params.email.clone(),
            mobile: params.mobile.clone(),
            phone: params.phone.clone(),
            contact_type: params.contact_type.clone(),
            isperson: params.isperson,
            iban: params.iban.clone(),
            swift: params.swift.clone(),
            sepa_ref: params.sepa_ref.clone(),
            sepa_date: params.sepa_date,
            client_record: params.client_record,
            supplier_record: params.supplier_record,
            group_id: params.group_id.clone(),
            tax_operation: params.tax_operation.clone(),
            bill_address: params.bill_address.clone(),
            shipping_addresses: params.shipping_addresses.clone(),
            defaults: params.defaults.clone(),
            social_networks: params.social_networks.clone(),
            numbering_series: params.numbering_series.clone(),
        };

        self.client
            .update_contact(&params.contact_id, &update)
            .await
            .map_err(|e| e.to_string())?;

        // Read back for verification
        let contact = self
            .client
            .get_contact(&params.contact_id)
            .await
            .map_err(|e| format!("Updated but failed to read back: {}", e))?;

        Ok(serde_json::json!({
            "updated": true,
            "contact": contact,
        })
        .to_string())
    }
}

// -- Escape Hatch: Reference Data --

impl HoldedMcp {
    #[tool(name = "list_taxes", description = "List tax keys from Holded", vis = pub)]
    pub async fn list_taxes(&self) -> String {
        match self.client.list_taxes().await {
            Ok(taxes) => serde_json::json!({ "taxes": taxes }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "list_expenses_accounts", description = "List expenses accounts", vis = pub)]
    pub async fn list_expenses_accounts(&self) -> String {
        match self.client.list_expenses_accounts().await {
            Ok(accounts) => serde_json::json!({ "accounts": accounts }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "create_expenses_account", description = "Create a new expenses account", vis = pub)]
    pub async fn create_expenses_account(
        &self,
        #[tool(param)] params: CreateExpensesAccountParams,
    ) -> String {
        let account = NewExpensesAccount {
            name: params.name.clone(),
            description: params.description.clone(),
            account_number: params.account_number,
        };
        match self.client.create_expenses_account(&account).await {
            Ok(a) => serde_json::json!({ "account": a }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }
}

// -- Escape Hatch: Documents --

impl HoldedMcp {
    #[tool(name = "list_documents", description = "List documents by type with optional filters. Supports limit/offset pagination. All amounts are in EUR; `currency` shows original currency and `currencyChange` the exchange rate.", vis = pub)]
    pub async fn list_documents(
        &self,
        #[tool(param)] params: crate::tools::escape_hatch::ListDocumentsParams,
    ) -> String {
        let paid = match params.paid.as_deref() {
            None => None,
            Some(s) => match s {
                "unpaid" => Some(0i64),
                "paid" => Some(1i64),
                "partial" => Some(2i64),
                _ => {
                    return serde_json::json!({ "error": format!("Invalid paid filter: '{}'", s) })
                        .to_string();
                }
            },
        };

        let billed = match params.billed.as_deref() {
            None => None,
            Some("billed") => Some(true),
            Some("not_billed") => Some(false),
            Some(s) => {
                return serde_json::json!({ "error": format!("Invalid billed filter: '{}'. Use 'billed' or 'not_billed'.", s) })
                    .to_string();
            }
        };

        let sort = match params.sort.as_deref() {
            None => None,
            Some("created-asc") => {
                Some(crate::holded::types::DocumentSort::CreatedAsc)
            }
            Some("created-desc") => {
                Some(crate::holded::types::DocumentSort::CreatedDesc)
            }
            Some(s) => {
                return serde_json::json!({ "error": format!("Invalid sort: '{}'. Use 'created-asc' or 'created-desc'.", s) })
                    .to_string();
            }
        };

        let date_from = params
            .date_from
            .as_ref()
            .and_then(|d| IsoDate::parse(d).ok())
            .map(|d| d.to_timestamp());
        let date_to = params
            .date_to
            .as_ref()
            .and_then(|d| IsoDate::parse(d).ok())
            .map(|d| d.to_end_of_day_timestamp());

        let client_params = crate::holded::types::ListDocumentsParams {
            date_from,
            date_to,
            paid,
            contact_id: params.contact_id.clone(),
            billed,
            sort,
            page: None, // all_documents handles paging internally
        };

        match self
            .client
            .all_documents(&params.doc_type, client_params)
            .await
        {
            Ok(all_docs) => {
                let total = all_docs.len();
                let offset = params.offset as usize;
                let limit = params.limit as usize;

                // Slice to requested window
                let page_docs: Vec<_> =
                    all_docs.into_iter().skip(offset).take(limit).collect();

                // Collect non-EUR currencies before docs are consumed by serialization
                let non_eur_currencies: std::collections::BTreeSet<String> = page_docs
                    .iter()
                    .filter(|d| currency_warning(d).is_some())
                    .filter_map(|d| d.currency.as_deref().map(|c| c.to_uppercase()))
                    .collect();

                let count = page_docs.len();
                let mut result = serde_json::json!({ "documents": page_docs });
                if let Some(arr) = result["documents"].as_array_mut() {
                    for doc in arr {
                        format_document_dates(doc);
                    }
                }

                // Accurate pagination
                result["resultCount"] = serde_json::json!(count);
                result["totalCount"] = serde_json::json!(total);
                if offset + count < total {
                    result["hasMore"] = serde_json::json!(true);
                    result["nextOffset"] = serde_json::json!(offset + count);
                }

                // Aggregate currency warning
                if !non_eur_currencies.is_empty() {
                    let currencies =
                        non_eur_currencies.into_iter().collect::<Vec<_>>().join(", ");
                    result["currencyWarning"] = serde_json::json!(format!(
                        "⚠ Some documents use non-EUR currencies ({currencies}). \
                         All amounts are stored in EUR. Check each document's \
                         currencyChange to convert back to original face values."
                    ));
                }

                result.to_string()
            }
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "get_document", description = "Get a document by ID. Returns warnings if the document appears to be an empty shell (items=[], total=0). All amounts are in EUR; `currency` shows original currency and `currencyChange` the exchange rate.\n\nSet `includePdf` to true to also render the attached PDF as page images for visual verification. When comparing a non-EUR PDF, multiply the EUR amounts by `currencyChange` to recover the original face values.\n\n⛔ NEVER call this on a document you are about to recreate or are currently recreating via begin_recreate/finish_recreate. The whole point of recreation is that the stored data is WRONG. Reading it will bias your extraction from the PDF with incorrect values.", vis = pub)]
    pub async fn get_document(
        &self,
        #[tool(param)] params: GetDocumentParams,
    ) -> Result<CallToolResult, rmcp::Error> {
        self.get_document_impl(&params).await
    }

    async fn get_document_impl(
        &self,
        params: &GetDocumentParams,
    ) -> Result<CallToolResult, rmcp::Error> {
        // Fetch document data and attachments in parallel; optionally fetch PDF too
        let doc_future = self
            .client
            .get_document(&params.doc_type, &params.document_id);
        let att_future = self
            .client
            .list_document_attachments(&params.doc_type, &params.document_id);

        let (doc_result, pdf_result) = if params.include_pdf {
            let pdf_future = self
                .client
                .get_document_pdf(&params.doc_type, &params.document_id);
            let (doc_r, att_r, pdf_r) =
                tokio::join!(doc_future, att_future, pdf_future);
            let doc = match doc_r {
                Ok(doc) => doc,
                Err(e) => {
                    return Ok(CallToolResult::success(vec![Content::text(
                        serde_json::json!({ "error": e.to_string() }).to_string(),
                    )]));
                }
            };
            let mut doc_json = Self::build_document_json(&doc, &att_r);
            let mut content = vec![Content::text(doc_json.to_string())];

            // Render PDF pages
            match pdf_r {
                Ok(pdf_bytes) => match crate::pdf::render_pdf_to_png(&pdf_bytes, 300) {
                    Ok(pages) => {
                        doc_json["pdfPages"] = serde_json::json!(pages.len());
                        content[0] = Content::text(doc_json.to_string());
                        for page_png in pages {
                            let base64_png =
                                base64::engine::general_purpose::STANDARD.encode(page_png);
                            content.push(Content::image(base64_png, "image/png"));
                        }
                    }
                    Err(e) => {
                        content.push(Content::text(format!(
                            "WARNING: PDF rendering failed: {}",
                            e
                        )));
                    }
                },
                Err(e) => {
                    content.push(Content::text(format!(
                        "WARNING: Could not retrieve document PDF: {}",
                        e
                    )));
                }
            }

            return Ok(CallToolResult::success(content));
        } else {
            let (doc_r, att_r) = tokio::join!(doc_future, att_future);
            (doc_r, att_r)
        };

        // include_pdf = false path: text-only response
        match doc_result {
            Ok(doc) => {
                let result = Self::build_document_json(&doc, &pdf_result);
                Ok(CallToolResult::success(vec![Content::text(
                    result.to_string(),
                )]))
            }
            Err(e) => Ok(CallToolResult::success(vec![Content::text(
                serde_json::json!({ "error": e.to_string() }).to_string(),
            )])),
        }
    }

    /// Build the JSON response for a document, including warnings and attachments.
    fn build_document_json(
        doc: &crate::holded::types::Document,
        att_result: &Result<Vec<String>, crate::holded::error::HoldedError>,
    ) -> serde_json::Value {
        let mut warnings = Vec::<String>::new();

        let total_is_zero_or_missing = match doc.total.as_deref() {
            None => true,
            Some("0") => true,
            Some(t) => t
                .parse::<rust_decimal::Decimal>()
                .ok()
                .is_some_and(|d| d.is_zero()),
        };

        if doc.items.is_empty() && total_is_zero_or_missing {
            warnings.push(
                "WARNING: Document appears to be an empty shell — items and total \
                 are missing. This usually means the document was created with \
                 invalid data (e.g., comma decimals like '30,57' instead of '30.57'). \
                 Use update_document to fix, or delete and re-create."
                    .to_string(),
            );
        }

        if let Some(cw) = currency_warning(doc) {
            warnings.push(cw);
        }

        let mut result = serde_json::json!({ "document": doc });
        format_document_dates(&mut result["document"]);
        if !warnings.is_empty() {
            result["warnings"] = serde_json::json!(warnings);
        }
        if let Ok(filenames) = att_result
            && !filenames.is_empty()
        {
            result["attachments"] = serde_json::json!(filenames);
        }
        result
    }

    #[tool(name = "send_document", description = "Send a document via email", vis = pub)]
    pub async fn send_document(&self, #[tool(param)] params: SendDocumentParams) -> String {
        if let Some(ref subject) = params.subject
            && subject.len() < 10
        {
            return serde_json::json!({ "error": "Subject must be at least 10 characters" })
                .to_string();
        }
        if let Some(ref message) = params.message
            && message.len() < 20
        {
            return serde_json::json!({ "error": "Message must be at least 20 characters" })
                .to_string();
        }

        let send = SendDocument {
            emails: params.emails.clone(),
            subject: params.subject.clone(),
            message: params.message.clone(),
        };

        match self
            .client
            .send_document(&params.doc_type, &params.document_id, &send)
            .await
        {
            Ok(()) => serde_json::json!({ "success": true }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "render_pdf", description = "Render a local PDF file as page images for visual inspection. Read-only — does not initiate any upload or import workflow. Use this to quickly inspect on-disk PDFs.", vis = pub)]
    pub async fn render_pdf(
        &self,
        #[tool(param)] pdf_path: String,
    ) -> Result<CallToolResult, rmcp::Error> {
        let pdf_bytes = std::fs::read(&pdf_path).map_err(|e| {
            rmcp::Error::invalid_params(
                format!("Failed to read file '{}': {}", pdf_path, e),
                None,
            )
        })?;

        if !pdf_bytes.starts_with(b"%PDF") {
            return Err(rmcp::Error::invalid_params("File is not a valid PDF", None));
        }

        let pages = crate::pdf::render_pdf_to_png(&pdf_bytes, 300).map_err(|e| {
            rmcp::Error::invalid_params(format!("Failed to render PDF: {}", e), None)
        })?;

        let page_count = pages.len();

        let metadata = serde_json::json!({
            "pages": page_count,
            "filename": pdf_path,
        })
        .to_string();

        let mut content = Vec::with_capacity(page_count + 1);
        content.push(Content::text(metadata));

        for page_png in pages {
            let base64_png = base64::engine::general_purpose::STANDARD.encode(page_png);
            content.push(Content::image(base64_png, "image/png"));
        }

        Ok(CallToolResult::success(content))
    }

    #[tool(
        name = "update_document",
        description = "Update an existing document's items, date, or notes. ONLY works on un-approved (draft) documents. Cannot change currency, exchange rate, or contact — use begin_recreate/finish_recreate to correct those fields on draft documents.",
        vis = pub
    )]
    pub async fn update_document(
        &self,
        #[tool(param)] params: crate::tools::composite::UpdateDocumentParams,
    ) -> String {
        match self.update_document_impl(&params).await {
            Ok(json) => json,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn update_document_impl(
        &self,
        params: &crate::tools::composite::UpdateDocumentParams,
    ) -> Result<String, String> {
        if !is_purchase_side(&params.doc_type) {
            return Err(format!(
                "Only purchase-side documents can be updated. Got: '{}'",
                params.doc_type
            ));
        }

        // Fetch current document to check approval status
        let current = self
            .client
            .get_document(&params.doc_type, &params.document_id)
            .await
            .map_err(|e| format!("Failed to get document: {}", e))?;

        if current.status.is_some_and(|s| s != 0) {
            return Err(format!(
                "Cannot modify approved document (status={}). Only draft documents can be updated.",
                current.status.unwrap_or(0)
            ));
        }

        let mut warnings = Vec::new();

        // Resolve items if provided
        let items = if let Some(ref line_items) = params.items {
            let (resolved, item_warnings, _) = resolve_line_items(
                &self.client,
                &params.doc_type,
                line_items,
                &params.expenses_account,
            )
            .await?;
            warnings.extend(item_warnings);
            Some(resolved)
        } else {
            None
        };

        let submitted_items_count = items.as_ref().map(|i| i.len());

        // Resolve document-level expense account
        let exp_account_id = if let Some(ref account) = params.expenses_account {
            resolve_expenses_account(&self.client, account).await?
        } else {
            None
        };

        // Build date
        let date = params
            .date
            .as_ref()
            .map(|d| IsoDate::parse(d).map(|d| d.to_timestamp()))
            .transpose()
            .map_err(|e| e.to_string())?;

        let update = crate::holded::types::UpdateDocument {
            items,
            notes: params.notes.clone(),
            date,
            description: None,
            exp_account_id,
        };

        // Perform the update
        self.client
            .update_document(&params.doc_type, &params.document_id, &update)
            .await
            .map_err(|e| format!("Failed to update document: {}", e))?;

        // Post-update verification
        let stored = self
            .client
            .get_document(&params.doc_type, &params.document_id)
            .await
            .map_err(|e| format!("Document updated but verification read-back failed: {}", e))?;

        // Verify items if we submitted them
        if let Some(count) = submitted_items_count
            && count > 0
            && stored.items.is_empty()
        {
            return Err(format!(
                "VERIFICATION FAILED: Submitted {} item(s) but stored 0 after update. \
                 The document may contain incorrect data.",
                count
            ));
        }

        Ok(serde_json::json!({
            "doc_id": params.document_id,
            "updated": true,
            "total": stored.total.unwrap_or_else(|| "unknown".to_string()),
            "items_count": stored.items.len(),
            "warnings": warnings,
        })
        .to_string())
    }

    // -- Exchange Rate --

    #[tool(
        name = "get_exchange_rate",
        description = "Get historical exchange rate for a specific date. Returns the rate to convert from the given currency to EUR, and the Holded currencyChange multiplier (EUR → original). Uses CurrencyLayer API with local file cache. Cached rates are returned instantly without an API call.",
        vis = pub
    )]
    pub async fn get_exchange_rate(
        &self,
        #[tool(param)] params: crate::tools::composite::GetExchangeRateParams,
    ) -> String {
        match self.get_exchange_rate_impl(&params).await {
            Ok(json) => json,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn get_exchange_rate_impl(
        &self,
        params: &crate::tools::composite::GetExchangeRateParams,
    ) -> Result<String, String> {
        let exchange = self.exchange_client.as_ref().ok_or_else(|| {
            "CURRENCYLAYER_API_KEY not set. Exchange rate lookups require API key configuration."
                .to_string()
        })?;

        let date = IsoDate::parse(&params.date).map_err(|e| e.to_string())?;
        let currency: crate::exchange::Currency = params
            .currency
            .to_uppercase()
            .parse()
            .map_err(|e: crate::exchange::ExchangeError| e.to_string())?;

        let rate_to_eur = exchange
            .get_rate(date, currency)
            .await
            .map_err(|e| format!("Failed to fetch exchange rate: {e}"))?;

        let currency_change = exchange
            .get_currency_change(date, currency)
            .await
            .map_err(|e| format!("Failed to compute currencyChange: {e}"))?;

        Ok(serde_json::json!({
            "date": params.date,
            "currency": currency.as_str(),
            "rate_to_eur": rate_to_eur.to_string(),
            "currency_change": currency_change.to_string(),
            "source": "currencylayer"
        })
        .to_string())
    }
}

// -- Escape Hatch: Numbering Series --

impl HoldedMcp {
    #[tool(name = "list_numbering_series", description = "List numbering series for a document type", vis = pub)]
    pub async fn list_numbering_series(
        &self,
        #[tool(param)] params: ListNumberingSeriesParams,
    ) -> String {
        match self.client.list_numbering_series(&params.doc_type).await {
            Ok(series) => serde_json::json!({ "series": series }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }
}

// -- Escape Hatch: Treasuries & Payments --

impl HoldedMcp {
    #[tool(name = "list_treasuries", description = "List treasuries", vis = pub)]
    pub async fn list_treasuries(&self) -> String {
        match self.client.list_treasuries().await {
            Ok(treasuries) => serde_json::json!({ "treasuries": treasuries }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "pay_document", description = "Register a payment for a document. Requires doc_type (e.g. 'purchase', 'invoice') and document_id. IMPORTANT: call list_treasuries first to get a valid treasury ID. WARNING: paying a draft document will auto-accept it — verify all data is correct before paying, because accepted documents cannot be modified.", vis = pub)]
    pub async fn pay_document(&self, #[tool(param)] params: PayDocumentParams) -> String {
        match self.pay_document_impl(&params).await {
            Ok(s) => s,
            Err(e) => serde_json::json!({ "error": e }).to_string(),
        }
    }

    async fn pay_document_impl(&self, params: &PayDocumentParams) -> Result<String, String> {
        let date_ts = IsoDate::parse(&params.date)
            .map_err(|e| e.to_string())?
            .to_timestamp();

        let payment = NewPayment {
            date: date_ts,
            amount: params.amount.clone(),
            treasury: params.treasury_id.clone(),
            description: params.description.clone(),
        };

        match self
            .client
            .pay_document(&params.doc_type, &params.document_id, &payment)
            .await
        {
            Ok(resp) => {
                if resp.status == Some(1) {
                    Ok(serde_json::json!({
                        "payment": {
                            "paymentId": resp.payment_id,
                            "invoiceId": resp.invoice_id,
                            "invoiceNum": resp.invoice_num,
                            "status": resp.status,
                        }
                    })
                    .to_string())
                } else {
                    Err(format!(
                        "Payment failed: API returned status {:?}. \
                         Check that the document is approved (not draft) \
                         and the treasury ID is valid.",
                        resp.status
                    ))
                }
            }
            Err(e) => Err(format!("Failed to pay document: {}", e)),
        }
    }
}

// -- Utility Tools --

impl HoldedMcp {
    #[tool(name = "calculate", description = "Evaluate arithmetic expression using exact decimal arithmetic", vis = pub)]
    pub async fn calculate(&self, #[tool(param)] params: CalculateParams) -> String {
        match calculate(&params.expression, params.round_to) {
            Ok(result) => serde_json::json!({ "result": result }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }
}

// -- Helper functions --

/// Convert epoch-second date fields to ISO 8601 strings in a document JSON object.
///
/// Mutates in place: `"date": 1717884000` → `"date": "2024-06-09"`,
/// and similarly for `"dueDate"`.
fn format_document_dates(doc: &mut serde_json::Value) {
    if let Some(obj) = doc.as_object_mut() {
        for key in &["date", "dueDate"] {
            if let Some(serde_json::Value::Number(n)) = obj.get(*key)
                && let Some(ts) = n.as_i64()
                && let Some(iso) = IsoDate::from_timestamp(ts)
            {
                obj.insert(
                    key.to_string(),
                    serde_json::Value::String(iso.0.to_string()),
                );
            }
        }
    }
}

fn is_purchase_side(doc_type: &str) -> bool {
    matches!(doc_type, "purchase" | "purchaserefund")
}

/// Returns a currency warning when the document uses a non-EUR currency.
///
/// Compares `currency_change` as a `Decimal` (not string equality) because the
/// `option_string_or_number` deserializer normalises f64→string (`1.0` → `"1"`)
/// but passes string inputs through as-is (`"1.00"` stays `"1.00"`).
fn currency_warning(doc: &crate::holded::types::Document) -> Option<String> {
    use rust_decimal::prelude::*;
    let rate_str = doc.currency_change.as_deref()?;
    let rate = Decimal::from_str(rate_str).ok()?;
    if rate == Decimal::ONE {
        return None;
    }
    let currency = doc
        .currency
        .as_deref()
        .unwrap_or("unknown")
        .to_uppercase();
    Some(format!(
        "⚠ This invoice is in {currency}. All amounts are stored in EUR. \
         Multiply by currencyChange ({rate_str}) to compare with original face values."
    ))
}

/// Normalizes decimal separator from comma to dot in numeric strings.
/// Returns (normalized_string, was_modified).
/// Only normalizes when there is exactly one comma and no dots,
/// to avoid ambiguity with thousands separators like "1.234,56".
fn normalize_decimal(s: &str) -> (String, bool) {
    if s.contains(',') && !s.contains('.') && s.matches(',').count() == 1 {
        (s.replace(',', "."), true)
    } else {
        (s.to_string(), false)
    }
}

fn contact_type_for_doc(doc_type: &str) -> &str {
    match doc_type {
        "purchase" | "purchaserefund" => "supplier",
        "invoice" | "creditnote" | "receiptnote" => "client",
        _ => "supplier",
    }
}

/// Returns `(contact_id, was_created)`.
///
/// Searches by NIF then name; creates a new contact if neither matches.
async fn resolve_or_create_contact_from_input(
    client: &HoldedClient,
    input: &DocumentCreationInput,
) -> Result<(String, bool), String> {
    let existing = if let Some(ref nif) = input.contact_nif {
        client.search_contact_by_nif(nif).await
    } else {
        None
    };
    let existing = match existing {
        Some(c) => Some(c),
        None => client.search_contact_by_name(&input.contact_name).await,
    };

    if let Some(c) = existing {
        return Ok((c.id.unwrap_or_default(), false));
    }

    let ct = contact_type_for_doc(&input.doc_type);
    let new_contact = NewContact {
        r#type: ct.to_string(),
        code: input.contact_nif.clone().unwrap_or_default(),
        name: input.contact_name.clone(),
        bill_address: input.contact_address.as_ref().map(|address| Address {
            address: Some(address.clone()),
            city: input.contact_city.clone(),
            postal_code: input.contact_postal_code.clone(),
            province: input.contact_province.clone(),
            country: input.contact_country.clone(),
            country_code: None,
        }),
        tax_operation: None,
        defaults: None,
    };

    let created = client
        .create_contact(&new_contact)
        .await
        .map_err(|e| format!("Failed to create contact: {}", e))?;
    client
        .invalidate_cache(crate::holded::client::CacheKind::Contacts)
        .await;
    Ok((created.id, true))
}

/// Resolves line items: normalizes decimals, resolves tax keys and expenses accounts.
/// Returns `(items, warnings, resolved_expense_account_id)`.
async fn resolve_line_items(
    client: &HoldedClient,
    doc_type: &str,
    items: &[crate::tools::composite::LineItem],
    expenses_account: &Option<String>,
) -> Result<(Vec<NewDocumentItem>, Vec<String>, Option<String>), String> {
    let taxes = client
        .list_taxes()
        .await
        .map_err(|e| format!("Failed to list taxes: {}", e))?;

    let scope = if is_purchase_side(doc_type) {
        "purchases"
    } else {
        "sales"
    };

    let accounting_account_id = if let Some(account) = expenses_account {
        resolve_expenses_account(client, account).await?
    } else {
        None
    };

    let mut result = Vec::with_capacity(items.len());
    let mut warnings = Vec::new();

    for (i, item) in items.iter().enumerate() {
        // Normalize decimal separators in numeric fields
        let (unit_price, up_mod) = normalize_decimal(&item.unit_price);
        if up_mod {
            warnings.push(format!(
                "Item {}: normalized unitPrice decimal separator: '{}' → '{}'",
                i + 1,
                item.unit_price,
                unit_price
            ));
        }

        let (units, u_mod) = normalize_decimal(&item.units);
        if u_mod {
            warnings.push(format!(
                "Item {}: normalized units decimal separator: '{}' → '{}'",
                i + 1,
                item.units,
                units
            ));
        }

        let discount = item.discount.as_ref().map(|d| {
            let (norm, modified) = normalize_decimal(d);
            if modified {
                warnings.push(format!(
                    "Item {}: normalized discount decimal separator: '{}' → '{}'",
                    i + 1,
                    d,
                    norm
                ));
            }
            norm
        });

        // Normalize vat_percent before tax key resolution
        let vat_percent = item.vat_percent.as_ref().map(|v| {
            let (norm, modified) = normalize_decimal(v);
            if modified {
                warnings.push(format!(
                    "Item {}: normalized vatPercent decimal separator: '{}' → '{}'",
                    i + 1,
                    v,
                    norm
                ));
            }
            norm
        });

        let retention_percent = item.retention_percent.as_ref().map(|r| {
            let (norm, modified) = normalize_decimal(r);
            if modified {
                warnings.push(format!(
                    "Item {}: normalized retentionPercent decimal separator: '{}' → '{}'",
                    i + 1,
                    r,
                    norm
                ));
            }
            norm
        });

        let mut tax_keys = Vec::new();

        if let Some(ref vat) = vat_percent {
            let key = resolve_tax_key(&taxes, scope, "iva", vat).ok_or_else(|| {
                format!("No matching VAT tax key for {}% in scope '{}'", vat, scope)
            })?;
            tax_keys.push(key);
        }

        if let Some(ref ret) = retention_percent {
            let key = resolve_tax_key(&taxes, scope, "retention", ret).ok_or_else(|| {
                format!(
                    "No matching retention tax key for {}% in scope '{}'",
                    ret, scope
                )
            })?;
            tax_keys.push(key);
        }

        result.push(NewDocumentItem {
            name: item.description.clone(),
            qty: units,
            unit_price,
            taxes: if tax_keys.is_empty() {
                None
            } else {
                Some(tax_keys)
            },
            accounting_account_id: accounting_account_id.clone(),
            discount_percent: discount,
        });
    }

    Ok((result, warnings, accounting_account_id))
}

fn resolve_tax_key(taxes: &[Tax], scope: &str, group: &str, percent: &str) -> Option<String> {
    // Direct tax key passthrough: if the value matches an existing key, use it as-is.
    // This handles composite keys like "p_iva_invsuj" (reverse charge) that have no
    // numeric amount and can't be resolved by percentage.
    if let Some(t) = taxes.iter().find(|t| t.key.as_deref() == Some(percent)) {
        return t.key.clone();
    }

    // Otherwise, resolve by percentage within the given scope and group.
    let target: rust_decimal::Decimal = percent.parse().ok()?;
    taxes
        .iter()
        .find(|t| {
            if t.scope.as_deref() != Some(scope) || t.group.as_deref() != Some(group) {
                return false;
            }
            t.amount
                .as_deref()
                .and_then(|a| a.parse::<rust_decimal::Decimal>().ok())
                .is_some_and(|amount| amount == target)
        })
        .and_then(|t| t.key.clone())
}

async fn resolve_expenses_account(
    client: &HoldedClient,
    account: &str,
) -> Result<Option<String>, String> {
    let accounts = client
        .list_expenses_accounts()
        .await
        .map_err(|e| format!("Failed to list expenses accounts: {}", e))?;

    // Try case-insensitive name match first
    if let Some(acc) = accounts
        .iter()
        .find(|a| a.name.eq_ignore_ascii_case(account))
    {
        return Ok(Some(acc.id.clone()));
    }

    // Try parse as integer and match accNum
    if let Ok(num) = account.parse::<i64>()
        && let Some(acc) = accounts.iter().find(|a| a.account_number == num)
    {
        return Ok(Some(acc.id.clone()));
    }

    Err(format!(
        "No expenses account found matching '{}'. Available: {}",
        account,
        accounts
            .iter()
            .map(|a| a.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

async fn resolve_numbering_series(
    client: &HoldedClient,
    doc_type: &str,
    series: &str,
) -> Result<Option<String>, String> {
    let series_list = client
        .list_numbering_series(doc_type)
        .await
        .map_err(|e| format!("Failed to list numbering series: {}", e))?;

    // Try exact ID match
    if let Some(s) = series_list.iter().find(|s| s.id == series) {
        return Ok(Some(s.id.clone()));
    }

    // Try case-insensitive name match
    if let Some(s) = series_list
        .iter()
        .find(|s| s.name.as_deref().is_some_and(|n| n.eq_ignore_ascii_case(series)))
    {
        return Ok(Some(s.id.clone()));
    }

    Err(format!(
        "No numbering series found matching '{}'. Available: {}",
        series,
        series_list
            .iter()
            .filter_map(|s| s.name.as_deref())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    // 14.6: Tax key resolution tests
    #[test]
    fn test_tax_key_resolution_iva() {
        let taxes = vec![
            Tax {
                key: Some("p_iva_21".to_string()),
                name: Some("IVA 21%".to_string()),
                amount: Some("21".to_string()),
                scope: Some("purchases".to_string()),
                group: Some("iva".to_string()),
                tax_type: Some("percent".to_string()),
            },
            Tax {
                key: Some("s_iva_21".to_string()),
                name: Some("IVA 21%".to_string()),
                amount: Some("21".to_string()),
                scope: Some("sales".to_string()),
                group: Some("iva".to_string()),
                tax_type: Some("percent".to_string()),
            },
        ];
        assert_eq!(
            resolve_tax_key(&taxes, "purchases", "iva", "21"),
            Some("p_iva_21".to_string())
        );
        assert_eq!(
            resolve_tax_key(&taxes, "sales", "iva", "21"),
            Some("s_iva_21".to_string())
        );
    }

    #[test]
    fn test_tax_key_resolution_retention() {
        let taxes = vec![Tax {
            key: Some("p_ret_15".to_string()),
            name: Some("Ret 15%".to_string()),
            amount: Some("15".to_string()),
            scope: Some("purchases".to_string()),
            group: Some("retention".to_string()),
            tax_type: Some("percent".to_string()),
        }];
        assert_eq!(
            resolve_tax_key(&taxes, "purchases", "retention", "15"),
            Some("p_ret_15".to_string())
        );
    }

    #[test]
    fn test_tax_key_resolution_decimal_match() {
        let taxes = vec![Tax {
            key: Some("p_iva_21".to_string()),
            name: Some("IVA 21%".to_string()),
            amount: Some("21".to_string()),
            scope: Some("purchases".to_string()),
            group: Some("iva".to_string()),
            tax_type: Some("percent".to_string()),
        }];
        assert_eq!(
            resolve_tax_key(&taxes, "purchases", "iva", "21.0"),
            Some("p_iva_21".to_string())
        );
    }

    #[test]
    fn test_tax_key_resolution_no_match() {
        let taxes = vec![Tax {
            key: Some("p_iva_21".to_string()),
            name: Some("IVA 21%".to_string()),
            amount: Some("21".to_string()),
            scope: Some("purchases".to_string()),
            group: Some("iva".to_string()),
            tax_type: Some("percent".to_string()),
        }];
        assert_eq!(resolve_tax_key(&taxes, "purchases", "iva", "10"), None);
    }

    #[test]
    fn test_tax_key_resolution_skips_null_key() {
        let taxes = vec![Tax {
            key: None, // null key → unusable
            name: Some("IVA 21%".to_string()),
            amount: Some("21".to_string()),
            scope: Some("purchases".to_string()),
            group: Some("iva".to_string()),
            tax_type: Some("percent".to_string()),
        }];
        assert_eq!(resolve_tax_key(&taxes, "purchases", "iva", "21"), None);
    }

    #[test]
    fn test_tax_key_resolution_skips_null_scope() {
        let taxes = vec![Tax {
            key: Some("p_iva_21".to_string()),
            name: Some("IVA 21%".to_string()),
            amount: Some("21".to_string()),
            scope: None, // null scope → no match
            group: Some("iva".to_string()),
            tax_type: Some("percent".to_string()),
        }];
        assert_eq!(resolve_tax_key(&taxes, "purchases", "iva", "21"), None);
    }

    // Direct tax key passthrough (for composite keys like ISP reverse charge)
    #[test]
    fn test_tax_key_direct_passthrough() {
        let taxes = vec![
            Tax {
                key: Some("p_iva_invsuj".to_string()),
                name: Some("Inv. Suj. Pasivo".to_string()),
                amount: None,
                scope: Some("purchases".to_string()),
                group: Some("iva".to_string()),
                tax_type: Some("group".to_string()),
            },
            Tax {
                key: Some("p_iva_21".to_string()),
                name: Some("IVA 21%".to_string()),
                amount: Some("21".to_string()),
                scope: Some("purchases".to_string()),
                group: Some("iva".to_string()),
                tax_type: Some("percent".to_string()),
            },
        ];
        // Direct key should resolve even though it has no amount
        assert_eq!(
            resolve_tax_key(&taxes, "purchases", "iva", "p_iva_invsuj"),
            Some("p_iva_invsuj".to_string())
        );
        // Percentage resolution still works
        assert_eq!(
            resolve_tax_key(&taxes, "purchases", "iva", "21"),
            Some("p_iva_21".to_string())
        );
    }

    #[test]
    fn test_tax_key_direct_passthrough_wrong_scope_still_works() {
        // Direct key passthrough doesn't filter by scope — the agent is explicit
        let taxes = vec![Tax {
            key: Some("p_iva_invsuj".to_string()),
            name: Some("Inv. Suj. Pasivo".to_string()),
            amount: None,
            scope: Some("purchases".to_string()),
            group: Some("iva".to_string()),
            tax_type: Some("group".to_string()),
        }];
        assert_eq!(
            resolve_tax_key(&taxes, "sales", "iva", "p_iva_invsuj"),
            Some("p_iva_invsuj".to_string())
        );
    }

    #[test]
    fn test_tax_key_direct_passthrough_unknown_key() {
        let taxes = vec![Tax {
            key: Some("p_iva_21".to_string()),
            name: Some("IVA 21%".to_string()),
            amount: Some("21".to_string()),
            scope: Some("purchases".to_string()),
            group: Some("iva".to_string()),
            tax_type: Some("percent".to_string()),
        }];
        // Unknown key that doesn't parse as decimal → None
        assert_eq!(
            resolve_tax_key(&taxes, "purchases", "iva", "p_iva_nonexistent"),
            None
        );
    }

    // 14.7: Expense account matching tests
    #[test]
    fn test_expenses_account_name_match() {
        let accounts = [crate::holded::types::ExpensesAccount {
            id: "id1".to_string(),
            name: "Services".to_string(),
            account_number: 600,
        }];
        // Note: resolve_expenses_account is async, so we test the logic inline
        let found = accounts
            .iter()
            .find(|a| a.name.eq_ignore_ascii_case("services"));
        assert_eq!(found.unwrap().id, "id1");
    }

    #[test]
    fn test_expenses_account_number_match() {
        let accounts = [crate::holded::types::ExpensesAccount {
            id: "id1".to_string(),
            name: "Services".to_string(),
            account_number: 600,
        }];
        let found = accounts.iter().find(|a| a.account_number == 600);
        assert_eq!(found.unwrap().id, "id1");
    }

    // 14.8: DocType → ContactType mapping tests
    #[test]
    fn test_contact_type_mapping() {
        assert_eq!(contact_type_for_doc("purchase"), "supplier");
        assert_eq!(contact_type_for_doc("purchaserefund"), "supplier");
        assert_eq!(contact_type_for_doc("invoice"), "client");
        assert_eq!(contact_type_for_doc("creditnote"), "client");
        assert_eq!(contact_type_for_doc("receiptnote"), "client");
    }

    // 14.9: PaidFilter mapping tests
    #[test]
    fn test_paid_filter_mapping() {
        assert_eq!(PaidFilter::try_from("unpaid").unwrap().to_i64(), 0);
        assert_eq!(PaidFilter::try_from("paid").unwrap().to_i64(), 1);
        assert_eq!(PaidFilter::try_from("partial").unwrap().to_i64(), 2);
        assert!(PaidFilter::try_from("invalid").is_err());
    }

    // 14.10: Money parsing tests (decimal validation)
    #[test]
    fn test_money_parse_valid() {
        assert!("123.45".parse::<Decimal>().is_ok());
        assert!("0".parse::<Decimal>().is_ok());
        assert!("-10.5".parse::<Decimal>().is_ok());
    }

    #[test]
    fn test_money_parse_rejects_commas() {
        assert!("1,234.56".parse::<Decimal>().is_err());
    }

    #[test]
    fn test_money_parse_rejects_spaces() {
        assert!("123 45".parse::<Decimal>().is_err());
    }

    // Purchase side tests
    #[test]
    fn test_is_purchase_side() {
        assert!(is_purchase_side("purchase"));
        assert!(is_purchase_side("purchaserefund"));
        assert!(!is_purchase_side("invoice"));
        assert!(!is_purchase_side("creditnote"));
        assert!(!is_purchase_side("receiptnote"));
    }

    // normalize_decimal tests
    #[test]
    fn test_normalize_decimal_comma_to_dot() {
        let (result, modified) = normalize_decimal("30,57");
        assert_eq!(result, "30.57");
        assert!(modified);
    }

    #[test]
    fn test_normalize_decimal_already_dot() {
        let (result, modified) = normalize_decimal("30.57");
        assert_eq!(result, "30.57");
        assert!(!modified);
    }

    #[test]
    fn test_normalize_decimal_integer() {
        let (result, modified) = normalize_decimal("100");
        assert_eq!(result, "100");
        assert!(!modified);
    }

    #[test]
    fn test_normalize_decimal_empty() {
        let (result, modified) = normalize_decimal("");
        assert_eq!(result, "");
        assert!(!modified);
    }

    #[test]
    fn test_normalize_decimal_ambiguous_thousands() {
        // "1.234,56" has both dot and comma — don't touch
        let (result, modified) = normalize_decimal("1.234,56");
        assert_eq!(result, "1.234,56");
        assert!(!modified);
    }

    #[test]
    fn test_normalize_decimal_multiple_commas() {
        // "1,234,567" has multiple commas — don't touch (ambiguous)
        let (result, modified) = normalize_decimal("1,234,567");
        assert_eq!(result, "1,234,567");
        assert!(!modified);
    }

    #[test]
    fn test_tool_attr_methods_do_not_panic() {
        let _ = HoldedMcp::begin_invoice_upload_tool_attr();
        let _ = HoldedMcp::finish_invoice_upload_tool_attr();
        let _ = HoldedMcp::find_or_create_supplier_tool_attr();
        let _ = HoldedMcp::calculate_tool_attr();
        let _ = HoldedMcp::list_contacts_tool_attr();
        let _ = HoldedMcp::get_contact_tool_attr();
        let _ = HoldedMcp::create_contact_tool_attr();
        let _ = HoldedMcp::update_contact_tool_attr();
        let _ = HoldedMcp::delete_contact_tool_attr();
        let _ = HoldedMcp::list_taxes_tool_attr();
        let _ = HoldedMcp::list_expenses_accounts_tool_attr();
        let _ = HoldedMcp::create_expenses_account_tool_attr();
        let _ = HoldedMcp::list_documents_tool_attr();
        let _ = HoldedMcp::get_document_tool_attr();
        let _ = HoldedMcp::send_document_tool_attr();
        let _ = HoldedMcp::list_numbering_series_tool_attr();
        let _ = HoldedMcp::list_treasuries_tool_attr();
        let _ = HoldedMcp::pay_document_tool_attr();
        let _ = HoldedMcp::render_pdf_tool_attr();
        let _ = HoldedMcp::update_document_tool_attr();
        let _ = HoldedMcp::begin_recreate_tool_attr();
        let _ = HoldedMcp::finish_recreate_tool_attr();
    }

    #[test]
    fn format_document_dates_converts_epoch_to_iso() {
        // 1717891200 = 2024-06-09 00:00:00 UTC
        let mut doc = serde_json::json!({
            "id": "d1",
            "date": 1717891200,
            "dueDate": 1718496000
        });
        super::format_document_dates(&mut doc);
        assert_eq!(doc["date"], "2024-06-09");
        assert_eq!(doc["dueDate"], "2024-06-16");
    }

    #[test]
    fn format_document_dates_leaves_missing_fields() {
        let mut doc = serde_json::json!({
            "id": "d2",
            "date": 1717891200
        });
        super::format_document_dates(&mut doc);
        assert_eq!(doc["date"], "2024-06-09");
        assert!(doc.get("dueDate").is_none());
    }

    #[test]
    fn format_document_dates_leaves_null_due_date() {
        let mut doc = serde_json::json!({
            "id": "d3",
            "date": 1717891200,
            "dueDate": null
        });
        super::format_document_dates(&mut doc);
        assert_eq!(doc["date"], "2024-06-09");
        // null is not a Number, so it's left untouched
        assert!(doc["dueDate"].is_null());
    }
}
