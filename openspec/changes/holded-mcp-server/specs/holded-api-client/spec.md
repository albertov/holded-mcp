## ADDED Requirements

### Requirement: Typed HTTP client for Holded REST API
The system SHALL provide a typed HTTP client that handles authentication, request construction, and response deserialization for both Holded API modules: Invoicing (`https://api.holded.com/api/invoicing/v1`) and Accounting (`https://api.holded.com/api/accounting/v1`).

#### Scenario: Authenticated request
- **WHEN** the client makes any request to the Holded API
- **THEN** it SHALL include the API key in the `key` HTTP header
- **AND** it SHALL set `Content-Type: application/json` for request bodies

#### Scenario: Invoicing API routing
- **WHEN** a tool calls a contacts, documents, taxes, expenses accounts, treasury, or payment methods endpoint
- **THEN** the client SHALL route the request to `https://api.holded.com/api/invoicing/v1`

#### Scenario: Accounting API routing
- **WHEN** a tool calls a chart of accounts or daily ledger endpoint
- **THEN** the client SHALL route the request to `https://api.holded.com/api/accounting/v1`

### Requirement: Rate limiting
The client SHALL enforce a token-bucket rate limiter owned by the single server handler instance (stdio = one session). The default rate SHALL be 5 requests per second. The rate SHALL be configurable via the `HOLDED_RATE_LIMIT` environment variable (integer, requests per second).

#### Scenario: Burst within limit
- **WHEN** a composite tool makes 6 sequential API calls within one second and the bucket has sufficient tokens
- **THEN** all calls SHALL proceed without delay

#### Scenario: Rate limit exceeded
- **WHEN** the token bucket is empty
- **THEN** the client SHALL wait until a token is available before sending the request
- **AND** the client SHALL NOT reject the request

#### Scenario: HTTP 429 response
- **WHEN** Holded returns HTTP 429 (Too Many Requests)
- **THEN** the client SHALL retry with exponential backoff (starting at 1 second, max 30 seconds, max 3 retries)
- **AND** the client SHALL log the retry attempt at warn level

### Requirement: Reference data caching
The client SHALL cache responses from reference data endpoints (taxes, expenses accounts, contacts) in memory with a configurable TTL (default 5 minutes, configurable via `HOLDED_CACHE_TTL_SECS`).

#### Scenario: Cache hit
- **WHEN** a tool requests taxes and the cache contains a non-expired entry
- **THEN** the client SHALL return the cached data without making an HTTP request

#### Scenario: Cache miss
- **WHEN** a tool requests taxes and the cache is empty or expired
- **THEN** the client SHALL fetch from the Holded API, cache the response, and return it

#### Scenario: Cache invalidation on mutation
- **WHEN** a mutation operation succeeds (e.g., `create_contact`, `create_expenses_account`)
- **THEN** the client SHALL invalidate the corresponding cache entry immediately
- **AND** subsequent reads SHALL fetch fresh data from the API

### Requirement: Numbering series API support
The client SHALL support the numbering series endpoints for querying and resolving tax-compliant sequential invoice numbers.

#### Scenario: List numbering series by type
- **WHEN** a tool requests numbering series for a document type (e.g., "invoice", "purchase")
- **THEN** the client SHALL call `GET /numberingseries/{type}` and return the list of series with id, name, format, last used number, and type

#### Scenario: Numbering series in document creation
- **WHEN** a document creation request includes a `numSerieId`
- **THEN** the client SHALL include the `numSerieId` field in the POST body to `/documents/{docType}`
- **AND** the response SHALL contain the auto-generated sequential `invoiceNum`

### Requirement: Defensive deserialization
The client SHALL use serde's `#[serde(default)]` on all optional response fields and SHALL NOT fail on unknown fields. If Holded adds new fields to responses, the client SHALL ignore them gracefully.

#### Scenario: Unknown field in response
- **WHEN** Holded returns a JSON response containing a field not in our type definition
- **THEN** the client SHALL deserialize successfully, ignoring the unknown field

#### Scenario: Missing optional field
- **WHEN** Holded returns a JSON response missing an optional field
- **THEN** the client SHALL deserialize with that field set to its default value (None, empty vec, etc.)

### Requirement: Multipart file upload
The client SHALL support multipart/form-data file upload for the document attachment endpoint (`POST /documents/{docType}/{documentId}/attach`).

#### Scenario: PDF attachment
- **WHEN** a tool provides PDF bytes and a document ID
- **THEN** the client SHALL upload the file as `multipart/form-data` with field name `file` and `setMain: true`
- **AND** the client SHALL set the correct MIME type (`application/pdf`)

### Requirement: Pagination support
The client SHALL provide a method to iterate through paginated list endpoints. Each page returns up to 500 items.

#### Scenario: Multi-page contact list
- **WHEN** a tool requests all contacts and there are more than 500
- **THEN** the client SHALL fetch pages sequentially (page=1, page=2, ...) until an empty page is returned
- **AND** the client SHALL concatenate all results into a single collection

### Requirement: Date conversion
The client SHALL convert ISO 8601 date strings (e.g., `"2026-02-12"`) to Unix timestamps for Holded API request bodies, and convert Unix timestamps from Holded responses back to ISO 8601 strings in tool outputs.

#### Scenario: Date in request
- **WHEN** a tool provides a date as `"2026-02-12"`
- **THEN** the client SHALL convert it to a Unix timestamp at midnight UTC (00:00:00Z) for that date
- **NOTE**: Holded may interpret timestamps in CET/CEST. This must be verified against the live API early in development. If Holded expects local time, adjust conversion accordingly.

#### Scenario: Date in response
- **WHEN** Holded returns a date field as Unix timestamp `1739318400`
- **THEN** the tool output SHALL present it as an ISO 8601 date string
