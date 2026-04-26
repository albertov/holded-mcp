## Context

We use rmcp 0.1.5 (the Rust MCP SDK) from the original `4t145/rmcp` repo. The project has since moved to `modelcontextprotocol/rust-sdk` and is now at v1.5.0. The immediate motivation is a Pi startup error caused by missing `"properties"` in parameterless tool schemas (fixed in rmcp v0.8.0 via `schema_for_empty_input()`), but we're 14 minor versions behind and should upgrade fully.

## Goals / Non-Goals

**Goals:**
- Upgrade rmcp from 0.1.5 to 1.5.0 in both `[dependencies]` and `[dev-dependencies]`
- Fix the Pi startup error (`holded_list_taxes: object schema missing properties`)
- All existing tests pass after upgrade

**Non-Goals:**
- Adopting new rmcp 1.x features (tasks API, elicitation, streamable HTTP, etc.)
- Changing MCP protocol version (stay on whatever rmcp 1.5.0 defaults to)
- Refactoring beyond what's needed for the upgrade

## Decisions

### 1. Upgrade to latest (1.5.0) rather than minimum fix (0.8.0)

**Rationale**: We're upgrading anyway; stopping at 0.8.0 leaves us 7 versions behind immediately. Cost is the same since both require the same API adaptations.

### 2. Use new `Params` type names, not deprecated aliases

rmcp 1.5.0 provides backward-compatible type aliases (`CallToolRequestParam` → `CallToolRequestParams`), but they're deprecated since v0.13.0. We'll migrate to the new names to avoid deprecation warnings.

**Types to rename:**
- `CallToolRequestParam` → `CallToolRequestParams`
- `PaginatedRequestParam` → `PaginatedRequestParams`
- `GetPromptRequestParam` → `GetPromptRequestParams` (if used directly)

### 3. API changes to adapt

Based on source comparison:

| Area | 0.1.5 | 1.5.0 | Action |
|------|-------|-------|--------|
| `ServerHandler` bounds | `Sized + Clone + Send + Sync + 'static` | `Sized + Send + Sync + 'static` | No change needed (less restrictive) |
| `list_tools` param | `PaginatedRequestParam` | `Option<PaginatedRequestParams>` | Update signature |
| `list_prompts` param | `PaginatedRequestParam` | `Option<PaginatedRequestParams>` | Update signature |
| `call_tool` param | `CallToolRequestParam` | `CallToolRequestParams` | Rename type |
| `get_prompt` param | `GetPromptRequestParam` | `GetPromptRequestParams` | Rename type |
| `rmcp::Error` | `pub type Error = ErrorData` | Same — also re-exports `ErrorData` | No change needed |
| `CallToolResult::success` | `success(Vec<Content>)` | Same signature | No change needed |
| `Content::text/image` | Same API | Same API | No change needed |
| `ServiceExt::serve` | Same | Same | No change needed |
| `ToolCallContext::new` | Destructures `name, arguments` | Destructures `meta, name, arguments, task` | No change needed (we pass whole struct) |
| `PromptMessageContent::text` | Same | Same | No change needed |
| `Cargo.toml` features | `server, transport-io, macros, base64` | Same names available | Verify all still exist |
| Dev-dep features | `client, transport-child-process` | Same | No change needed |

### 4. No flake.nix changes needed

rmcp is a pure Rust crate fetched by cargo. The nix build only needs cargo/rustc which we already have.

## Risks / Trade-offs

- **[Subtle behavior change]** → rmcp 1.5.0 defaults to MCP protocol version `2025-11-25` vs `2024-11-05`. This shouldn't matter since we don't version-gate behavior, but worth noting.
- **[Schemars 0.8 → 1.x transitive upgrade]** → Our own `#[derive(JsonSchema)]` on tool param types now uses schemars 1.x. Schema output is equivalent but field ordering may differ. Mitigated by: schemars 1.x is backward-compatible for derive usage.
- **[Compile time]** → More transitive deps (chrono, darling, etc. added). One-time cost.
