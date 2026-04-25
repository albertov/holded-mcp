use holded_mcp::holded::client::HoldedClient;
use holded_mcp::server::HoldedMcp;
use lopdf::{Document, Stream, dictionary};
use serde_json::json;
use wiremock::matchers::{body_partial_json, header, method, path, path_regex, query_param};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn mock_server() -> MockServer {
    MockServer::start().await
}

fn client_for_server(server: &MockServer) -> HoldedClient {
    HoldedClient::new_with_base("test-key".to_string(), server.uri())
}

fn sample_pdf_bytes() -> Vec<u8> {
    vec![0x25, 0x50, 0x44, 0x46, 0x2D, 0x31, 0x2E, 0x34]
}

fn sample_renderable_pdf_bytes(page_count: usize) -> Vec<u8> {
    assert!(page_count > 0, "page_count must be greater than zero");

    let mut doc = Document::with_version("1.5");
    let pages_id = doc.new_object_id();
    let catalog_id = doc.new_object_id();

    let mut kids = Vec::with_capacity(page_count);

    for _ in 0..page_count {
        let content_id = doc.add_object(Stream::new(dictionary! {}, Vec::new()));
        let page_id = doc.new_object_id();

        let page = dictionary! {
            "Type" => "Page",
            "Parent" => pages_id,
            "Contents" => content_id,
            "MediaBox" => vec![0.into(), 0.into(), 595.into(), 842.into()],
        };

        doc.objects.insert(page_id, page.into());
        kids.push(page_id.into());
    }

    let pages = dictionary! {
        "Type" => "Pages",
        "Kids" => kids,
        "Count" => i64::try_from(page_count).expect("page_count should fit in i64"),
    };
    doc.objects.insert(pages_id, pages.into());

    let catalog = dictionary! {
        "Type" => "Catalog",
        "Pages" => pages_id,
    };
    doc.objects.insert(catalog_id, catalog.into());
    doc.trailer.set("Root", catalog_id);

    let mut bytes = Vec::new();
    doc.save_to(&mut bytes)
        .expect("sample PDF generation should succeed");
    bytes
}

fn write_temp_pdf_file(pdf_bytes: &[u8]) -> std::path::PathBuf {
    let path = std::env::temp_dir().join(format!("holded-mcp-test-{}.pdf", uuid::Uuid::new_v4()));
    std::fs::write(&path, pdf_bytes).expect("temporary PDF write should succeed");
    path
}

fn assert_begin_upload_result(result: rmcp::model::CallToolResult, expected_pages: usize) {
    assert_eq!(result.is_error, Some(false), "begin upload should succeed");

    let metadata_text = result
        .content
        .first()
        .and_then(|c| c.as_text())
        .expect("first content block should be JSON text");

    let metadata: serde_json::Value =
        serde_json::from_str(&metadata_text.text).expect("metadata text should be valid JSON");

    assert!(
        metadata
            .get("uuid")
            .and_then(serde_json::Value::as_str)
            .is_some(),
        "metadata should include uuid"
    );
    assert_eq!(
        metadata.get("pages").and_then(serde_json::Value::as_u64),
        Some(u64::try_from(expected_pages).expect("expected_pages should fit in u64")),
        "metadata pages should match PDF page count"
    );

    assert_eq!(
        result.content.len(),
        expected_pages + 1,
        "result should include one metadata block and one image per page"
    );

    for (index, content) in result.content.iter().skip(1).enumerate() {
        let image = content
            .as_image()
            .expect("content after metadata should be image blocks");
        assert_eq!(
            image.mime_type,
            "image/png",
            "image block {} should be PNG",
            index + 1
        );
        assert!(
            !image.data.is_empty(),
            "image block {} should include base64 data",
            index + 1
        );
    }
}

/// Extract the first text block from a `CallToolResult`, unwrapping the Result.
fn extract_text(result: Result<rmcp::model::CallToolResult, rmcp::Error>) -> String {
    let ctr = result.expect("tool call should succeed");
    ctr.content
        .first()
        .and_then(|c| c.as_text())
        .expect("first content block should be text")
        .text
        .clone()
}

// -- Helpers for pagination --

// all_contacts() paginates: page=1 returns contacts, page=2 returns [] to stop.
async fn mount_contacts_page1(server: &MockServer, contacts: serde_json::Value, expect_count: u64) {
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/contacts"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(contacts))
        .expect(expect_count)
        .mount(server)
        .await;
}

async fn mount_contacts_page2(server: &MockServer, expect_count: u64) {
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/contacts"))
        .and(query_param("page", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(expect_count)
        .mount(server)
        .await;
}

async fn mount_search_contact_existing(
    server: &MockServer,
    contact: serde_json::Value,
    count: u64,
) {
    mount_contacts_page1(server, contact, count).await;
    mount_contacts_page2(server, count).await;
}

async fn mount_search_contact_new(server: &MockServer, count: u64) {
    mount_contacts_page1(server, json!([]), count).await;
}

// -- HoldedClient auth tests --

// 15.2: Test auth headers
#[tokio::test]
async fn test_auth_headers() {
    let server = mock_server().await;
    let client = client_for_server(&server);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .and(header("key", "test-key"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    let _ = client.list_taxes().await;
}

// -- Rate limiter tests --

// 15.3: Test rate limiter throttles when exhausted
#[tokio::test]
async fn test_rate_limiter_throttles() {
    let server = mock_server().await;
    let client = client_for_server(&server);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    let start = std::time::Instant::now();
    let _ = client.list_taxes().await;
    let elapsed = start.elapsed();

    assert!(elapsed.as_millis() < 5000);
}

// -- HTTP 429 retry tests --

// 15.4: Test retry on 429
#[tokio::test]
async fn test_retry_on_429() {
    let server = mock_server().await;

    static RETRY_COUNTER: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

    // Reset counter (best effort for test isolation)
    RETRY_COUNTER.store(0, std::sync::atomic::Ordering::SeqCst);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(|_req: &wiremock::Request| {
            let n = RETRY_COUNTER.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
            if n == 0 {
                ResponseTemplate::new(429).set_body_json(json!({"error": "rate limit"}))
            } else {
                ResponseTemplate::new(200).set_body_json(json!([]))
            }
        })
        .expect(2..)
        .mount(&server)
        .await;

    let client = client_for_server(&server);
    let result = client.list_taxes().await;
    assert!(result.is_ok());
}

// -- Cache tests --

// 15.5: Test cache behavior
#[tokio::test]
async fn test_cache() {
    let server = mock_server().await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "tax1",
                "key": "p_iva_21",
                "name": "IVA 21%",
                "amount": "21",
                "scope": "purchases",
                "group": "iva",
                "type": "percent"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    let client = client_for_server(&server);
    let _ = client.list_taxes().await;
    let _ = client.list_taxes().await;
}

// -- begin_invoice_upload tests --

// 15.6: Test begin_invoice_upload
#[tokio::test]
async fn test_begin_invoice_upload() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let pdf_path = write_temp_pdf_file(&sample_renderable_pdf_bytes(1));
    let result = mcp
        .begin_invoice_upload(pdf_path.to_string_lossy().into_owned())
        .await;
    let _ = std::fs::remove_file(pdf_path);

    let result = result.expect("begin_invoice_upload should succeed for valid PDF");
    assert_begin_upload_result(result, 1);
}

#[tokio::test]
async fn test_begin_invoice_upload_multi_page_pdf() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let pdf_path = write_temp_pdf_file(&sample_renderable_pdf_bytes(2));
    let result = mcp
        .begin_invoice_upload(pdf_path.to_string_lossy().into_owned())
        .await;
    let _ = std::fs::remove_file(pdf_path);

    let result = result.expect("begin_invoice_upload should succeed for multi-page PDF");
    assert_begin_upload_result(result, 2);
}

// -- finish_invoice_upload tests --

// 15.7: Test finish_invoice_upload with existing contact
#[tokio::test]
async fn test_finish_invoice_existing_contact() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_existing(
        &server,
        json!([
            {
                "id": "contact123",
                "name": "Test Supplier",
                "code": "ES12345678",
                "type": "supplier"
            }
        ]),
        1,
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc123",
            "invoiceNum": "P-0001",
            "contactId": "contact123",
            "date": 1700000000,
            "total": "121.00",
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc123"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc123",
            "docNumber": "P-0001",
            "contact": "contact123",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Test item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc123/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Test Supplier".to_string(),
            contact_nif: Some("ES12345678".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "SUP-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(result.contains("doc123") || result.contains("P-0001"));
}

// 15.8: Test finish_invoice_upload with new contact
#[tokio::test]
async fn test_finish_invoice_new_contact() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-contact-123",
            "name": "New Supplier",
            "code": "ES99999999",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc456",
            "invoiceNum": "P-0002",
            "contactId": "new-contact-123",
            "date": 1700000000,
            "total": "100.00",
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc456"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc456",
            "docNumber": "P-0002",
            "contact": "new-contact-123",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Test item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc456/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "New Supplier".to_string(),
            contact_nif: Some("ES99999999".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(result.contains("doc456") || result.contains("P-0002"));
}

// 15.8b: Test finish_invoice_upload sends contactCode and contactName fallbacks
#[tokio::test]
async fn test_finish_invoice_sends_contact_fallbacks() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "fallback-contact",
            "status": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Verify the document creation POST includes contactCode and contactName
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(json!({
            "contactId": "fallback-contact",
            "contactCode": "B12345678",
            "contactName": "Fallback Supplier"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-fallback",
            "invoiceNum": "P-FALL",
            "contactId": "fallback-contact",
            "date": 1700000000,
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-fallback"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-fallback",
            "docNumber": "P-FALL",
            "contact": "fallback-contact",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Test", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc-fallback/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Fallback Supplier".to_string(),
            contact_nif: Some("B12345678".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("doc-fallback"),
        "should succeed with contact fallback fields: {result}"
    );
}

// 15.9: Test finish_invoice_upload partial failure
#[tokio::test]
async fn test_finish_invoice_partial_failure() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-err",
            "name": "Error Supplier",
            "code": "ES00000001",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-err",
            "invoiceNum": "P-0003",
            "contactId": "contact-err",
            "date": 1700000000,
            "total": "100.00",
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock (verification must pass so attach step is reached)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-err"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-err",
            "docNumber": "P-0003",
            "contact": "contact-err",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Test item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc-err/attach",
        ))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "upload failed"})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Error Supplier".to_string(),
            contact_nif: Some("ES00000001".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(result.contains("error") || result.contains("doc-err"));
}

// 15.10: Test finish_invoice_upload with numbering series
#[tokio::test]
async fn test_finish_invoice_numbering_series() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-series",
            "name": "Series Supplier",
            "code": "ES00000002",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/numberingseries/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "series123",
                "name": "Factura Compra",
                "format": "P-{num}",
                "lastUsed": 100,
                "type": "purchase"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(json!({"numSerieId": "series123"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-series",
            "invoiceNum": "P-0101",
            "contactId": "contact-series",
            "date": 1700000000,
            "total": "100.00",
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-series"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-series",
            "docNumber": "P-0101",
            "contact": "contact-series",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Test item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc-series/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let _ = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Series Supplier".to_string(),
            contact_nif: Some("ES00000002".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: Some("Factura Compra".to_string()),
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;
}

// 15.11: Test finish_invoice_upload rejects sales invoice docType
#[tokio::test]
async fn test_finish_invoice_rejects_sales_doc_type() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "invoice".to_string(),
            contact_name: "Test".to_string(),
            contact_nif: None,
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("Unsupported docType") && result.contains("invoice"),
        "should reject 'invoice' docType: {result}"
    );
}

// 15.12: Test find_or_create_supplier existing
#[tokio::test]
async fn test_find_or_create_supplier_existing() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    mount_search_contact_existing(
        &server,
        json!([
            {
                "id": "existing-123",
                "name": "Existing Supplier",
                "code": "ES11111111",
                "type": "supplier"
            }
        ]),
        1,
    )
    .await;

    let result = mcp
        .find_or_create_supplier(holded_mcp::tools::composite::FindOrCreateSupplierParams {
            nif: "ES11111111".to_string(),
            name: "Existing Supplier".to_string(),
            address: None,
            city: None,
            postal_code: None,
            province: None,
            country: None,
            tax_operation: None,
            default_expenses_account: None,
        })
        .await;

    assert!(result.contains("existing-123"));
    assert!(result.contains("is_new") && result.contains("false"));
}

// 15.13: Test find_or_create_supplier new
#[tokio::test]
async fn test_find_or_create_supplier_new() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-supplier-456",
            "name": "New Supplier",
            "code": "ES22222222",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .find_or_create_supplier(holded_mcp::tools::composite::FindOrCreateSupplierParams {
            nif: "ES22222222".to_string(),
            name: "New Supplier".to_string(),
            address: Some("Calle Mayor 1".to_string()),
            city: Some("Madrid".to_string()),
            postal_code: Some("28001".to_string()),
            province: Some("Madrid".to_string()),
            country: Some("ES".to_string()),
            tax_operation: None,
            default_expenses_account: Some("Services".to_string()),
        })
        .await;

    assert!(result.contains("new-supplier-456"));
    assert!(result.contains("is_new") && result.contains("true"));
}

