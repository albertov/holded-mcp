## ADDED Requirements

### Requirement: Delete document
The client SHALL provide a `delete_document` method that deletes a document via the Holded API. This method is used internally by `finish_recreate` and SHALL NOT be exposed as a standalone MCP tool.

**Endpoint:** `DELETE /api/invoicing/v1/documents/{docType}/{documentId}`

**Parameters:**
| Name | Type | Description |
|------|------|-------------|
| `doc_type` | &str | Document type (e.g., `"purchase"`, `"purchaserefund"`) |
| `document_id` | &str | Holded document ID |

**Returns:** `DeleteResponse { status: i64, info: String, id: String }`

#### Scenario: Successful deletion
- **WHEN** `delete_document` is called with a valid doc_type and document_id for an existing document
- **THEN** the client SHALL send `DELETE /documents/{docType}/{documentId}` to the Holded invoicing API
- **AND** the client SHALL return `DeleteResponse { status: 1, info: "Successfully deleted", id: "<document_id>" }`

#### Scenario: Document not found
- **WHEN** `delete_document` is called with a non-existent document_id
- **THEN** the client SHALL return the Holded API error response

#### Scenario: Rate limiting applies
- **WHEN** `delete_document` is called
- **THEN** the request SHALL pass through the same token-bucket rate limiter as all other Holded API calls
