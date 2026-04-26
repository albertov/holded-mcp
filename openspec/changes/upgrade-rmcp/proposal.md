## Why

Pi (and other strict MCP clients) reject our server at startup with `Invalid schema for function 'holded_list_taxes': object schema missing properties`. The root cause is rmcp 0.1.5 generating `{"type": "object"}` without a `"properties"` key for parameterless tools. This was fixed upstream in rmcp v0.8.0 (PR #446) via a hardcoded `schema_for_empty_input()` that emits `{"type": "object", "properties": {}}`. We are 14 minor versions behind (0.1.5 → 1.5.0); the repo also moved from `4t145/rmcp` to `modelcontextprotocol/rust-sdk`.

## What Changes

- **BREAKING**: Upgrade `rmcp` dependency from 0.1.5 to 1.5.0 (also upgrades transitive `schemars` from 0.8 to 1.x)
- Adapt all call sites to any API changes between rmcp 0.1.5 and 1.5.0 (imports, trait methods, type signatures)
- Parameterless tools (`list_taxes`) will now emit correct JSON Schema with `"properties": {}`

## Capabilities

### New Capabilities

_(none — this is a dependency upgrade, not a feature addition)_

### Modified Capabilities

_(no spec-level behavior changes — the MCP protocol surface stays the same, only the underlying SDK version changes)_

## Impact

- `Cargo.toml`: both `[dependencies]` and `[dev-dependencies]` rmcp version + features
- `src/server.rs`: primary consumer of rmcp traits, macros, and types — likely needs import path and possibly API adjustments
- `src/main.rs`: uses `rmcp::service::ServiceExt`
- `src/lib.rs`: uses `rmcp::model::{CallToolResult, Content}`
- `tests/integration.rs`, `tests/smoke.rs`: use rmcp client types
- `Cargo.lock`: full dependency tree refresh