// 15.13b: find_or_create_supplier uses input params when API returns minimal response
#[tokio::test]
async fn test_find_or_create_supplier_returns_input_params_for_new() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    mount_search_contact_new(&server, 2).await;

    // API returns only _id — no name, no code (simulates real Holded behavior)
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-id-789"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .find_or_create_supplier(holded_mcp::tools::composite::FindOrCreateSupplierParams {
            nif: "ES33333333".to_string(),
            name: "Acme Corp".to_string(),
            address: None,
            city: None,
            postal_code: None,
            province: None,
            country: None,
            tax_operation: None,
            default_expenses_account: None,
        })
        .await;

    let parsed: serde_json::Value =
        serde_json::from_str(&result).expect("result should be valid JSON");
    assert_eq!(parsed["is_new"], true);
    assert_eq!(
        parsed["name"], "Acme Corp",
        "should return input name, not API null"
    );
    assert_eq!(
        parsed["code"], "ES33333333",
        "should return input NIF, not API null"
    );
    assert!(parsed["id"].is_string(), "should return API-assigned id");
}

// 15.13c: find_or_create_supplier falls back to name search when NIF not found
#[tokio::test]
async fn test_find_or_create_supplier_name_fallback() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mount contacts: NIF won't match, but name will (with different accent)
    mount_search_contact_existing(
        &server,
        json!([
            {
                "id": "name-match-456",
                "name": "Canal de Isabel II",
                "code": "DIFFERENT-NIF",
                "type": "supplier"
            }
        ]),
        // Called twice: once for NIF search (no match), once for name search
        2,
    )
    .await;

    // No POST to /contacts should happen — supplier already exists by name
    let result = mcp
        .find_or_create_supplier(holded_mcp::tools::composite::FindOrCreateSupplierParams {
            nif: "A86488087".to_string(),
            name: "Canal de Isabel II".to_string(),
            address: None,
            city: None,
            postal_code: None,
            province: None,
            country: None,
            tax_operation: None,
            default_expenses_account: None,
        })
        .await;

    let parsed: serde_json::Value =
        serde_json::from_str(&result).expect("result should be valid JSON");
    assert_eq!(
        parsed["id"], "name-match-456",
        "should find existing supplier by name when NIF doesn't match"
    );
    assert_eq!(
        parsed["is_new"], false,
        "should not create a new supplier when found by name"
    );
}

// 15.14: Test send_document
#[tokio::test]
async fn test_send_document() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/invoice/doc123/send"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .send_document(holded_mcp::tools::escape_hatch::SendDocumentParams {
            doc_type: "invoice".to_string(),
            document_id: "doc123".to_string(),
            emails: vec!["test@example.com".to_string()],
            subject: Some("This is a test subject".to_string()),
            message: Some("This is a test message that is long enough".to_string()),
        })
        .await;

    assert!(result.contains("success"));
}

// 15.15: Test pay_document
#[tokio::test]
async fn test_pay_document() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase/doc123/pay"))
        .and(body_partial_json(json!({"treasury": "treasury123"})))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "invoiceId": "doc123",
            "invoiceNum": "P-001",
            "paymentId": "payment123"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .pay_document(holded_mcp::tools::escape_hatch::PayDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc123".to_string(),
            date: "2026-01-15".to_string(),
            amount: "100.00".to_string(),
            treasury_id: "treasury123".to_string(),
            description: Some("Payment test".to_string()),
        })
        .await;

    assert!(result.contains("payment123"));
}

// 15.16: Test upload session expiry
#[tokio::test]
async fn test_upload_session_expiry() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let result = mcp
        .begin_invoice_upload("nonexistent.pdf".to_string())
        .await;
    let error = result.expect_err("missing PDF should return an error");
    assert!(
        error.to_string().contains("Failed to read file"),
        "unexpected begin_invoice_upload error: {}",
        error
    );
}

// 15.17: Test field mappings end-to-end
#[tokio::test]
async fn test_field_mappings() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-map",
            "name": "Map Supplier",
            "code": "ES33333333",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(
            json!({"items": [{"name": "Service A", "units": "2", "subtotal": "50.00"}]}),
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-map",
            "invoiceNum": "P-0004",
            "contactId": "contact-map",
            "date": 1700000000,
            "total": "100.00",
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-map"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-map",
            "docNumber": "P-0004",
            "contact": "contact-map",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Service A", "price": 50.0, "units": 2}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc-map/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let _ = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Map Supplier".to_string(),
            contact_nif: Some("ES33333333".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "SUP-002".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Service A".to_string(),
                units: "2".to_string(),
                unit_price: "50.00".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;
}

// 15.18: Test finish_invoice_upload rejects creditnote docType
#[tokio::test]
async fn test_finish_invoice_rejects_creditnote() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "creditnote".to_string(),
            contact_name: "Test".to_string(),
            contact_nif: None,
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("Unsupported docType") && result.contains("creditnote"),
        "should reject 'creditnote' docType: {result}"
    );
}

