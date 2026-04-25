## ADDED Requirements

### Requirement: Session directory creation on begin
When a `begin-invoice-upload` or `begin-recreate` CLI command succeeds, the system SHALL create a session directory under `/tmp/holded-mcp-sessions/<uuid>/` containing the session state needed by the corresponding `finish-*` command.

#### Scenario: begin-invoice-upload creates session
- **WHEN** `holded-mcp begin-invoice-upload --params '{"pdf_path": "/tmp/invoice.pdf"}'` succeeds
- **THEN** a directory `/tmp/holded-mcp-sessions/<uuid>/` SHALL be created containing:
  - `meta.json` with `{"uuid": "<uuid>", "filename": "<original_path>", "created_at": <unix_timestamp>}`
  - `source.pdf` with the raw PDF bytes
  - `page-N.png` files for each rendered page
- **AND** the output JSON SHALL include `"uuid"`, `"pages"` count, `"sessionDir"` path, and `"images"` array with PNG file paths

#### Scenario: begin-recreate creates session with old document
- **WHEN** `holded-mcp begin-recreate --params '{"docType":"purchase","documentId":"abc123"}'` succeeds
- **THEN** a directory `/tmp/holded-mcp-sessions/<uuid>/` SHALL be created containing:
  - `meta.json` with `{"uuid": "<uuid>", "filename": "recreate-abc123.pdf", "doc_type": "purchase", "document_id": "abc123", "created_at": <unix_timestamp>}`
  - `source.pdf` with the raw PDF bytes
  - `page-N.png` files for each rendered page
- **AND** the output JSON SHALL include `"uuid"`, `"pages"` count, `"sessionDir"` path, and `"images"` array with PNG file paths

### Requirement: Session retrieval on finish
When a `finish-invoice-upload` or `finish-recreate` CLI command is invoked, the system SHALL read the session state from the temp directory identified by the UUID in `--params`.

#### Scenario: finish-invoice-upload reads session from disk
- **WHEN** `holded-mcp finish-invoice-upload --params '{"uuid": "<uuid>", ...}'` is invoked
- **THEN** the system SHALL read `source.pdf` and `meta.json` from `/tmp/holded-mcp-sessions/<uuid>/`
- **AND** pass the PDF bytes and filename to the invoice creation pipeline

#### Scenario: finish-recreate reads session from disk
- **WHEN** `holded-mcp finish-recreate --params '{"uuid": "<uuid>", "docType": "purchase", ...}'` is invoked
- **THEN** the system SHALL read `source.pdf` and `meta.json` from `/tmp/holded-mcp-sessions/<uuid>/`
- **AND** pass the PDF bytes, filename, original doc_type, and original document_id to the recreate pipeline
- **AND** validate that the `docType` in `--params` matches the `doc_type` stored in `meta.json`

#### Scenario: finish-recreate with doc_type mismatch
- **WHEN** `finish-recreate` is invoked with a `docType` that differs from the `doc_type` in the session's `meta.json`
- **THEN** the output SHALL be `{"error": "doc_type mismatch: begin_recreate used '<stored>' but finish_recreate received '<provided>'. Use the same doc_type for both calls."}` and the exit code SHALL be 1

#### Scenario: finish with expired or missing session
- **WHEN** `finish-invoice-upload` or `finish-recreate` is invoked with a UUID whose session directory does not exist
- **THEN** the output SHALL include `{"error": "..."}` with a message that includes the UUID and indicates the session was not found, and the exit code SHALL be 1

### Requirement: Session cleanup on success
When a `finish-*` command completes successfully, the system SHALL delete the session directory.

#### Scenario: Successful finish-invoice-upload removes session
- **WHEN** `finish-invoice-upload` completes successfully (document created)
- **THEN** the directory `/tmp/holded-mcp-sessions/<uuid>/` SHALL be deleted

#### Scenario: Successful finish-recreate removes session
- **WHEN** `finish-recreate` completes successfully (new document created, old document deleted or deletion attempted)
- **THEN** the directory `/tmp/holded-mcp-sessions/<uuid>/` SHALL be deleted

#### Scenario: Failed finish preserves session for retry
- **WHEN** `finish-invoice-upload` or `finish-recreate` fails (e.g., API error during document creation)
- **THEN** the session directory SHALL NOT be deleted (allowing retry with the same UUID)

### Requirement: Opportunistic stale session cleanup
Each `begin-*` CLI invocation SHALL scan `/tmp/holded-mcp-sessions/` and remove any session directories older than 1800 seconds (30 minutes), based on the `created_at` timestamp in `meta.json`.

#### Scenario: Stale sessions cleaned up
- **WHEN** `begin-invoice-upload` is invoked and `/tmp/holded-mcp-sessions/` contains a session directory with `created_at` older than 1800 seconds
- **THEN** the stale directory SHALL be removed before the new session is created

#### Scenario: Fresh sessions preserved
- **WHEN** `begin-invoice-upload` is invoked and existing session directories have `created_at` within 1800 seconds
- **THEN** those directories SHALL NOT be removed

#### Scenario: Cleanup failure is non-fatal
- **WHEN** stale session cleanup encounters a filesystem error (e.g., permission denied)
- **THEN** the error SHALL be logged to stderr via tracing and the `begin-*` command SHALL proceed normally

### Requirement: MCP mode uses in-memory sessions unchanged
When running in MCP server mode (`--mcp`), session state SHALL continue to use the existing in-memory `Arc<Mutex<HashMap>>` mechanism. Temp directory persistence is CLI-mode only.

#### Scenario: MCP mode does not write to temp directory
- **WHEN** `begin_invoice_upload` is called via MCP protocol
- **THEN** no files SHALL be created in `/tmp/holded-mcp-sessions/`
- **AND** session state SHALL be stored in the in-memory HashMap as before
