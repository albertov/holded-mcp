## ADDED Requirements

### Requirement: Parameterless tools emit valid inputSchema with properties key
All MCP tools, including those with no parameters, SHALL emit an `inputSchema` that includes a `"properties"` key. This ensures compatibility with strict MCP clients (e.g. Pi, OpenAI Agents SDK) that validate `"properties"` is present on `type: "object"` schemas.

#### Scenario: Parameterless tool schema includes properties
- **WHEN** the MCP server responds to `tools/list`
- **THEN** every tool's `inputSchema` with `"type": "object"` SHALL contain a `"properties"` key (even if the value is `{}`)

#### Scenario: Pi client connects without schema error
- **WHEN** a strict MCP client (e.g. Pi) connects to the server and calls `tools/list`
- **THEN** all tool schemas SHALL be accepted without `"object schema missing properties"` errors