// 15.19: Test invalid numbering series
#[tokio::test]
async fn test_finish_invoice_invalid_numbering_series() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-invalid-series",
            "name": "Invalid Series Supplier",
            "code": "ES55555555",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/numberingseries/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "series-real",
                "name": "Real Series",
                "format": "P-{num}",
                "lastUsed": 10,
                "type": "purchase"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Invalid Series Supplier".to_string(),
            contact_nif: Some("ES55555555".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: Some("Nonexistent Series".to_string()),
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(result.contains("error") || result.contains("numbering series"));
}

// 15.20: Test send_email rejected for purchase documents
#[tokio::test]
async fn test_send_email_purchase_error() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Test".to_string(),
            contact_nif: Some("ES00000000".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: Some("test@example.com".to_string()),
            total: None,
        })
        .await;

    assert!(
        result.contains("send_email") && result.contains("not supported"),
        "should reject send_email for purchase documents: {result}"
    );
}

// 15.21: Test purchaserefund doc_type
#[tokio::test]
async fn test_finish_invoice_purchaserefund() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-refund",
            "name": "Refund Supplier",
            "code": "ES66666666",
            "type": "supplier"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchaserefund"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-refund",
            "invoiceNum": "PR-0001",
            "contactId": "contact-refund",
            "date": 1700000000,
            "total": "50.00",
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET mock
    Mock::given(method("GET"))
        .and(path(
            "/api/invoicing/v1/documents/purchaserefund/doc-refund",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-refund",
            "docNumber": "PR-0001",
            "contact": "contact-refund",
            "date": 1700000000,
            "total": 50.0,
            "products": [{"name": "Refund item", "price": 50.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchaserefund/doc-refund/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let _ = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchaserefund".to_string(),
            contact_name: "Refund Supplier".to_string(),
            contact_nif: Some("ES66666666".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "SUP-REF-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Refund item".to_string(),
                units: "1".to_string(),
                unit_price: "50".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;
}

// 15.22: Test finish_invoice_upload rejects estimate docType
#[tokio::test]
async fn test_finish_invoice_rejects_estimate() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "estimate".to_string(),
            contact_name: "Test".to_string(),
            contact_nif: None,
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("Unsupported docType") && result.contains("estimate"),
        "should reject 'estimate' docType: {result}"
    );
}

// 15.23: Test finish_invoice_upload rejects receiptnote docType
#[tokio::test]
async fn test_finish_invoice_rejects_receiptnote() {
    let client = HoldedClient::new("test".to_string());
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "receiptnote".to_string(),
            contact_name: "Test".to_string(),
            contact_nif: None,
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("Unsupported docType") && result.contains("receiptnote"),
        "should reject 'receiptnote' docType: {result}"
    );
}

// 15.24: Session survives failed finish_invoice_upload (can retry)
#[tokio::test]
async fn test_session_survives_failed_finish() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    // Mount contacts returning empty (no match), then creation fails with 500
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({"error": "internal"})))
        .mount(&server)
        .await;

    // Attempt finish — should fail on contact creation
    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Test Supplier".to_string(),
            contact_nif: Some("ES99999999".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "TEST-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    // Should have failed
    let result_json: serde_json::Value =
        serde_json::from_str(&result).expect("result should be valid JSON");
    assert!(
        result_json.get("error").is_some(),
        "finish should have failed: {result}"
    );

    // Session should still exist for retry
    assert!(
        mcp.has_pending_upload(&uuid),
        "session should survive a failed finish_invoice_upload"
    );
}

// Bug 1: Empty response body should return clear error, not serde gibberish
#[tokio::test]
async fn test_empty_body_returns_clear_error() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/treasury"))
        .respond_with(ResponseTemplate::new(200).set_body_bytes(Vec::new()))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp.list_treasuries().await;
    assert!(
        result.contains("error"),
        "empty body should return an error, got: {}",
        result
    );
    assert!(
        result.contains("empty"),
        "error should mention empty body, got: {}",
        result
    );
}

// -- Comma decimal normalization --

#[tokio::test]
async fn test_finish_invoice_comma_decimal_normalization() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    // Contact search → empty (triggers creation)
    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "c1",
            "status": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "t1",
                "key": "p_iva_21",
                "name": "IVA 21%",
                "amount": "21",
                "scope": "purchases",
                "group": "iva",
                "type": "percent"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    // Verify the POST body uses dot decimals (comma was normalized)
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(json!({
            "items": [{"subtotal": "30.57"}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-comma",
            "invoiceNum": "P-COMMA",
            "contactId": "c1",
            "date": 1700000000,
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-comma"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-comma",
            "docNumber": "P-COMMA",
            "contact": "c1",
            "date": 1700000000,
            "total": 36.99,
            "products": [{"name": "Test item", "price": 30.57, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc-comma/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Comma Supplier".to_string(),
            contact_nif: Some("ES11111111".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "COMMA-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Test item".to_string(),
                units: "1".to_string(),
                unit_price: "30,57".to_string(), // comma!
                vat_percent: Some("21".to_string()),
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: Some("36,99".to_string()), // comma!
        })
        .await;

    assert!(
        result.contains("warnings"),
        "should contain warnings about normalization: {result}"
    );
    assert!(
        result.contains("normalized"),
        "warnings should mention 'normalized': {result}"
    );
    assert!(
        !result.contains("\"error\""),
        "should not contain an error: {result}"
    );
}

// -- Verification mismatch --

#[tokio::test]
async fn test_finish_invoice_verification_mismatch() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_existing(
        &server,
        json!([
            {
                "id": "contact-ver",
                "name": "Verification Supplier",
                "code": "ES44444444",
                "type": "supplier"
            }
        ]),
        1,
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "t1",
                "key": "p_iva_21",
                "name": "IVA 21%",
                "amount": "21",
                "scope": "purchases",
                "group": "iva",
                "type": "percent"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-bad",
            "invoiceNum": "P-BAD",
            "contactId": "contact-ver",
            "date": 1700000000,
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET returns an empty shell
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-bad"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-bad",
            "docNumber": "",
            "contact": "",
            "products": [],
            "total": "0",
            "date": 1700000000
        })))
        .expect(1)
        .mount(&server)
        .await;

    // No attach mock — verification should fail before reaching it

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Verification Supplier".to_string(),
            contact_nif: Some("ES44444444".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "VER-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Real item".to_string(),
                units: "1".to_string(),
                unit_price: "100.00".to_string(),
                vat_percent: Some("21".to_string()),
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: Some("121.00".to_string()),
        })
        .await;

    assert!(result.contains("error"), "should contain 'error': {result}");
    assert!(
        result.contains("VERIFICATION FAILED"),
        "should mention VERIFICATION FAILED: {result}"
    );
    assert!(
        result.contains("doc-bad"),
        "should include doc_id 'doc-bad': {result}"
    );
}

// -- contact_created true --

#[tokio::test]
async fn test_finish_invoice_contact_created_true() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_new(&server, 2).await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/contacts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-contact-cc",
            "status": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-cc",
            "invoiceNum": "P-CC",
            "contactId": "new-contact-cc",
            "date": 1700000000,
            "items": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-cc"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-cc",
            "docNumber": "P-CC",
            "contact": "new-contact-cc",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/doc-cc/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "New CC Supplier".to_string(),
            contact_nif: Some("ES77777777".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "CC-001".to_string(),
            date: "2026-01-15".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("\"contact_created\":true"),
        "should contain contact_created:true: {result}"
    );
}

// -- get_document empty shell warning --

#[tokio::test]
async fn test_get_document_empty_shell_warning() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-empty"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-empty",
            "docNumber": "",
            "contact": "",
            "products": [],
            "total": "0",
            "date": 1700000000
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-empty/attachments/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1, "attachments": []
        })))
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-empty".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        result.contains("warnings"),
        "should contain 'warnings' for empty shell: {result}"
    );
    assert!(
        result.contains("empty shell"),
        "should mention 'empty shell': {result}"
    );
}

// -- get_document no warning for valid --

#[tokio::test]
async fn test_get_document_no_warning_for_valid() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-valid"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-valid",
            "docNumber": "P-VALID",
            "contact": "c1",
            "date": 1700000000,
            "total": 121.0,
            "products": [{"name": "Service", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-valid/attachments/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1, "attachments": []
        })))
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-valid".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        !result.contains("warnings"),
        "should NOT contain 'warnings' for valid document: {result}"
    );
}

// -- get_document currency warning --

