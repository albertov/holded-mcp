## Why

The MCP tools are only accessible through the MCP protocol over stdio, which requires an MCP client (e.g., Claude Desktop, Claude Code). There is no way to call individual tools from a shell, pipe outputs into other commands, or use them from scripts. A CLI interface lets both humans and LLM agents invoke tools directly, inspect results, and compose workflows without MCP protocol overhead.

## What Changes

- **BREAKING**: The binary now defaults to CLI mode; MCP server mode requires `--mcp` flag. Existing MCP client configurations (Claude Desktop, etc.) must add `--mcp` to their command
- New CLI subcommands for all MCP tools, accepting `--params '{...}'` with the same JSON schema the MCP tool expects. Tools with no parameters omit `--params`
- New `instructions` subcommand: bare `instructions` lists available prompts; `instructions <name>` renders prompt text; prompts with arguments use `--params '{"date_from":"..."}'` for interpolation
- All CLI output is compact JSON to stdout (no `--json` flag — output is always JSON). Errors produce `{"error": "..."}` on stdout with exit code 1; success exits 0
- Image-bearing tool results (PDF pages from `render_pdf`, `get_document --includePdf`) write PNGs to a temp directory and include file paths in JSON output
- Stateful begin/finish tool pairs persist session state (PDF bytes, metadata, rendered PNGs) to a temp directory between invocations. Stale sessions are cleaned up opportunistically at invocation time (TTL check)
- Prep refactoring: extract image-returning tool core logic and stateful session lookup from MCP-specific wrappers so both CLI and MCP share the same business logic
- Tracing/logs continue to stderr (unchanged); CLI mode does not start the background cleanup task

## Capabilities

### New Capabilities
- `cli-dispatch`: CLI argument parsing, subcommand routing, `--params` JSON deserialization, output formatting. Handles standalone image-to-tmpfile for non-session tools (`render_pdf`, `get_document` with `includePdf`)
- `cli-session-persistence`: Temp-directory–based session state for begin/finish tool pairs (replaces in-memory HashMap for CLI mode). Owns session-scoped PNGs (rendered pages stored alongside PDF bytes in session dir)
- `cli-instructions`: `instructions` subcommand — list available prompts, render prompt text with argument interpolation

### Modified Capabilities
<!-- No existing specs to modify -->

## Impact

- `src/main.rs`: Significantly rewritten — shared setup extracted, `--mcp` flag gates between MCP server path and CLI dispatch path
- `src/server.rs`: Refactor 4 image-returning tool methods to separate core logic from MCP response formatting; refactor `finish_*_impl` methods to accept session data as parameter; extract prompt resolution from `get_prompt` handler
- `src/cli.rs` (new): CLI dispatch, output formatting, temp-file image handling, session persistence
- `src/lib.rs`: Extract shared setup (HoldedClient, ExchangeRateClient, tracing init); new `ToolOutput` type
- `prompts/` (read-only, unchanged): prompt markdown files continue to be loaded via `include_str!`
- `Cargo.toml`: No new dependencies (clap already present)
- Binary API: `--mcp` flag is new; bare `holded-mcp` without subcommand shows help instead of starting MCP server
