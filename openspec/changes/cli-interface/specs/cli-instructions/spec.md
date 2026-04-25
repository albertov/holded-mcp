## ADDED Requirements

### Requirement: List available prompts
The `instructions` subcommand with no name argument SHALL list all available MCP prompts as a compact JSON array.

#### Scenario: List prompts
- **WHEN** the user runs `holded-mcp instructions`
- **THEN** the output SHALL be a compact JSON array of prompt objects, each with `"name"` and `"description"` fields, and the exit code SHALL be 0

#### Scenario: List format
- **WHEN** the user runs `holded-mcp instructions`
- **THEN** the output SHALL include all prompts registered in the MCP server's `list_prompts` (currently: `process_invoice`, `invoice_loop`, `review_loop`)

### Requirement: Render prompt by name
The `instructions` subcommand with a name argument SHALL resolve and render the prompt text, printing the result to stdout.

#### Scenario: Render prompt without arguments
- **WHEN** the user runs `holded-mcp instructions process-invoice`
- **THEN** the output SHALL be the rendered prompt text for `process_invoice` as a compact JSON object with `"description"` and `"text"` fields

#### Scenario: Render prompt with arguments
- **WHEN** the user runs `holded-mcp instructions review-loop --params '{"date_from":"2026-01-01","date_to":"2026-03-31"}'`
- **THEN** the prompt text SHALL have `${DATE_FROM}` replaced with `2026-01-01` and `${DATE_TO}` replaced with `2026-03-31`
- **AND** the output SHALL be a compact JSON object with the interpolated text

#### Scenario: Prompt with optional arguments
- **WHEN** the user runs `holded-mcp instructions review-loop --params '{"date_from":"2026-01-01","date_to":"2026-03-31","output_file":"/tmp/report.md"}'`
- **THEN** the prompt SHALL render in non-interactive mode with the output file path interpolated

### Requirement: Name normalization
The prompt name SHALL accept either hyphens or underscores. The system SHALL normalize hyphens to underscores before looking up the prompt.

#### Scenario: Hyphenated name
- **WHEN** the user runs `holded-mcp instructions process-invoice`
- **THEN** the system SHALL look up the prompt named `process_invoice`

#### Scenario: Underscored name
- **WHEN** the user runs `holded-mcp instructions process_invoice`
- **THEN** the system SHALL look up the prompt named `process_invoice`

### Requirement: Error on unknown prompt
When the user requests a prompt name that does not exist, the system SHALL return an error.

#### Scenario: Unknown prompt name
- **WHEN** the user runs `holded-mcp instructions nonexistent-prompt`
- **THEN** the output SHALL be `{"error": "Unknown prompt: nonexistent_prompt"}` and the exit code SHALL be 1

### Requirement: Error on missing required arguments
When a prompt requires arguments that are not provided, the system SHALL return an error.

#### Scenario: Missing required argument
- **WHEN** the user runs `holded-mcp instructions invoice-loop` without `--params`
- **THEN** the output SHALL be `{"error": "..."}` where the message includes the name of the missing argument (`invoice_dir`), and the exit code SHALL be 1
