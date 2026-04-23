## ADDED Requirements

**Output convention:** All MCP tool output fields SHALL use snake_case. Holded API camelCase fields SHALL be mapped to snake_case in tool responses.

**Pagination note:** The Holded API documentation does not explicitly document the `page` query parameter for all list endpoints, but the daily ledger docs confirm `page` with 500 items per page. The implementer MUST verify pagination behavior against the live Holded API for contacts and documents endpoints early in development. If `page` is not supported, fallback to fetching all results in a single call.

### Requirement: List contacts
The system SHALL provide a `list_contacts` tool that returns contacts from Holded with optional pagination.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `page` | Integer | No | `page` query parameter (1-indexed, 500 items per page) |

#### Scenario: List first page of contacts
- **WHEN** the agent calls `list_contacts` with no arguments
- **THEN** the server SHALL return the first page (up to 500) of contacts with id, name, code (NIF), type, and email

#### Scenario: List with pagination
- **WHEN** the agent calls `list_contacts` with `page: 2`
- **THEN** the server SHALL return page 2 of contacts

### Requirement: Get contact
The system SHALL provide a `get_contact` tool that returns full details of a single contact.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `contact_id` | String | Yes | URL path parameter (`/contacts/{contactId}`) |

#### Scenario: Valid contact ID
- **WHEN** the agent calls `get_contact` with a valid contact ID
- **THEN** the server SHALL return the full contact record including billing address, defaults, tags, and custom fields

#### Scenario: Invalid contact ID
- **WHEN** the agent calls `get_contact` with a non-existent contact ID
- **THEN** the server SHALL return an error with the Holded API response

### Requirement: Create contact
The system SHALL provide a `create_contact` tool that creates a new contact in Holded with the provided details.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `name` | String | Yes | `name` |
| `nif` | String | No | `code` |
| `type` | String | Yes | `type` — one of: `"supplier"`, `"client"`, `"debtor"`, `"creditor"`, `"lead"` |
| `email` | String | No | `email` |
| `phone` | String | No | `phone` |
| `address` | String | No | `billAddress.address` |
| `city` | String | No | `billAddress.city` |
| `postal_code` | String | No | `billAddress.postalCode` |
| `province` | String | No | `billAddress.province` |
| `country` | String | No | `billAddress.country` |
| `tax_operation` | String | No | `taxOperation` — one of: `"general"`, `"intra"`, `"impexp"`, `"nosujeto"`, `"receq"`, `"exento"` |
| `default_expenses_account_name` | String | No | `defaults.expensesAccountName` |
| `default_purchases_tax` | Integer | No | `defaults.purchasesTax` |
| `default_currency` | String | No | `defaults.currency` (ISO lowercase, e.g., `"eur"`) |

#### Scenario: Create supplier contact
- **WHEN** the agent calls `create_contact` with name, NIF, type "supplier", and billing address
- **THEN** the server SHALL create the contact via `POST /contacts`
- **AND** the server SHALL invalidate the contacts cache
- **AND** the server SHALL return `{ "id": "...", "status": 1, "info": "Created" }`

#### Scenario: Create client contact
- **WHEN** the agent calls `create_contact` with type "client"
- **THEN** the server SHALL create a client contact with the provided details

### Requirement: List taxes
The system SHALL provide a `list_taxes` tool that returns all configured tax definitions.

#### Scenario: List all taxes
- **WHEN** the agent calls `list_taxes`
- **THEN** the server SHALL return all taxes with:
  - `key`: tax identifier (e.g., `"s_iva_21"`, `"p_ret_15"`)
  - `name`: display name (e.g., `"IVA 21%"`)
  - `amount`: the percentage value as string (Holded API field `amount`, e.g., `"21"`)
  - `scope`: `"sales"` or `"purchases"`
  - `group`: tax group (e.g., `"iva"`, `"retention"`)
  - `type`: `"percentage"`
- **AND** the response SHALL use cached data when available

### Requirement: List expenses accounts
The system SHALL provide a `list_expenses_accounts` tool.

#### Scenario: List all expenses accounts
- **WHEN** the agent calls `list_expenses_accounts`
- **THEN** the server SHALL return all expenses accounts with:
  - `id`: Holded ObjectId string
  - `name`: account name
  - `description`: account description (Holded API field: `desc`)
  - `account_number`: integer account number (Holded API field: `accNum`)

### Requirement: Create expenses account
The system SHALL provide a `create_expenses_account` tool.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `name` | String | Yes | `name` |
| `description` | String | Yes | `desc` |
| `account_number` | Integer | Yes | `accountNum` |

#### Scenario: Create new expenses account
- **WHEN** the agent calls `create_expenses_account` with name, description, and account_number
- **THEN** the server SHALL create the account via `POST /expensesaccounts` with fields `name`, `desc`, `accountNum`
- **AND** the server SHALL invalidate the expenses accounts cache
- **AND** the server SHALL return `{ "id": "...", "status": 1, "info": "Created" }`