#[tokio::test]
async fn test_get_document_currency_warning() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-usd"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-usd",
            "docNumber": "P-200",
            "contact": "c1",
            "date": 1700000000,
            "total": 445.06,
            "products": [{"name": "Service", "price": 154.06, "units": 1}],
            "currency": "USD",
            "currencyChange": 1.17
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Mock attachments endpoint (get_document now fetches these)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-usd/attachments/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "attachments": []
        })))
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-usd".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        result.contains("warnings"),
        "should contain 'warnings' for USD document: {result}"
    );
    assert!(
        result.contains("USD"),
        "warning should mention USD: {result}"
    );
    assert!(
        result.contains("1.17"),
        "warning should mention exchange rate: {result}"
    );
}

#[tokio::test]
async fn test_get_document_no_currency_warning_for_eur() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-eur"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-eur",
            "docNumber": "P-300",
            "contact": "c1",
            "date": 1700000000,
            "total": 121.0,
            "products": [{"name": "Service", "price": 100.0, "units": 1}],
            "currency": "EUR",
            "currencyChange": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-eur".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        !result.contains("warnings"),
        "should NOT contain 'warnings' for EUR document: {result}"
    );
}

#[tokio::test]
async fn test_get_document_no_currency_warning_for_string_one() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // currencyChange as string "1.00" — must NOT trigger warning
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-eur2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-eur2",
            "docNumber": "P-301",
            "contact": "c1",
            "date": 1700000000,
            "total": 50.0,
            "products": [{"name": "Widget", "price": 50.0, "units": 1}],
            "currency": "EUR",
            "currencyChange": "1.00"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-eur2".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        !result.contains("warnings"),
        "should NOT contain 'warnings' for currencyChange '1.00': {result}"
    );
}

// -- get_document attachments --

#[tokio::test]
async fn test_get_document_includes_attachments() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-att"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-att",
            "docNumber": "P-400",
            "contact": "c1",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Service", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-att/attachments/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "attachments": ["invoice.pdf", "receipt.png"]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-att".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        result.contains("attachments"),
        "should contain 'attachments': {result}"
    );
    assert!(
        result.contains("invoice.pdf"),
        "should contain 'invoice.pdf': {result}"
    );
    assert!(
        result.contains("receipt.png"),
        "should contain 'receipt.png': {result}"
    );
}

#[tokio::test]
async fn test_get_document_no_attachments_when_empty() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-noatt"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-noatt",
            "docNumber": "P-401",
            "contact": "c1",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Service", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-noatt/attachments/list"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "attachments": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = extract_text(
        mcp.get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-noatt".to_string(),
            include_pdf: false,
        })
        .await,
    );

    assert!(
        !result.contains("attachments"),
        "should NOT contain 'attachments' when empty: {result}"
    );
}

// -- list_documents currency warning + pagination --

#[tokio::test]
async fn test_list_documents_currency_warning() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Page 1: return docs with mixed currencies
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "d1", "docNumber": "P-1", "contact": "c1",
                "date": 1700000000, "total": 100.0,
                "products": [], "currency": "EUR", "currencyChange": 1
            },
            {
                "id": "d2", "docNumber": "P-2", "contact": "c2",
                "date": 1700000000, "total": 445.06,
                "products": [], "currency": "USD", "currencyChange": 1.17
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    // Page 2: empty (signals end of iteration)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .list_documents(holded_mcp::tools::escape_hatch::ListDocumentsParams {
            doc_type: "purchase".to_string(),
            date_from: None,
            date_to: None,
            paid: None,
            contact_id: None,
            billed: None,
            sort: None,
            limit: 10,
            offset: 0,
        })
        .await;

    assert!(
        result.contains("currencyWarning"),
        "should contain 'currencyWarning': {result}"
    );
    assert!(
        result.contains("USD"),
        "warning should mention USD: {result}"
    );
}

#[tokio::test]
async fn test_list_documents_has_more_with_limit() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let docs: Vec<_> = (0..15)
        .map(|i| {
            json!({
                "id": format!("d{i}"),
                "docNumber": format!("P-{i}"),
                "contact": "c1",
                "date": 1700000000,
                "total": 100,
                "products": []
            })
        })
        .collect();

    // Page 1: return 15 docs
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(docs)))
        .expect(1)
        .mount(&server)
        .await;

    // Page 2: empty
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .list_documents(holded_mcp::tools::escape_hatch::ListDocumentsParams {
            doc_type: "purchase".to_string(),
            date_from: None,
            date_to: None,
            paid: None,
            contact_id: None,
            billed: None,
            sort: None,
            limit: 10,
            offset: 0,
        })
        .await;

    assert!(
        result.contains("\"hasMore\":true"),
        "should contain hasMore: {result}"
    );
    assert!(
        result.contains("\"totalCount\":15"),
        "should contain totalCount: {result}"
    );
    assert!(
        result.contains("\"resultCount\":10"),
        "should contain resultCount: {result}"
    );
    assert!(
        result.contains("\"nextOffset\":10"),
        "should contain nextOffset: {result}"
    );
    // Old paginationNote should be gone
    assert!(
        !result.contains("paginationNote"),
        "should NOT contain paginationNote: {result}"
    );
}

#[tokio::test]
async fn test_list_documents_no_has_more_under_limit() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Page 1: return 3 docs (under default limit of 10)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "d1", "docNumber": "P-1", "contact": "c1",
                "date": 1700000000, "total": 100.0,
                "products": []
            },
            {
                "id": "d2", "docNumber": "P-2", "contact": "c2",
                "date": 1700000000, "total": 200.0,
                "products": []
            },
            {
                "id": "d3", "docNumber": "P-3", "contact": "c3",
                "date": 1700000000, "total": 300.0,
                "products": []
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    // Page 2: empty
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .list_documents(holded_mcp::tools::escape_hatch::ListDocumentsParams {
            doc_type: "purchase".to_string(),
            date_from: None,
            date_to: None,
            paid: None,
            contact_id: None,
            billed: None,
            sort: None,
            limit: 10,
            offset: 0,
        })
        .await;

    assert!(
        !result.contains("hasMore"),
        "should NOT contain hasMore when all results fit in limit: {result}"
    );
    assert!(
        result.contains("\"resultCount\":3"),
        "should contain resultCount: {result}"
    );
    assert!(
        result.contains("\"totalCount\":3"),
        "should contain totalCount: {result}"
    );
}

#[tokio::test]
async fn test_list_documents_offset() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let docs: Vec<_> = (0..15)
        .map(|i| {
            json!({
                "id": format!("d{i}"),
                "docNumber": format!("P-{i}"),
                "contact": "c1",
                "date": 1700000000,
                "total": 100,
                "products": []
            })
        })
        .collect();

    // Page 1: return 15 docs
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "1"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!(docs)))
        .expect(1)
        .mount(&server)
        .await;

    // Page 2: empty
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(query_param("page", "2"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Request with offset=10, limit=10 → should get 5 remaining docs
    let result = mcp
        .list_documents(holded_mcp::tools::escape_hatch::ListDocumentsParams {
            doc_type: "purchase".to_string(),
            date_from: None,
            date_to: None,
            paid: None,
            contact_id: None,
            billed: None,
            sort: None,
            limit: 10,
            offset: 10,
        })
        .await;

    assert!(
        result.contains("\"resultCount\":5"),
        "should return 5 remaining docs: {result}"
    );
    assert!(
        result.contains("\"totalCount\":15"),
        "should contain totalCount: {result}"
    );
    assert!(
        !result.contains("hasMore"),
        "should NOT contain hasMore (all remaining fit): {result}"
    );
    // Verify we got the right docs (d10-d14)
    assert!(
        result.contains("\"id\":\"d10\""),
        "should contain d10: {result}"
    );
    assert!(
        result.contains("\"id\":\"d14\""),
        "should contain d14: {result}"
    );
    assert!(
        !result.contains("\"id\":\"d9\""),
        "should NOT contain d9 (before offset): {result}"
    );
}

// -- get_document with includePdf returns data + images --

#[tokio::test]
async fn test_get_document_include_pdf_currency_warning() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock document endpoint
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-usd-review"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-usd-review",
            "docNumber": "P-500",
            "contact": "c1",
            "date": 1700000000,
            "total": 445.06,
            "products": [{"name": "Service", "price": 154.06, "units": 1}],
            "currency": "USD",
            "currencyChange": 1.17
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Mock PDF endpoint — return a renderable PDF
    let pdf_bytes = sample_renderable_pdf_bytes(1);
    let pdf_base64 = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        &pdf_bytes,
    );
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-usd-review/pdf"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(json!({ "status": 1, "data": pdf_base64 })),
        )
        .expect(1)
        .mount(&server)
        .await;

    // Mock attachments endpoint
    Mock::given(method("GET"))
        .and(path(
            "/api/invoicing/v1/documents/purchase/doc-usd-review/attachments/list",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "attachments": []
        })))
        .mount(&server)
        .await;

    let result = mcp
        .get_document(holded_mcp::tools::escape_hatch::GetDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-usd-review".to_string(),
            include_pdf: true,
        })
        .await;

    let result = result.expect("get_document with includePdf should succeed");

    // Should have text content + at least one image block
    assert!(
        result.content.len() >= 2,
        "should have text + image blocks, got {} blocks",
        result.content.len()
    );

    let text_content = result
        .content
        .first()
        .and_then(|c| c.as_text())
        .expect("first content block should be text")
        .text
        .as_str();

    assert!(
        text_content.contains("warnings"),
        "should contain 'warnings': {text_content}"
    );
    assert!(
        text_content.contains("USD"),
        "warning should mention USD: {text_content}"
    );
    assert!(
        text_content.contains("1.17"),
        "warning should mention exchange rate: {text_content}"
    );
    assert!(
        text_content.contains("pdfPages"),
        "should contain pdfPages count: {text_content}"
    );

    // Verify image blocks
    let image = result
        .content
        .get(1)
        .and_then(|c| c.as_image())
        .expect("second content block should be an image");
    assert_eq!(image.mime_type, "image/png", "image should be PNG");
    assert!(!image.data.is_empty(), "image data should not be empty");
}

