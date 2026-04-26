## 1. Upgrade dependency

- [x] 1.1 Update `Cargo.toml`: change rmcp version from `"0.1"` to `"1.5"` in both `[dependencies]` and `[dev-dependencies]`
- [x] 1.2 Run `cargo update -p rmcp` to refresh `Cargo.lock`

## 2. Adapt API changes in `src/server.rs`

- [x] 2.1 Update imports: rename `CallToolRequestParam` → `CallToolRequestParams`, `PaginatedRequestParam` → `PaginatedRequestParams`, `GetPromptRequestParam` → `GetPromptRequestParams`
- [x] 2.2 Update `list_tools` signature: change parameter from `PaginatedRequestParam` to `Option<PaginatedRequestParams>`
- [x] 2.3 Update `list_prompts` signature: change parameter from `PaginatedRequestParam` to `Option<PaginatedRequestParams>`
- [x] 2.4 Update `get_prompt` signature: change parameter type to `GetPromptRequestParams`
- [x] 2.5 Update `call_tool` signature: change parameter type to `CallToolRequestParams`

## 3. Adapt API changes in test files

- [x] 3.1 Update `tests/smoke.rs` imports: `CallToolRequestParam` → `CallToolRequestParams`, `GetPromptRequestParam` → `GetPromptRequestParams`
- [x] 3.2 Fix any test compilation issues from changed type constructors

## 4. Verify

- [x] 4.1 `cargo build` compiles cleanly (no errors, no deprecation warnings from rmcp types)
- [x] 4.2 `cargo test` — all existing tests pass
- [x] 4.3 Verify `list_taxes` tool schema includes `"properties": {}` key (the Pi fix)