### Requirement: List documents
The system SHALL provide a `list_documents` tool that returns documents of a given type with optional filters.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `doc_type` | String | Yes | URL path parameter (`/documents/{docType}`) — one of: `"invoice"`, `"purchase"`, `"creditnote"`, `"receiptnote"`, `"salesreceipt"`, `"salesorder"`, `"proform"`, `"waybill"`, `"estimate"`, `"purchaseorder"`, `"purchaserefund"`. NOTE: `"receiptnote"` appears in Holded's docs overview but not in the API path parameter docs — verify against live API. |
| `date_from` | String | No | `starttmp` query parameter (converted from ISO 8601 to Unix timestamp at midnight UTC) |
| `date_to` | String | No | `endtmp` query parameter (converted from ISO 8601 to Unix timestamp at midnight UTC) |
| `paid` | String | No | `paid` query parameter — `"unpaid"` → `0`, `"paid"` → `1`, `"partial"` → `2` |
| `contact_id` | String | No | `contactid` query parameter |
| `page` | Integer | No | `page` query parameter (1-indexed, 500 items per page) |

**Response field mapping:**
| MCP output field | Holded API field | Notes |
|-----------------|-----------------|-------|
| `id` | `id` | Document ObjectId |
| `contact_name` | `contactName` | |
| `date` | `date` | Convert from Unix timestamp to ISO 8601 |
| `due_date` | `dueDate` | Convert from Unix timestamp to ISO 8601 |
| `total` | `total` | |
| `subtotal` | `subtotal` | |
| `doc_number` | `docNumber` | Holded-assigned display number |
| `currency` | `currency` | |
| `paid_status` | Derived | `paymentsTotal >= total` → `"paid"`, `paymentsTotal > 0` → `"partial"`, else `"unpaid"` |

#### Scenario: List purchase invoices
- **WHEN** the agent calls `list_documents` with `doc_type: "purchase"`
- **THEN** the server SHALL return purchase invoices with the fields described in the response field mapping table above

#### Scenario: Filter by date range
- **WHEN** the agent provides `date_from` and/or `date_to` (ISO 8601 strings)
- **THEN** the server SHALL convert to Unix timestamps (midnight UTC, 00:00:00Z) and pass as `starttmp`/`endtmp` query parameters

#### Scenario: Filter by payment status
- **WHEN** the agent provides a `paid` filter
- **THEN** the server SHALL map the value to the Holded `paid` query parameter as follows:
  - `"unpaid"` → `0`
  - `"paid"` → `1`
  - `"partial"` → `2`

#### Scenario: Filter by contact
- **WHEN** the agent provides `contact_id`
- **THEN** the server SHALL pass it as the `contactid` query parameter

### Requirement: Get document
The system SHALL provide a `get_document` tool that returns the full detail of a single document.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `doc_type` | String | Yes | URL path parameter (`/documents/{docType}/{documentId}`) |
| `document_id` | String | Yes | URL path parameter |

#### Scenario: Valid document
- **WHEN** the agent calls `get_document` with doc_type and document_id
- **THEN** the server SHALL return the full document including line items, totals, payment status, and custom fields

### Requirement: List numbering series
The system SHALL provide a `list_numbering_series` tool that returns configured numbering series for a given document type. Numbering series control tax-compliant sequential invoice numbering in Holded.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `doc_type` | String | Yes | URL path parameter (`/numberingseries/{type}`) — known types: `"invoice"`, `"salesOrder"`. `"purchase"` is assumed but unverified. |

**Response field mapping:**
| MCP output field | Holded API field | Notes |
|-----------------|-----------------|-------|
| `id` | `id` | Series ObjectId |
| `name` | `name` | Display name |
| `format` | `format` | Pattern string, e.g. `"F26%%%%" ` |
| `last_used` | `last` | Last used number in series |
| `type` | `type` | |

#### Scenario: List numbering series for invoices
- **WHEN** the agent calls `list_numbering_series` with `doc_type: "invoice"`
- **THEN** the server SHALL call `GET /numberingseries/invoice` and return all series with the fields described in the response field mapping table above

#### Scenario: List numbering series for purchases
- **WHEN** the agent calls `list_numbering_series` with `doc_type: "purchase"`
- **THEN** the server SHALL call `GET /numberingseries/purchase` and return all numbering series configured for purchase documents
- **NOTE**: The valid `{type}` values for this endpoint need verification against the live API. Known types from docs: `"invoice"`, `"salesOrder"`. `"purchase"` is assumed but unverified.

### Requirement: List treasuries
The system SHALL provide a `list_treasuries` tool that returns bank/treasury accounts. This tool takes no parameters.

**Response field mapping:**
| MCP output field | Holded API field | Notes |
|-----------------|-----------------|-------|
| `id` | `id` | Treasury ObjectId |
| `name` | `name` | Display name |
| `type` | `type` | |
| `balance` | `balance` | |
| `account_number` | `accountNumber` | |
| `iban` | `iban` | |
| `swift` | `swift` | SWIFT/BIC code |
| `bank` | `bank` | Bank entity name |
| `bank_name` | `bankname` | Bank display name |

