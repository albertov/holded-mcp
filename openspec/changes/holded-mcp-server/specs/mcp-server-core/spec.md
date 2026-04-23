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
The server SHALL declare MCP capabilities for tools only (no resources or prompts) in its `ServerInfo`.

#### Scenario: Client queries server info
- **WHEN** an MCP client connects and requests server capabilities
- **THEN** the server SHALL report that tools are enabled
- **AND** the server SHALL list all registered tools with their JSON Schema parameter definitions

### Requirement: Graceful shutdown
The server SHALL shut down cleanly on SIGTERM or SIGINT, completing any in-flight Holded API calls before exiting.

#### Scenario: Shutdown during tool execution
- **WHEN** the server receives SIGTERM while a tool handler is executing
- **THEN** the server SHALL allow the in-flight handler to complete
- **AND** the server SHALL reject new tool calls
- **AND** the server SHALL exit after all in-flight handlers finish (with a timeout of 30 seconds)
