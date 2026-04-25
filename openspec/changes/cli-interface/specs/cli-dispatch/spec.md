## ADDED Requirements

### Requirement: Binary mode selection
The binary SHALL operate in two modes: MCP server mode (when `--mcp` flag is present) and CLI mode (when a subcommand is present). When neither `--mcp` nor a subcommand is provided, the binary SHALL print help text and exit with code 0.

#### Scenario: MCP server mode
- **WHEN** the binary is invoked with `--mcp`
- **THEN** it SHALL start the MCP server on stdio, behaving identically to the current implementation

#### Scenario: CLI mode with subcommand
- **WHEN** the binary is invoked with a subcommand (e.g., `list-contacts`)
- **THEN** it SHALL execute the corresponding tool and print the result as compact JSON to stdout

#### Scenario: No flags and no subcommand
- **WHEN** the binary is invoked with no arguments
- **THEN** it SHALL print help text describing available subcommands and exit with code 0

#### Scenario: --mcp with subcommand
- **WHEN** the binary is invoked with both `--mcp` and a subcommand
- **THEN** `--mcp` SHALL take precedence and the binary SHALL start in MCP server mode

### Requirement: One subcommand per MCP tool
Every MCP tool registered in `list_tools` SHALL have a corresponding CLI subcommand. The subcommand name SHALL be the tool name in kebab-case (e.g., `list_contacts` → `list-contacts`). No MCP tools SHALL be omitted from the CLI.

#### Scenario: Tool names map to subcommands
- **WHEN** the MCP server registers a tool named `begin_invoice_upload`
- **THEN** a CLI subcommand `begin-invoice-upload` SHALL exist

#### Scenario: All tools accessible
- **WHEN** the user runs `holded-mcp --help`
- **THEN** all MCP tool names SHALL appear as available subcommands

### Requirement: Parameter passing via --params
Tool parameters SHALL be passed as a single `--params '{...}'` flag containing a JSON object. The JSON schema SHALL be identical to the MCP tool's parameter schema (camelCase field names, same types, same defaults).

#### Scenario: Tool with struct params
- **WHEN** the user runs `holded-mcp list-contacts --params '{"limit": 5, "offset": 10}'`
- **THEN** the JSON SHALL be deserialized into `ListContactsParams` and the tool SHALL execute with those values

#### Scenario: Tool with no params
- **WHEN** the user runs `holded-mcp list-taxes` with no `--params` flag
- **THEN** the tool SHALL execute with default/empty parameters

#### Scenario: Tool with bare string param
- **WHEN** the user runs `holded-mcp render-pdf --params '{"pdf_path": "/tmp/invoice.pdf"}'`
- **THEN** the `pdf_path` value SHALL be extracted and passed to the tool

#### Scenario: Invalid JSON in --params
- **WHEN** the user provides malformed JSON in `--params`
- **THEN** the binary SHALL print `{"error": "..."}` to stdout and exit with code 1

#### Scenario: Missing required field in --params
- **WHEN** the JSON in `--params` omits a required field
- **THEN** the binary SHALL print `{"error": "..."}` describing the missing field and exit with code 1

### Requirement: Compact JSON output
All CLI tool output SHALL be compact (single-line, no indentation) JSON to stdout. There SHALL be no `--json` flag — output is always JSON. Startup errors (missing API key, invalid arguments) go to stderr and are not JSON-formatted.

#### Scenario: Successful tool output
- **WHEN** a tool returns successfully
- **THEN** the output SHALL be a single line of compact JSON to stdout and the exit code SHALL be 0

#### Scenario: Tool error output
- **WHEN** a tool returns a business-logic error (e.g., document not found, invalid parameters)
- **THEN** the output SHALL be `{"error": "<message>"}` as compact JSON to stdout and the exit code SHALL be 1

#### Scenario: Startup error output
- **WHEN** the binary cannot start due to a configuration error (e.g., missing API key, malformed `--params` JSON)
- **THEN** a human-readable error message SHALL be printed to stderr and the exit code SHALL be 1
- **AND** no JSON SHALL be printed to stdout

### Requirement: Image output as temp PNG files
When a standalone tool (not begin/finish — those are owned by cli-session-persistence) returns image content, the CLI SHALL create a fresh temp directory per invocation, write each PNG image there, and merge the file paths into the tool's JSON output.

#### Scenario: render-pdf writes PNGs to temp directory
- **WHEN** `holded-mcp render-pdf --params '{"pdf_path": "/tmp/invoice.pdf"}'` renders a 3-page PDF
- **THEN** a new temp directory SHALL be created (e.g., `/tmp/holded-mcp-XXXXXX/`)
- **AND** the output JSON SHALL be the tool's text metadata with an added `"images"` array containing 3 absolute paths to PNG files (e.g., `page-1.png`, `page-2.png`, `page-3.png`) in that temp directory
- **AND** the PNG files SHALL exist on disk

#### Scenario: get-document with includePdf writes PNGs
- **WHEN** `holded-mcp get-document --params '{"docType":"purchase","documentId":"abc","includePdf":true}'` fetches a document with a 2-page PDF
- **THEN** the output JSON SHALL be the document data object with an added `"images"` array containing 2 absolute PNG file paths

#### Scenario: get-document without includePdf returns no images
- **WHEN** `holded-mcp get-document --params '{"docType":"purchase","documentId":"abc"}'` fetches a document without `includePdf`
- **THEN** the output JSON SHALL contain document data with no `"images"` field

### Requirement: Tracing to stderr only
All tracing/logging output SHALL go to stderr, never stdout. Stdout is reserved exclusively for tool output JSON.

#### Scenario: Logs do not pollute stdout
- **WHEN** any CLI subcommand executes
- **THEN** tracing output (info, warn, error) SHALL appear on stderr only
- **AND** stdout SHALL contain only the tool's JSON result

### Requirement: API key from environment or flag
The `--api-key` flag and `HOLDED_API_KEY` environment variable SHALL work identically in both MCP and CLI modes.

#### Scenario: Missing API key
- **WHEN** the binary is invoked in CLI mode without `HOLDED_API_KEY` set and without `--api-key`
- **THEN** it SHALL print a human-readable error message to stderr and exit with code 1 (this is a startup error, not a tool error — see "Compact JSON output" requirement)
