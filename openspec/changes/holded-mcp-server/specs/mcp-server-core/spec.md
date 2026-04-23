## ADDED Requirements

### Requirement: stdio MCP server
The server binary SHALL serve the MCP protocol over stdio (stdin/stdout). It is designed to run as a child process of the MCP client, sharing the same filesystem.

#### Scenario: Server startup
- **WHEN** the binary is started
- **THEN** the server SHALL communicate via stdin/stdout using the MCP JSON-RPC protocol
- **AND** logging SHALL be directed to stderr (not stdout)

### Requirement: API key configuration
The server SHALL read the Holded API key from the `HOLDED_API_KEY` environment variable. The server SHALL refuse to start if this variable is not set or is empty.

#### Scenario: Missing API key
- **WHEN** the server starts without `HOLDED_API_KEY` set
- **THEN** the server SHALL exit with a non-zero status code and a clear error message indicating the missing variable

#### Scenario: Valid API key
- **WHEN** `HOLDED_API_KEY` is set to a non-empty string
- **THEN** the server SHALL start successfully and use this key for all Holded API requests

### Requirement: Server capability declaration
The server SHALL declare MCP capabilities for tools and prompts in its `ServerInfo`.

#### Scenario: Client queries server info
- **WHEN** an MCP client connects and requests server capabilities
- **THEN** the server SHALL report that tools and prompts are enabled
- **AND** the server SHALL list all registered tools with their JSON Schema parameter definitions
- **AND** the server SHALL list all registered prompts

### Requirement: Server-wide instructions — minimal pointer with progressive disclosure
The server SHALL provide a **minimal** `instructions` field on `InitializeResult` that is under 50 tokens. This field is injected into every conversation, so it MUST be kept small. Detailed workflow instructions live in MCP prompts that the agent pulls on demand.

#### Scenario: Instructions at connection time
- **WHEN** an MCP client connects and receives the `InitializeResult`
- **THEN** the `instructions` field SHALL be under 50 tokens
- **AND** the instructions SHALL briefly state what the server does (Holded accounting tools)
- **AND** the instructions SHALL direct the agent to request the `process_invoice` prompt for invoice workflow details
- **AND** the instructions SHALL state the decimal format convention (dot separator) and date format (ISO 8601)
- **AND** the instructions SHALL NOT describe the two-phase upload workflow, tool categories, or detailed usage — those belong in MCP prompts

#### Scenario: Instructions embedded from file
- **WHEN** the server binary is built
- **THEN** the instructions text SHALL be read from `prompts/instructions.md` via `include_str!()`
- **AND** the build SHALL fail if the file is missing

### Requirement: MCP prompts for workflow templates
The server SHALL expose detailed workflow instructions as MCP prompts. Prompt content SHALL live in `.md` files in the `prompts/` directory, embedded into the binary via `include_str!()`.

#### Scenario: Process invoice prompt
- **WHEN** a client requests the `process_invoice` prompt
- **THEN** the server SHALL return the full invoice-processing workflow including: two-phase upload steps, supplier identification rules, NIF extraction via API lookup, data formatting rules, arithmetic verification instructions, edge case handling
- **AND** the prompt content SHALL be read from `prompts/process-invoice.md` via `include_str!()`

#### Scenario: No external skill file needed
- **WHEN** any MCP client connects to the server
- **THEN** the client SHALL have access to all workflow instructions via the server's `instructions` field and `prompts` capability
- **AND** no separate SKILL.md or external configuration file SHALL be required

### Requirement: Graceful shutdown
The server SHALL shut down cleanly on SIGTERM or SIGINT, completing any in-flight Holded API calls before exiting.

#### Scenario: Shutdown during tool execution
- **WHEN** the server receives SIGTERM while a tool handler is executing
- **THEN** the server SHALL allow the in-flight handler to complete
- **AND** the server SHALL reject new tool calls
- **AND** the server SHALL exit after all in-flight handlers finish (with a timeout of 30 seconds)