// -- render_pdf --

#[tokio::test]
async fn test_render_pdf_valid_file() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let pdf_bytes = sample_renderable_pdf_bytes(2);
    let pdf_path = write_temp_pdf_file(&pdf_bytes);

    let result = mcp
        .render_pdf(pdf_path.to_string_lossy().to_string())
        .await
        .expect("render_pdf should succeed");

    // First block is metadata text
    let metadata_text = result
        .content
        .first()
        .and_then(|c| c.as_text())
        .expect("first content block should be text");
    let metadata: serde_json::Value =
        serde_json::from_str(&metadata_text.text).expect("metadata should be valid JSON");
    assert_eq!(
        metadata.get("pages").and_then(serde_json::Value::as_u64),
        Some(2),
        "should report 2 pages"
    );

    // Should have metadata + 2 image blocks
    assert_eq!(result.content.len(), 3, "should have 1 text + 2 image blocks");

    for (i, content) in result.content.iter().skip(1).enumerate() {
        let image = content.as_image().expect("should be an image block");
        assert_eq!(image.mime_type, "image/png", "image {} should be PNG", i);
        assert!(!image.data.is_empty(), "image {} should have data", i);
    }

    std::fs::remove_file(&pdf_path).ok();
}

#[tokio::test]
async fn test_render_pdf_invalid_file() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Write a non-PDF file
    let path = std::env::temp_dir().join(format!("holded-mcp-test-{}.txt", uuid::Uuid::new_v4()));
    std::fs::write(&path, b"This is not a PDF").expect("write should succeed");

    let result = mcp.render_pdf(path.to_string_lossy().to_string()).await;
    assert!(result.is_err(), "render_pdf should fail for non-PDF file");

    std::fs::remove_file(&path).ok();
}

#[tokio::test]
async fn test_render_pdf_missing_file() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let result = mcp
        .render_pdf("/tmp/nonexistent-holded-mcp-test.pdf".to_string())
        .await;
    assert!(result.is_err(), "render_pdf should fail for missing file");
}

// -- update_document rejects approved --

#[tokio::test]
async fn test_update_document_rejects_approved() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-approved"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-approved",
            "docNumber": "P-APP",
            "contact": "c1",
            "date": 1700000000,
            "status": 1,
            "total": 100.0,
            "products": [{"name": "Item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .update_document(holded_mcp::tools::composite::UpdateDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-approved".to_string(),
            items: Some(vec![holded_mcp::tools::composite::LineItem {
                description: "Updated item".to_string(),
                units: "1".to_string(),
                unit_price: "200".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }]),
            date: None,
            notes: None,
            expenses_account: None,
        })
        .await;

    assert!(result.contains("error"), "should contain 'error': {result}");
    assert!(
        result.contains("approved") || result.contains("Cannot modify"),
        "should mention approval status: {result}"
    );
}

// -- update_document success on draft --

#[tokio::test]
async fn test_update_document_success() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // First GET: check approval status (draft)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-draft"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-draft",
            "docNumber": "P-DRAFT",
            "contact": "c1",
            "date": 1700000000,
            "status": 0,
            "total": 50.0,
            "products": [{"name": "Old item", "price": 50.0, "units": 1}]
        })))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {
                "id": "t1",
                "key": "p_iva_21",
                "name": "IVA 21%",
                "amount": "21",
                "scope": "purchases",
                "group": "iva",
                "type": "percent"
            }
        ])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-draft"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Updated",
            "id": "doc-draft"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Second GET: verification after update (need a separate mock since first is consumed)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-draft"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-draft",
            "docNumber": "P-DRAFT",
            "contact": "c1",
            "date": 1700000000,
            "status": 0,
            "total": 242.0,
            "products": [{"name": "New item", "price": 200.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .update_document(holded_mcp::tools::composite::UpdateDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-draft".to_string(),
            items: Some(vec![holded_mcp::tools::composite::LineItem {
                description: "New item".to_string(),
                units: "1".to_string(),
                unit_price: "200".to_string(),
                vat_percent: Some("21".to_string()),
                retention_percent: None,
                discount: None,
            }]),
            date: None,
            notes: None,
            expenses_account: None,
        })
        .await;

    assert!(
        result.contains("\"updated\":true"),
        "should contain updated:true: {result}"
    );
    assert!(
        result.contains("\"total\""),
        "should contain total: {result}"
    );
    assert!(
        !result.contains("\"error\""),
        "should not contain error: {result}"
    );
}

// Update document should succeed even when API response omits id
#[tokio::test]
async fn test_update_document_response_without_id() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // GET: check approval status (draft)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-no-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-no-id",
            "docNumber": "P-NOID",
            "contact": "c1",
            "date": 1700000000,
            "status": 0,
            "total": 100.0,
            "products": [{"name": "Item", "price": 100.0, "units": 1}]
        })))
        .expect(2)
        .mount(&server)
        .await;

    // PUT: API returns response WITHOUT id field (this was causing the bug)
    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-no-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Updated"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .update_document(holded_mcp::tools::composite::UpdateDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-no-id".to_string(),
            items: None,
            date: Some("2024-05-21".to_string()),
            notes: None,
            expenses_account: None,
        })
        .await;

    assert!(
        result.contains("\"updated\":true"),
        "date-only update should succeed even without id in response: {result}"
    );
    assert!(
        !result.contains("\"error\""),
        "should not contain error: {result}"
    );
}

// Bug 3: Payment failure with non-success status should be detected and reported
#[tokio::test]
async fn test_pay_document_failure_status() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // API returns a non-success status (e.g., document is in draft)
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase/doc123/pay"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 0
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .pay_document(holded_mcp::tools::escape_hatch::PayDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc123".to_string(),
            date: "2026-01-15".to_string(),
            amount: "41.86".to_string(),
            treasury_id: "invalid-treasury".to_string(),
            description: None,
        })
        .await;

    assert!(
        result.contains("error"),
        "non-success status should be detected as error, got: {}",
        result
    );
    assert!(
        result.contains("approved"),
        "error should mention document approval, got: {}",
        result
    );
}

// -- update_contact tests --