#### Scenario: List all treasuries
- **WHEN** the agent calls `list_treasuries`
- **THEN** the server SHALL return all treasury accounts with the fields described in the response field mapping table above

### Requirement: Pay document
The system SHALL provide a `pay_document` tool that records a payment against a document.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `doc_type` | String | Yes | URL path parameter |
| `document_id` | String | Yes | URL path parameter |
| `date` | String | Yes | `date` (converted from ISO 8601 to Unix timestamp at midnight UTC) |
| `amount` | String | Yes | `amount` — decimal string with dot separator, e.g. `"1234.56"`. See Design D15. |
| `treasury_id` | String | No | `treasury` (NOTE: Holded API field is `treasury`, not `treasury_id`) |
| `description` | String | No | `desc` |

#### Scenario: Full payment
- **WHEN** the agent calls `pay_document` with doc_type, document_id, date, amount, and optionally treasury_id
- **THEN** the server SHALL record the payment via `POST /documents/{docType}/{documentId}/pay` with body `{ date: <timestamp>, amount, treasury: <treasury_id>, desc: <description> }`
- **AND** the server SHALL return the Holded API response mapped to snake_case. NOTE: The exact response fields from the Holded pay endpoint should be verified against the live API; the response likely includes a status code and potentially a payment/transaction ID.

#### Scenario: Partial payment
- **WHEN** the agent provides an amount less than the document total
- **THEN** the server SHALL record the partial payment
- **AND** the document's payment status SHALL reflect "partially paid"

### Requirement: Send document
The system SHALL provide a `send_document` tool that sends a document by email. This is also used as an escape hatch when `finish_invoice_upload`'s email send fails or the agent needs to resend.

**Parameters:**
| Name | Type | Required | Holded API field |
|------|------|----------|-----------------|
| `doc_type` | String | Yes | URL path parameter |
| `document_id` | String | Yes | URL path parameter |
| `emails` | String | Yes | `emails` (comma-separated) |
| `subject` | String | No | `subject` (min 10 chars). If omitted, not sent to Holded — Holded uses its own default. |
| `message` | String | No | `message` (min 20 chars). If omitted, not sent to Holded — Holded uses its own default. |

#### Scenario: Send document by email with subject and message
- **WHEN** the agent calls `send_document` with doc_type, document_id, emails, subject, and message
- **THEN** the server SHALL validate minimum lengths (subject ≥ 10 chars, message ≥ 20 chars)
- **AND** the server SHALL call `POST /documents/{docType}/{documentId}/send` with the provided values
- **AND** the server SHALL return `{ "status": 1, "info": "Document sent" }`

#### Scenario: Send document by email without subject or message
- **WHEN** the agent calls `send_document` with doc_type, document_id, and emails only (no subject or message)
- **THEN** the server SHALL call the Holded send endpoint with only `emails` in the body
- **AND** Holded SHALL use its own default email template
- **AND** the server SHALL return `{ "status": 1, "info": "Document sent" }`

### Requirement: Decimal-precise calculator
The system SHALL provide a `calculate` tool that evaluates arithmetic expressions using exact decimal math (not floating point). This tool exists because LLMs cannot be trusted with financial arithmetic. Uses `rust_decimal` for 128-bit decimal precision.

**Implementation note:** Per Design D9, this tool SHALL be registered on a separate `utility_tools` router (not `escape_hatch_tools`) to maintain clean domain separation, even though it is specified in this file alongside the other non-composite tools.

**Parameters:**
| Name | Type | Required | Description |
|------|------|----------|-------------|
| `expression` | String | Yes | Infix arithmetic expression (e.g., `"100.50 * 3"`, `"(250 + 175.50) * 1.21"`). Supports `+`, `-`, `*`, `/`, and parentheses. |
| `round_to` | Integer | No | Number of decimal places to round the result to. Without this, returns at `rust_decimal` native precision (up to 28 significant digits). |

#### Scenario: Simple arithmetic
- **WHEN** the agent calls `calculate` with expression `"100.50 * 3"`
- **THEN** the server SHALL return `"301.50"` (exact decimal, not `301.49999...`)

#### Scenario: Percentage calculation
- **WHEN** the agent calls `calculate` with expression `"1500 * 0.21"`
- **THEN** the server SHALL return `"315.00"`

#### Scenario: Complex expression
- **WHEN** the agent calls `calculate` with expression `"(250.00 + 175.50) * 1.21 - 50"`
- **THEN** the server SHALL return the exact decimal result `"464.855"`

#### Scenario: Division with rounding
- **WHEN** the agent calls `calculate` with expression `"100 / 3"` and an optional `round_to` parameter (default: no rounding)
- **THEN** with `round_to: 2`, the server SHALL return `"33.33"`
- **AND** without rounding, the server SHALL return the result at `rust_decimal`'s native precision (up to 28 significant digits)

#### Scenario: Invalid expression
- **WHEN** the agent calls `calculate` with an unparseable expression
- **THEN** the server SHALL return an error describing the parse failure
