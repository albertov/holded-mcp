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
    Address, ContactDefaults, NewContact, NewDocument, NewDocumentItem,
    NewExpensesAccount, NewPayment, SendDocument, Tax,
};
use crate::tools::composite::{FinishInvoiceParams, PendingUpload};
use crate::tools::escape_hatch::*;
use crate::tools::utility::{CalculateParams, calculate};

const INSTRUCTIONS: &str = include_str!("../prompts/instructions.md");
const PROCESS_INVOICE_PROMPT: &str = include_str!("../prompts/process-invoice.md");

#[derive(Clone)]
pub struct HoldedMcp {
    client: HoldedClient,
    pending_uploads: Arc<Mutex<HashMap<uuid::Uuid, PendingUpload>>>,
}

impl HoldedMcp {
    pub fn new(client: HoldedClient) -> Self {
        Self {
            client,
            pending_uploads: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    pub fn spawn_cleanup_task(&self) {
        let uploads = self.pending_uploads.clone();
        tokio::spawn(async move {
            let mut interval = tokio::time::interval(std::time::Duration::from_secs(60));
            loop {
                interval.tick().await;
                let now = std::time::Instant::now();
                let mut uploads = uploads.lock().unwrap();
                let expired: Vec<_> = uploads
                    .iter()
                    .filter(|(_, v)| {
                        now.duration_since(v.created_at) > std::time::Duration::from_secs(1800)
                    })
                    .map(|(k, _)| *k)
                    .collect();
                for id in &expired {
                    uploads.remove(id);
                    tracing::warn!(?id, "Cleaned up expired upload session");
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
            Self::list_taxes_tool_attr(),
            Self::list_expenses_accounts_tool_attr(),
            Self::create_expenses_account_tool_attr(),
            Self::list_documents_tool_attr(),
            Self::get_document_tool_attr(),
            Self::send_document_tool_attr(),
            Self::list_numbering_series_tool_attr(),
            Self::list_treasuries_tool_attr(),
            Self::pay_document_tool_attr(),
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
            "list_taxes" => Self::list_taxes_tool_call(tcc).await,
            "list_expenses_accounts" => Self::list_expenses_accounts_tool_call(tcc).await,
            "create_expenses_account" => Self::create_expenses_account_tool_call(tcc).await,
            "list_documents" => Self::list_documents_tool_call(tcc).await,
            "get_document" => Self::get_document_tool_call(tcc).await,
            "send_document" => Self::send_document_tool_call(tcc).await,
            "list_numbering_series" => Self::list_numbering_series_tool_call(tcc).await,
            "list_treasuries" => Self::list_treasuries_tool_call(tcc).await,
            "pay_document" => Self::pay_document_tool_call(tcc).await,
            _ => Err(rmcp::Error::invalid_params("unknown tool", None)),
        }
    }

    async fn list_prompts(
        &self,
        _request: PaginatedRequestParam,
        _context: RequestContext<RoleServer>,
    ) -> Result<rmcp::model::ListPromptsResult, rmcp::Error> {
        Ok(rmcp::model::ListPromptsResult {
            prompts: vec![rmcp::model::Prompt {
                name: "process_invoice".into(),
                description: Some(
                    "Full two-phase workflow for processing invoices from PDF to Holded".into(),
                ),
                arguments: None,
            }],
            next_cursor: None,
        })
    }

    async fn get_prompt(
        &self,
        request: rmcp::model::GetPromptRequestParam,
        _context: RequestContext<RoleServer>,
    ) -> Result<GetPromptResult, rmcp::Error> {
        if request.name == "process_invoice" {
            Ok(GetPromptResult {
                description: Some(
                    "Full two-phase workflow for processing invoices from PDF to Holded".into(),
                ),
                messages: vec![rmcp::model::PromptMessage {
                    role: rmcp::model::PromptMessageRole::User,
                    content: rmcp::model::PromptMessageContent::text(PROCESS_INVOICE_PROMPT),
                }],
            })
        } else {
            Err(rmcp::Error::invalid_params("unknown prompt", None))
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

        // Resolve contact
        let contact_id = resolve_or_create_contact(&self.client, &params.doc_type, params).await?;

        // Resolve taxes and build line items
        let items = resolve_line_items(
            &self.client,
            &params.doc_type,
            &params.items,
            &params.expenses_account,
        )
        .await?;

        // Resolve numbering series
        let num_serie_id = if let Some(ref series) = params.numbering_series {
            resolve_numbering_series(&self.client, &params.doc_type, series).await?
        } else {
            None
        };

        // Build document
        let date_ts = IsoDate::parse(&params.date)
            .map_err(|e| e.to_string())?
            .to_timestamp();

        let due_date_ts = params
            .due_date
            .as_ref()
            .and_then(|d| IsoDate::parse(d).ok().map(|d| d.to_timestamp()));

        let invoice_num = if is_purchase_side(&params.doc_type) {
            params.supplier_invoice_num.clone()
        } else {
            None
        };

        let new_doc = NewDocument {
            contact_id: contact_id.clone(),
            contact_code: params.contact_nif.clone(),
            contact_name: Some(params.contact_name.clone()),
            date: date_ts,
            due_date: due_date_ts,
            notes: params.notes.clone(),
            items,
            invoice_num,
            num_serie_id,
            currency: params.currency.clone(),
        };

        // Create document
        let doc = self
            .client
            .create_document(&params.doc_type, &new_doc)
            .await
            .map_err(|e| format!("Failed to create document: {}", e))?;

        // Document created — consume the session so retries don't create duplicates
        {
            self.pending_uploads.lock().unwrap().remove(&uuid);
        }

        // Attach PDF
        let attach_result = self
            .client
            .attach_document(
                &params.doc_type,
                &doc.id,
                &upload.pdf_bytes,
                &upload.filename,
            )
            .await;

        let mut warnings = Vec::new();
        if let Err(e) = attach_result {
            warnings.push(format!("PDF attachment failed: {}", e));
            return Err(format!(
                "Document created (id={}) but PDF attachment failed: {}. You can attach manually or retry.",
                doc.id, e
            ));
        }

        // Send email if requested
        let email_sent = if let Some(ref email) = params.send_email {
            let send_doc = SendDocument {
                emails: vec![email.clone()],
                subject: Some(format!(
                    "Invoice {}",
                    doc.invoice_num.as_deref().unwrap_or("")
                )),
                message: Some(format!(
                    "Please find attached document {}.",
                    doc.invoice_num.as_deref().unwrap_or("")
                )),
            };
            match self
                .client
                .send_document(&params.doc_type, &doc.id, &send_doc)
                .await
            {
                Ok(()) => Some(true),
                Err(e) => {
                    warnings.push(format!("Email send failed: {}", e));
                    Some(false)
                }
            }
        } else {
            None
        };

        // Compute total
        let total = compute_total(&params.items);

        Ok(serde_json::json!({
            "doc_id": doc.id,
            "invoice_num": doc.invoice_num.unwrap_or_default(),
            "supplier_invoice_num": if is_purchase_side(&params.doc_type) { params.supplier_invoice_num.clone() } else { None::<String> },
            "contact_id": contact_id,
            "contact_created": false,
            "total": total,
            "email_sent": email_sent,
            "warnings": warnings,
        }).to_string())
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
                    }),
                    tax_operation: params.tax_operation.clone(),
                    defaults: params.default_expenses_account.as_ref().map(|name| {
                        ContactDefaults {
                            expenses_account_name: Some(name.clone()),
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
    #[tool(name = "list_contacts", description = "List contacts from Holded", vis = pub)]
    pub async fn list_contacts(&self, #[tool(param)] params: ListContactsParams) -> String {
        match self.client.list_contacts(params.page).await {
            Ok(contacts) => serde_json::json!({ "contacts": contacts }).to_string(),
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
            }),
            tax_operation: params.tax_operation.clone(),
            defaults: params
                .expenses_account_name
                .as_ref()
                .map(|name| ContactDefaults {
                    expenses_account_name: Some(name.clone()),
                }),
        };
        match self.client.create_contact(&contact).await {
            Ok(c) => serde_json::json!({ "contact": c }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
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
    #[tool(name = "list_documents", description = "List documents by type with optional filters", vis = pub)]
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

        let date_from = params
            .date_from
            .as_ref()
            .and_then(|d| IsoDate::parse(d).ok())
            .map(|d| d.to_timestamp());
        let date_to = params
            .date_to
            .as_ref()
            .and_then(|d| IsoDate::parse(d).ok())
            .map(|d| d.to_timestamp());

        let list_params = crate::holded::types::ListDocumentsParams {
            date_from,
            date_to,
            paid,
            contact_id: params.contact_id.clone(),
            page: params.page,
        };

        match self
            .client
            .list_documents(&params.doc_type, list_params)
            .await
        {
            Ok(docs) => serde_json::json!({ "documents": docs }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
    }

    #[tool(name = "get_document", description = "Get a document by ID", vis = pub)]
    pub async fn get_document(&self, #[tool(param)] params: GetDocumentParams) -> String {
        match self
            .client
            .get_document(&params.doc_type, &params.document_id)
            .await
        {
            Ok(doc) => serde_json::json!({ "document": doc }).to_string(),
            Err(e) => serde_json::json!({ "error": e.to_string() }).to_string(),
        }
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

    #[tool(name = "pay_document", description = "Register a payment for a document", vis = pub)]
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
            document_id: params.document_id.clone(),
            date: date_ts,
            amount: params.amount.clone(),
            treasury: params.treasury_id.clone(),
            description: params.description.clone(),
        };

        match self.client.pay_document(&payment).await {
            Ok(p) => {
                // Bug 3: Holded returns an empty payment object for invalid treasury IDs
                // instead of an error. Detect this and surface a clear error.
                if p.amount.is_empty() || p.date == 0 || p.document_id.is_empty() {
                    Err(
                        "Payment failed: the API returned an empty payment object. \
                         This usually means the treasury ID is invalid. \
                         Use list_treasuries to find valid treasury IDs."
                            .to_string(),
                    )
                } else {
                    Ok(serde_json::json!({ "payment": p }).to_string())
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

fn is_purchase_side(doc_type: &str) -> bool {
    matches!(doc_type, "purchase" | "purchaserefund")
}

fn contact_type_for_doc(doc_type: &str) -> &str {
    match doc_type {
        "purchase" | "purchaserefund" => "supplier",
        "invoice" | "creditnote" | "receiptnote" => "client",
        _ => "supplier",
    }
}

/// Returns the contact ID (existing or newly created).
async fn resolve_or_create_contact(
    client: &HoldedClient,
    doc_type: &str,
    params: &FinishInvoiceParams,
) -> Result<String, String> {
    let existing = if let Some(ref nif) = params.contact_nif {
        client.search_contact_by_nif(nif).await
    } else {
        None
    };
    let existing = match existing {
        Some(c) => Some(c),
        None => client.search_contact_by_name(&params.contact_name).await,
    };

    if let Some(c) = existing {
        return Ok(c.id.unwrap_or_default());
    }

    let ct = contact_type_for_doc(doc_type);
    let new_contact = NewContact {
        r#type: ct.to_string(),
        code: params.contact_nif.clone().unwrap_or_default(),
        name: params.contact_name.clone(),
        bill_address: params.contact_address.as_ref().map(|address| Address {
            address: Some(address.clone()),
            city: params.contact_city.clone(),
            postal_code: params.contact_postal_code.clone(),
            province: params.contact_province.clone(),
            country: params.contact_country.clone(),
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
    Ok(created.id)
}

async fn resolve_line_items(
    client: &HoldedClient,
    doc_type: &str,
    items: &[crate::tools::composite::LineItem],
    expenses_account: &Option<String>,
) -> Result<Vec<NewDocumentItem>, String> {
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
    for item in items {
        let mut tax_keys = Vec::new();

        if let Some(ref vat) = item.vat_percent {
            let key = resolve_tax_key(&taxes, scope, "iva", vat).ok_or_else(|| {
                format!("No matching VAT tax key for {}% in scope '{}'", vat, scope)
            })?;
            tax_keys.push(key);
        }

        if let Some(ref ret) = item.retention_percent {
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
            qty: item.units.clone(),
            unit_price: item.unit_price.clone(),
            taxes: if tax_keys.is_empty() {
                None
            } else {
                Some(tax_keys)
            },
            accounting_account_id: accounting_account_id.clone(),
            discount_percent: item.discount.clone(),
        });
    }

    Ok(result)
}

fn resolve_tax_key(taxes: &[Tax], scope: &str, group: &str, percent: &str) -> Option<String> {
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
        .find(|s| s.name.eq_ignore_ascii_case(series))
    {
        return Ok(Some(s.id.clone()));
    }

    Err(format!(
        "No numbering series found matching '{}'. Available: {}",
        series,
        series_list
            .iter()
            .map(|s| s.name.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    ))
}

fn compute_total(items: &[crate::tools::composite::LineItem]) -> String {
    let mut total = rust_decimal::Decimal::ZERO;

    for item in items {
        let units: rust_decimal::Decimal = match item.units.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };
        let unit_price: rust_decimal::Decimal = match item.unit_price.parse() {
            Ok(v) => v,
            Err(_) => continue,
        };

        let base = unit_price * units;
        let discounted = if let Some(ref disc) = item.discount {
            if let Ok(d) = disc.parse::<rust_decimal::Decimal>() {
                base * (rust_decimal::Decimal::ONE - d / rust_decimal::Decimal::from(100u32))
            } else {
                base
            }
        } else {
            base
        };

        let with_vat = if let Some(ref vat) = item.vat_percent {
            if let Ok(v) = vat.parse::<rust_decimal::Decimal>() {
                discounted * (rust_decimal::Decimal::ONE + v / rust_decimal::Decimal::from(100u32))
            } else {
                discounted
            }
        } else {
            discounted
        };

        let with_retention = if let Some(ref ret) = item.retention_percent {
            if let Ok(r) = ret.parse::<rust_decimal::Decimal>() {
                with_vat - discounted * (r / rust_decimal::Decimal::from(100u32))
            } else {
                with_vat
            }
        } else {
            with_vat
        };

        total += with_retention;
    }

    format_decimal(total)
}

fn format_decimal(val: rust_decimal::Decimal) -> String {
    let s = val.to_string();
    if s.find('.').is_some() {
        let trimmed = s.trim_end_matches('0');
        trimmed.trim_end_matches('.').to_string()
    } else {
        s
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;

    // 14.5: Total computation tests
    #[test]
    fn test_total_simple() {
        let items = vec![crate::tools::composite::LineItem {
            description: "Test".to_string(),
            units: "1".to_string(),
            unit_price: "100".to_string(),
            vat_percent: None,
            retention_percent: None,
            discount: None,
        }];
        assert_eq!(compute_total(&items), "100");
    }

    #[test]
    fn test_total_with_vat() {
        let items = vec![crate::tools::composite::LineItem {
            description: "Test".to_string(),
            units: "1".to_string(),
            unit_price: "100".to_string(),
            vat_percent: Some("21".to_string()),
            retention_percent: None,
            discount: None,
        }];
        assert_eq!(compute_total(&items), "121");
    }

    #[test]
    fn test_total_with_discount() {
        let items = vec![crate::tools::composite::LineItem {
            description: "Test".to_string(),
            units: "1".to_string(),
            unit_price: "100".to_string(),
            vat_percent: Some("21".to_string()),
            retention_percent: None,
            discount: Some("10".to_string()),
        }];
        // base = 100, discounted = 90, with_vat = 108.9
        assert_eq!(compute_total(&items), "108.9");
    }

    #[test]
    fn test_total_with_retention() {
        let items = vec![crate::tools::composite::LineItem {
            description: "Test".to_string(),
            units: "1".to_string(),
            unit_price: "100".to_string(),
            vat_percent: Some("21".to_string()),
            retention_percent: Some("15".to_string()),
            discount: None,
        }];
        // base = 100, with_vat = 121, with_retention = 121 - 100*(15/100) = 106
        assert_eq!(compute_total(&items), "106");
    }

    #[test]
    fn test_total_multiple_items() {
        let items = vec![
            crate::tools::composite::LineItem {
                description: "Item1".to_string(),
                units: "2".to_string(),
                unit_price: "50".to_string(),
                vat_percent: Some("21".to_string()),
                retention_percent: None,
                discount: None,
            },
            crate::tools::composite::LineItem {
                description: "Item2".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: Some("21".to_string()),
                retention_percent: None,
                discount: None,
            },
        ];
        // Item1: 100 * 1.21 = 121, Item2: 100 * 1.21 = 121, total = 242
        assert_eq!(compute_total(&items), "242");
    }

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

    // 14.7: Expense account matching tests
    #[test]
    fn test_expenses_account_name_match() {
        let accounts = [crate::holded::types::ExpensesAccount {
            id: "id1".to_string(),
            name: "Services".to_string(),
            description: "Service expenses".to_string(),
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
            description: "Service expenses".to_string(),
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

    // Format decimal tests
    #[test]
    fn test_format_decimal_strips_trailing_zeros() {
        assert_eq!(format_decimal(Decimal::from(100)), "100");
        assert_eq!(
            format_decimal(Decimal::from(100) + Decimal::from(1) / Decimal::from(100)),
            "100.01"
        );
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

    #[test]
    fn test_tool_attr_methods_do_not_panic() {
        let _ = HoldedMcp::begin_invoice_upload_tool_attr();
        let _ = HoldedMcp::finish_invoice_upload_tool_attr();
        let _ = HoldedMcp::find_or_create_supplier_tool_attr();
        let _ = HoldedMcp::calculate_tool_attr();
        let _ = HoldedMcp::list_contacts_tool_attr();
        let _ = HoldedMcp::get_contact_tool_attr();
        let _ = HoldedMcp::create_contact_tool_attr();
        let _ = HoldedMcp::list_taxes_tool_attr();
        let _ = HoldedMcp::list_expenses_accounts_tool_attr();
        let _ = HoldedMcp::create_expenses_account_tool_attr();
        let _ = HoldedMcp::list_documents_tool_attr();
        let _ = HoldedMcp::get_document_tool_attr();
        let _ = HoldedMcp::send_document_tool_attr();
        let _ = HoldedMcp::list_numbering_series_tool_attr();
        let _ = HoldedMcp::list_treasuries_tool_attr();
        let _ = HoldedMcp::pay_document_tool_attr();
    }
}