#[tokio::test]
async fn test_update_contact_success() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock PUT /contacts/{id}
    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/contacts/contact-abc"))
        .and(body_partial_json(json!({
            "billAddress": {
                "country": "Estonia",
                "city": "Tallinn"
            }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Updated",
            "id": "contact-abc"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Mock GET /contacts/{id} for read-back verification
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/contacts/contact-abc"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-abc",
            "name": "Skysales ltd",
            "code": "ESN0531378H",
            "type": "supplier",
            "billAddress": {
                "address": "Valge 13",
                "city": "Tallinn",
                "postalCode": "11415",
                "province": "Harjumaa",
                "country": "Estonia"
            }
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Contacts cache: mock list endpoint so invalidation doesn't fail
    mount_contacts_page1(&server, json!([]), 0).await;
    mount_contacts_page2(&server, 0).await;

    let result = mcp
        .update_contact(holded_mcp::tools::escape_hatch::UpdateContactParams {
            contact_id: "contact-abc".to_string(),
            bill_address: Some(holded_mcp::holded::types::BillAddressUpdate {
                city: Some("Tallinn".to_string()),
                country: Some("Estonia".to_string()),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await;

    assert!(
        result.contains("\"updated\":true"),
        "should contain updated:true: {result}"
    );
    assert!(
        result.contains("Estonia"),
        "should contain updated country: {result}"
    );
    assert!(
        result.contains("Skysales"),
        "should contain contact name from read-back: {result}"
    );
    assert!(
        !result.contains("\"error\""),
        "should not contain error: {result}"
    );
}

#[tokio::test]
async fn test_update_contact_not_found() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock PUT /contacts/{id} returning 404
    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/contacts/nonexistent"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "status": 0,
            "info": "Not found"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .update_contact(holded_mcp::tools::escape_hatch::UpdateContactParams {
            contact_id: "nonexistent".to_string(),
            name: Some("New Name".to_string()),
            ..Default::default()
        })
        .await;

    assert!(
        result.contains("error"),
        "should contain error for 404: {result}"
    );
}

#[tokio::test]
async fn test_update_contact_type() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock PUT /contacts/{id} — verify "type" is sent in the body
    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/contacts/contact-abc"))
        .and(body_partial_json(json!({
            "type": "client"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Updated",
            "id": "contact-abc"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Mock GET for read-back
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/contacts/contact-abc"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-abc",
            "name": "Acme Corp",
            "type": "client"
        })))
        .expect(1)
        .mount(&server)
        .await;

    mount_contacts_page1(&server, json!([]), 0).await;
    mount_contacts_page2(&server, 0).await;

    let result = mcp
        .update_contact(holded_mcp::tools::escape_hatch::UpdateContactParams {
            contact_id: "contact-abc".to_string(),
            contact_type: Some("client".to_string()),
            ..Default::default()
        })
        .await;

    assert!(
        result.contains("\"updated\":true"),
        "should contain updated:true: {result}"
    );
    assert!(
        result.contains("client"),
        "should contain updated type: {result}"
    );
}

#[tokio::test]
async fn test_update_contact_defaults() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock PUT — verify nested defaults are sent
    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/contacts/contact-abc"))
        .and(body_partial_json(json!({
            "defaults": {
                "currency": "eur",
                "language": "es",
                "dueDays": 30
            }
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Updated",
            "id": "contact-abc"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/contacts/contact-abc"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "contact-abc",
            "name": "Acme Corp"
        })))
        .expect(1)
        .mount(&server)
        .await;

    mount_contacts_page1(&server, json!([]), 0).await;
    mount_contacts_page2(&server, 0).await;

    let result = mcp
        .update_contact(holded_mcp::tools::escape_hatch::UpdateContactParams {
            contact_id: "contact-abc".to_string(),
            defaults: Some(holded_mcp::holded::types::UpdateContactDefaults {
                currency: Some("eur".to_string()),
                language: Some("es".to_string()),
                due_days: Some(30),
                ..Default::default()
            }),
            ..Default::default()
        })
        .await;

    assert!(
        result.contains("\"updated\":true"),
        "should contain updated:true: {result}"
    );
    assert!(
        !result.contains("\"error\""),
        "should not contain error: {result}"
    );
}

// -- delete_contact tests --

#[tokio::test]
async fn test_delete_contact_success() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("DELETE"))
        .and(path("/api/invoicing/v1/contacts/contact-to-delete"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Successfully deleted",
            "id": "contact-to-delete"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .delete_contact(holded_mcp::tools::escape_hatch::DeleteContactParams {
            contact_id: "contact-to-delete".to_string(),
        })
        .await;

    assert!(
        result.contains("\"status\":1"),
        "should contain status 1: {result}"
    );
    assert!(
        result.contains("Successfully deleted"),
        "should contain success info: {result}"
    );
}

#[tokio::test]
async fn test_delete_contact_not_found() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    Mock::given(method("DELETE"))
        .and(path("/api/invoicing/v1/contacts/nonexistent"))
        .respond_with(ResponseTemplate::new(404).set_body_json(json!({
            "status": 0,
            "info": "Contact not found"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .delete_contact(holded_mcp::tools::escape_hatch::DeleteContactParams {
            contact_id: "nonexistent".to_string(),
        })
        .await;

    assert!(
        result.contains("error"),
        "should contain error for 404: {result}"
    );
}

// -- applyContactDefaults tests --

#[tokio::test]
async fn test_finish_invoice_always_sends_apply_contact_defaults_false() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_existing(
        &server,
        json!([{
            "id": "c1",
            "name": "Supplier",
            "code": "B11111111",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Key assertion: the POST body must contain applyContactDefaults: false
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(json!({
            "applyContactDefaults": false
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-acd",
            "invoiceNum": "P-ACD",
            "contactId": "c1"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-acd"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-acd",
            "docNumber": "P-ACD",
            "contact": "c1",
            "date": 1700000000,
            "total": 100.0,
            "products": [{"name": "Item", "price": 100.0, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(r"/api/invoicing/v1/documents/purchase/doc-acd/attach"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Supplier".to_string(),
            contact_nif: Some("B11111111".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "INV-ACD".to_string(),
            date: "2026-03-01".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    // If the mock matched (expect(1)), the test passes — applyContactDefaults: false was sent
    assert!(
        result.contains("doc-acd"),
        "should succeed with applyContactDefaults: false in body: {result}"
    );
}

// -- expense account on finish_invoice_upload --

#[tokio::test]
async fn test_finish_invoice_with_expense_account_sets_accounting_account_id() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_existing(
        &server,
        json!([{
            "id": "c1",
            "name": "Supplier",
            "code": "B22222222",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Mock expense accounts list
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/expensesaccounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {"id": "ea-software", "name": "Software", "accountNum": 629},
            {"id": "ea-supplies", "name": "Suministros", "accountNum": 628}
        ])))
        .expect(1)
        .mount(&server)
        .await;

    // Verify the POST body contains accountingAccountId on items
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(json!({
            "applyContactDefaults": false,
            "items": [{"accountingAccountId": "ea-software"}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-ea",
            "invoiceNum": "P-EA",
            "contactId": "c1"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-ea"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-ea",
            "docNumber": "P-EA",
            "contact": "c1",
            "date": 1700000000,
            "total": 50.0,
            "products": [{"name": "SaaS License", "price": 50.0, "units": 1, "account": "ea-software"}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(r"/api/invoicing/v1/documents/purchase/doc-ea/attach"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Supplier".to_string(),
            contact_nif: Some("B22222222".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "INV-EA".to_string(),
            date: "2026-03-01".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "SaaS License".to_string(),
                units: "1".to_string(),
                unit_price: "50".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: Some("Software".to_string()),
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("doc-ea"),
        "should succeed with expense account: {result}"
    );
}

// -- expense account verification catches mismatch --

#[tokio::test]
async fn test_finish_invoice_expense_account_verification_mismatch() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_existing(
        &server,
        json!([{
            "id": "c1",
            "name": "Supplier",
            "code": "B33333333",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/expensesaccounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {"id": "ea-software", "name": "Software", "accountNum": 629},
            {"id": "ea-supplies", "name": "Suministros", "accountNum": 628}
        ])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-mismatch",
            "invoiceNum": "P-MM",
            "contactId": "c1"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET returns a DIFFERENT account than what we sent (simulating override)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-mismatch"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-mismatch",
            "docNumber": "P-MM",
            "contact": "c1",
            "date": 1700000000,
            "total": 50.0,
            "products": [{"name": "SaaS License", "price": 50.0, "units": 1, "account": "ea-supplies"}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Supplier".to_string(),
            contact_nif: Some("B33333333".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "INV-MM".to_string(),
            date: "2026-03-01".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "SaaS License".to_string(),
                units: "1".to_string(),
                unit_price: "50".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }],
            expenses_account: Some("Software".to_string()),
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("VERIFICATION FAILED"),
        "should detect expense account mismatch: {result}"
    );
    assert!(
        result.contains("expense account mismatch"),
        "should mention expense account mismatch: {result}"
    );
}

// -- update_document sends expAccountId --

#[tokio::test]
async fn test_update_document_sends_exp_account_id() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // First GET: check approval status (draft)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-upd"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-upd",
            "docNumber": "P-UPD",
            "contact": "c1",
            "date": 1700000000,
            "status": 0,
            "total": 50.0,
            "products": [{"name": "Old item", "price": 50.0, "units": 1}]
        })))
        .up_to_n_times(1)
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/expensesaccounts"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([
            {"id": "ea-software", "name": "Software", "accountNum": 629}
        ])))
        .expect(1..=2)
        .mount(&server)
        .await;

    // Verify the PUT body contains expAccountId
    Mock::given(method("PUT"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-upd"))
        .and(body_partial_json(json!({
            "expAccountId": "ea-software"
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Updated",
            "id": "doc-upd"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Second GET: verification after update
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-upd"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-upd",
            "docNumber": "P-UPD",
            "contact": "c1",
            "date": 1700000000,
            "status": 0,
            "total": 100.0,
            "products": [{"name": "New item", "price": 100.0, "units": 1, "account": "ea-software"}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .update_document(holded_mcp::tools::composite::UpdateDocumentParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-upd".to_string(),
            items: Some(vec![holded_mcp::tools::composite::LineItem {
                description: "New item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: None,
            }]),
            date: None,
            notes: None,
            expenses_account: Some("Software".to_string()),
        })
        .await;

    // If the mock matched, expAccountId was sent
    assert!(
        result.contains("\"updated\":true"),
        "should succeed with expAccountId in body: {result}"
    );
}

// -- discount field name fix --

#[tokio::test]
async fn test_finish_invoice_discount_uses_correct_field_name() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_upload_sync(uuid, sample_pdf_bytes(), "test.pdf".to_string());

    mount_search_contact_existing(
        &server,
        json!([{
            "id": "c1",
            "name": "Supplier",
            "code": "B44444444",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Verify POST body has items[0].discount (NOT discountPercent)
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .and(body_partial_json(json!({
            "items": [{"discount": "10"}]
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-disc",
            "invoiceNum": "P-DISC",
            "contactId": "c1"
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-disc"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-disc",
            "docNumber": "P-DISC",
            "contact": "c1",
            "date": 1700000000,
            "total": 90.0,
            "products": [{"name": "Discounted Item", "price": 100.0, "units": 1, "discount": 10}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    Mock::given(method("POST"))
        .and(path_regex(r"/api/invoicing/v1/documents/purchase/doc-disc/attach"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_invoice_upload(holded_mcp::tools::composite::FinishInvoiceParams {
            uuid: uuid.to_string(),
            doc_type: "purchase".to_string(),
            contact_name: "Supplier".to_string(),
            contact_nif: Some("B44444444".to_string()),
            contact_address: None,
            contact_city: None,
            contact_postal_code: None,
            contact_province: None,
            contact_country: None,
            supplier_invoice_num: "INV-DISC".to_string(),
            date: "2026-03-01".to_string(),
            due_date: None,
            notes: None,
            items: vec![holded_mcp::tools::composite::LineItem {
                description: "Discounted Item".to_string(),
                units: "1".to_string(),
                unit_price: "100".to_string(),
                vat_percent: None,
                retention_percent: None,
                discount: Some("10".to_string()),
            }],
            expenses_account: None,
            numbering_series: None,
            currency: "eur".to_string(),
            send_email: None,
            total: None,
        })
        .await;

    assert!(
        result.contains("doc-disc"),
        "should succeed with discount field: {result}"
    );
}

// -- delete_document tests --

#[tokio::test]
async fn test_delete_document_success() {
    let server = mock_server().await;
    let client = client_for_server(&server);

    Mock::given(method("DELETE"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-to-delete"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Successfully deleted",
            "id": "doc-to-delete"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = client
        .delete_document("purchase", "doc-to-delete")
        .await
        .expect("delete_document should succeed");

    assert_eq!(result.status, 1);
    assert_eq!(result.info, "Successfully deleted");
    assert_eq!(result.id, "doc-to-delete");
}

// -- begin_recreate tests --

#[tokio::test]
async fn test_begin_recreate_draft_document() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock GET document (draft, status 0)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-recreate"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-recreate",
            "docNumber": "F-0019",
            "contact": "contact-123",
            "contactName": "Test Supplier",
            "date": 1729468800,
            "products": [{
                "name": "Tax preparation",
                "price": 2575.0,
                "units": 1,
                "taxes": ["p_iva_0"],
                "account": "ea-1"
            }],
            "total": "2575.00",
            "subtotal": "2575.00",
            "status": 0,
            "currency": "eur",
            "currencyChange": "1",
            "desc": "45181"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Mock GET PDF — returns base64-encoded renderable PDF
    let pdf_bytes = sample_renderable_pdf_bytes(2);
    let pdf_base64 = base64::Engine::encode(
        &base64::engine::general_purpose::STANDARD,
        &pdf_bytes,
    );
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-recreate/pdf"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "data": pdf_base64,
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .begin_recreate(holded_mcp::tools::composite::BeginRecreateParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-recreate".to_string(),
        })
        .await
        .expect("begin_recreate should succeed for draft document");

    // Verify result structure
    assert_eq!(result.is_error, Some(false), "should succeed");

    let metadata_text = result
        .content
        .first()
        .and_then(|c| c.as_text())
        .expect("first content block should be JSON text");

    let metadata: serde_json::Value =
        serde_json::from_str(&metadata_text.text).expect("metadata should be valid JSON");

    // Verify UUID present
    assert!(
        metadata.get("uuid").and_then(|v| v.as_str()).is_some(),
        "should include uuid"
    );

    // Verify page count
    assert_eq!(
        metadata.get("pages").and_then(|v| v.as_u64()),
        Some(2),
        "should have 2 pages"
    );

    // Verify old_document is NOT included (agent should extract from PDF images only)
    assert!(
        metadata.get("old_document").is_none(),
        "should NOT include old_document metadata"
    );

    // Verify image blocks
    assert_eq!(
        result.content.len(),
        3,
        "should have 1 text + 2 image blocks"
    );
    for content in result.content.iter().skip(1) {
        let image = content.as_image().expect("should be image block");
        assert_eq!(image.mime_type, "image/png");
    }

    // Verify session was stored
    let uuid_str = metadata["uuid"].as_str().unwrap();
    let uuid = uuid::Uuid::parse_str(uuid_str).unwrap();
    assert!(
        mcp.has_pending_recreate(&uuid),
        "should store recreate session"
    );
}

#[tokio::test]
async fn test_begin_recreate_approved_document_rejected() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    // Mock GET document with status 1 (approved)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/doc-approved"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "doc-approved",
            "docNumber": "F-0020",
            "contact": "contact-123",
            "date": 1729468800,
            "products": [],
            "status": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .begin_recreate(holded_mcp::tools::composite::BeginRecreateParams {
            doc_type: "purchase".to_string(),
            document_id: "doc-approved".to_string(),
        })
        .await;

    assert!(result.is_err(), "should reject approved document");
    let err = result.unwrap_err().to_string();
    assert!(
        err.contains("approved") || err.contains("status"),
        "error should mention draft-only: {err}"
    );
}

// -- finish_recreate tests --

fn sample_old_document() -> holded_mcp::holded::types::Document {
    serde_json::from_value(json!({
        "id": "old-doc-id",
        "docNumber": "F-0019",
        "contact": "contact-old",
        "contactName": "Old Supplier",
        "date": 1729468800,
        "products": [{
            "name": "Tax preparation",
            "price": 2575.0,
            "units": 1,
            "taxes": ["p_iva_0"],
        }],
        "total": "2575.00",
        "subtotal": "2575.00",
        "status": 0,
        "currency": "eur",
        "currencyChange": "1",
        "desc": "45181"
    }))
    .unwrap()
}

fn sample_pending_recreate(uuid: uuid::Uuid) -> holded_mcp::tools::composite::PendingRecreate {
    holded_mcp::tools::composite::PendingRecreate {
        id: uuid,
        doc_type: "purchase".to_string(),
        document_id: "old-doc-id".to_string(),
        pdf_bytes: sample_pdf_bytes(),
        filename: "recreate-old-doc-id.pdf".to_string(),
        old_document: sample_old_document(),
        created_at: std::time::Instant::now(),
    }
}

fn sample_finish_recreate_params(
    uuid: uuid::Uuid,
) -> holded_mcp::tools::composite::FinishRecreateParams {
    holded_mcp::tools::composite::FinishRecreateParams {
        uuid: uuid.to_string(),
        doc_type: "purchase".to_string(),
        contact_name: "Correct Supplier".to_string(),
        contact_nif: Some("ES12345678".to_string()),
        contact_address: None,
        contact_city: None,
        contact_postal_code: None,
        contact_province: None,
        contact_country: None,
        supplier_invoice_num: Some("INV-001".to_string()),
        date: "2024-10-21".to_string(),
        due_date: None,
        notes: None,
        items: vec![holded_mcp::tools::composite::LineItem {
            description: "Tax preparation".to_string(),
            units: "1".to_string(),
            unit_price: "2575".to_string(),
            vat_percent: None,
            retention_percent: None,
            discount: None,
        }],
        expenses_account: None,
        numbering_series: None,
        currency: "eur".to_string(),
        total: None,
    }
}

/// Mount standard mocks for the finish_recreate pipeline:
/// contacts search, taxes, document creation, verification read-back, PDF attach
async fn mount_finish_recreate_success_mocks(server: &MockServer) {
    // Contact search — existing contact found
    mount_search_contact_existing(
        server,
        json!([{
            "id": "contact123",
            "name": "Correct Supplier",
            "code": "ES12345678",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    // Taxes
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(server)
        .await;

    // Create document
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-doc-id",
            "invoiceNum": "F-0042",
            "status": 1
        })))
        .expect(1)
        .mount(server)
        .await;

    // Verification GET
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/new-doc-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-doc-id",
            "docNumber": "F-0042",
            "contact": "contact123",
            "date": 1729468800,
            "total": "2575.00",
            "products": [{"name": "Tax preparation", "price": 2575.0, "units": 1}]
        })))
        .expect(1)
        .mount(server)
        .await;

    // PDF attach
    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/new-doc-id/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(server)
        .await;
}

// 6.4: Full recreate flow — create + attach + verify + delete old
#[tokio::test]
async fn test_finish_recreate_full_flow() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_recreate_sync(sample_pending_recreate(uuid));

    mount_finish_recreate_success_mocks(&server).await;

    // Delete old document
    Mock::given(method("DELETE"))
        .and(path("/api/invoicing/v1/documents/purchase/old-doc-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Successfully deleted",
            "id": "old-doc-id"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_recreate(sample_finish_recreate_params(uuid))
        .await;

    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(parsed["doc_id"], "new-doc-id");
    assert_eq!(parsed["invoice_num"], "F-0042");
    assert_eq!(parsed["contact_id"], "contact123");
    assert_eq!(parsed["old_document_id"], "old-doc-id");
    assert_eq!(parsed["old_document_deleted"], true);
    assert!(
        !result.contains("error"),
        "should not contain error: {result}"
    );
}

// 6.5: Creation fails → old document NOT deleted
#[tokio::test]
async fn test_finish_recreate_creation_fails_old_not_deleted() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_recreate_sync(sample_pending_recreate(uuid));

    // Contact search
    mount_search_contact_existing(
        &server,
        json!([{
            "id": "contact123",
            "name": "Correct Supplier",
            "code": "ES12345678",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    // Taxes
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Create document — FAILS
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({
            "error": "Internal server error"
        })))
        .expect(1)
        .mount(&server)
        .await;

    // DELETE should NOT be called — no mock for it (wiremock will fail if called)

    let result = mcp
        .finish_recreate(sample_finish_recreate_params(uuid))
        .await;

    assert!(
        result.contains("error"),
        "should return error: {result}"
    );
    assert!(
        result.contains("Failed to create document"),
        "error should mention creation failure: {result}"
    );
}

// 6.6: Verification fails → old document NOT deleted, error includes new doc ID
#[tokio::test]
async fn test_finish_recreate_verification_fails_old_not_deleted() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_recreate_sync(sample_pending_recreate(uuid));

    // Contact search
    mount_search_contact_existing(
        &server,
        json!([{
            "id": "contact123",
            "name": "Correct Supplier",
            "code": "ES12345678",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    // Taxes
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Create succeeds
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-doc-id",
            "invoiceNum": "F-0042",
            "status": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET — returns EMPTY items (verification failure)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/new-doc-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-doc-id",
            "docNumber": "F-0042",
            "contact": "contact123",
            "date": 1729468800,
            "total": "0",
            "products": []
        })))
        .expect(1)
        .mount(&server)
        .await;

    // DELETE should NOT be called

    let result = mcp
        .finish_recreate(sample_finish_recreate_params(uuid))
        .await;

    assert!(
        result.contains("error"),
        "should return error: {result}"
    );
    assert!(
        result.contains("VERIFICATION FAILED"),
        "error should mention verification: {result}"
    );
    assert!(
        result.contains("new-doc-id"),
        "error should include new doc ID: {result}"
    );
}

// 6.7: Delete fails after successful creation → old_document_deleted: false + warning
#[tokio::test]
async fn test_finish_recreate_delete_fails_returns_success_with_warning() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_recreate_sync(sample_pending_recreate(uuid));

    mount_finish_recreate_success_mocks(&server).await;

    // Delete FAILS
    Mock::given(method("DELETE"))
        .and(path("/api/invoicing/v1/documents/purchase/old-doc-id"))
        .respond_with(ResponseTemplate::new(500).set_body_json(json!({
            "error": "Server error"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let result = mcp
        .finish_recreate(sample_finish_recreate_params(uuid))
        .await;

    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    // Overall result is success (new doc created)
    assert_eq!(parsed["doc_id"], "new-doc-id");
    assert_eq!(parsed["old_document_id"], "old-doc-id");
    assert_eq!(parsed["old_document_deleted"], false);
    // Warning about failed deletion
    let warnings = parsed["warnings"].as_array().unwrap();
    assert!(
        warnings.iter().any(|w| w.as_str().unwrap().contains("failed to delete")),
        "should have warning about delete failure: {:?}",
        warnings
    );
}

// 6.8: doc_type mismatch between begin and finish → error
#[tokio::test]
async fn test_finish_recreate_doc_type_mismatch() {
    let server = mock_server().await;
    let client = client_for_server(&server);
    let mcp = HoldedMcp::new(client, None);

    let uuid = uuid::Uuid::new_v4();
    // Session was created with "purchase"
    mcp.insert_pending_recreate_sync(sample_pending_recreate(uuid));

    // But finish_recreate uses "purchaserefund"
    let mut params = sample_finish_recreate_params(uuid);
    params.doc_type = "purchaserefund".to_string();

    let result = mcp.finish_recreate(params).await;

    assert!(
        result.contains("error"),
        "should return error: {result}"
    );
    assert!(
        result.contains("doc_type mismatch"),
        "error should mention mismatch: {result}"
    );
}

// Bug fix: currency-converted totals should tolerate Holded's truncated currencyChange.
// Holded truncates currencyChange to ~2 decimal places (e.g., 1.0816... → "1.08"),
// causing round-trip conversion drift proportional to the total. A $2575 USD invoice
// stored as €2380.59 with currencyChange "1.08" reconverts to $2571.04 — a $3.96 gap
// that the old fixed 0.5 tolerance rejected. The new 0.5% tolerance (= $12.88) accepts it.
#[tokio::test]
async fn test_finish_recreate_currency_tolerance_accepts_holded_rounding() {
    use holded_mcp::exchange::{Currency, ExchangeRateClient, ForexCache, Quotes};
    use holded_mcp::date::IsoDate;
    use holded_mcp::exchange::ExchangeError;

    // In-memory cache pre-loaded with the USD→EUR rate for 2024-10-21
    struct PreloadedCache;

    #[async_trait::async_trait]
    impl ForexCache for PreloadedCache {
        async fn get(&self, _date: IsoDate) -> Result<Option<Quotes>, ExchangeError> {
            let mut q = Quotes::new();
            // 1 USD = 0.924503 EUR
            q.insert(Currency::EUR, 0.924503);
            Ok(Some(q))
        }
        async fn put(&self, _date: IsoDate, _quotes: &Quotes) -> Result<(), ExchangeError> {
            Ok(())
        }
    }

    let server = mock_server().await;
    let client = client_for_server(&server);
    let exchange = ExchangeRateClient::new("fake-key".to_string(), Box::new(PreloadedCache));
    let mcp = HoldedMcp::new(client, Some(exchange));

    let uuid = uuid::Uuid::new_v4();
    mcp.insert_pending_recreate_sync(sample_pending_recreate(uuid));

    // Contact search
    mount_search_contact_existing(
        &server,
        json!([{
            "id": "contact123",
            "name": "Correct Supplier",
            "code": "ES12345678",
            "type": "supplier"
        }]),
        1,
    )
    .await;

    // Taxes
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/taxes"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!([])))
        .expect(1)
        .mount(&server)
        .await;

    // Create document
    Mock::given(method("POST"))
        .and(path("/api/invoicing/v1/documents/purchase"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-doc-id",
            "invoiceNum": "F-0042",
            "status": 1
        })))
        .expect(1)
        .mount(&server)
        .await;

    // Verification GET — Holded stores EUR total and TRUNCATED currencyChange
    // Real rate ≈ 1.0816622..., Holded truncates to "1.08"
    // Stored EUR total: 2575 * 0.924503 ≈ 2380.59
    // Round-trip: 2380.59 * 1.08 = 2571.0372 (diff from 2575 = 3.9628)
    Mock::given(method("GET"))
        .and(path("/api/invoicing/v1/documents/purchase/new-doc-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "id": "new-doc-id",
            "docNumber": "F-0042",
            "contact": "contact123",
            "date": 1729468800,
            "total": "2380.59",
            "currency": "USD",
            "currencyChange": "1.08",
            "products": [{"name": "Tax preparation", "price": 2380.59, "units": 1}]
        })))
        .expect(1)
        .mount(&server)
        .await;

    // PDF attach
    Mock::given(method("POST"))
        .and(path_regex(
            r"/api/invoicing/v1/documents/purchase/new-doc-id/attach",
        ))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({"success": true})))
        .expect(1)
        .mount(&server)
        .await;

    // Delete old document
    Mock::given(method("DELETE"))
        .and(path("/api/invoicing/v1/documents/purchase/old-doc-id"))
        .respond_with(ResponseTemplate::new(200).set_body_json(json!({
            "status": 1,
            "info": "Successfully deleted",
            "id": "old-doc-id"
        })))
        .expect(1)
        .mount(&server)
        .await;

    let mut params = sample_finish_recreate_params(uuid);
    params.currency = "usd".to_string();
    params.total = Some("2575".to_string());

    let result = mcp.finish_recreate(params).await;

    let parsed: serde_json::Value = serde_json::from_str(&result).unwrap();
    assert_eq!(parsed["doc_id"], "new-doc-id", "result: {result}");
    assert_eq!(parsed["old_document_deleted"], true, "result: {result}");
    assert!(
        !result.contains("VERIFICATION FAILED"),
        "should not fail verification with ~0.15% currency rounding drift: {result}"
    );
}
