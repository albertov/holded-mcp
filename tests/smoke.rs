use rmcp::model::{CallToolRequestParam, GetPromptRequestParam, PromptMessageRole};
use rmcp::service::ServiceExt;
use std::process::Stdio;
use tokio::time::{Duration, sleep, timeout};

#[tokio::test]
async fn test_server_reports_tools() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let params = rmcp::model::PaginatedRequestParam::default();
    let result = running
        .list_tools(params)
        .await
        .expect("list_tools should succeed");
    let tools = result.tools;

    let names: Vec<&str> = tools.iter().map(|t| t.name.as_ref()).collect();

    assert!(names.contains(&"begin_invoice_upload"));
    assert!(names.contains(&"finish_invoice_upload"));
    assert!(names.contains(&"calculate"));
    assert!(names.contains(&"list_contacts"));
    assert!(names.contains(&"update_contact"));
    assert!(names.contains(&"list_documents"));
    assert!(names.contains(&"send_document"));
    assert!(names.contains(&"pay_document"));

    assert_eq!(tools.len(), 22, "Expected 22 tools, got: {:?}", names);

    for tool in &tools {
        let as_json = serde_json::to_value(tool).expect("tool should serialize to JSON");
        let schema = as_json
            .get("inputSchema")
            .and_then(serde_json::Value::as_object)
            .expect("tool should include inputSchema object");
        assert!(
            schema.contains_key("type"),
            "tool {} should expose JSON schema type",
            tool.name
        );
    }

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_calculate_tool_call() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let params = CallToolRequestParam {
        name: "calculate".into(),
        arguments: Some(
            serde_json::json!({
                "params": {
                    "expression": "100.50 * 3 + 21"
                }
            })
            .as_object()
            .unwrap()
            .clone(),
        ),
    };

    let result = running
        .call_tool(params)
        .await
        .expect("call_tool should succeed");

    assert!(
        result.is_error.is_none() || !result.is_error.unwrap(),
        "Tool should not error"
    );

    let text = &result
        .content
        .first()
        .expect("Expected at least one content item")
        .as_text()
        .expect("Expected text content")
        .text;

    let parsed: serde_json::Value = serde_json::from_str(text).expect("Result should be JSON");
    let result_str = parsed["result"]
        .as_str()
        .expect("Result should have 'result' field");
    assert_eq!(result_str, "322.5", "Expected 322.5, got: {}", result_str);

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_unknown_tool_returns_error() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let params = CallToolRequestParam {
        name: "nonexistent_tool".into(),
        arguments: None,
    };

    let result = running.call_tool(params).await;
    let err = result.expect_err("Unknown tool should return an error");
    let err_msg = err.to_string();
    assert!(
        err_msg.contains("unknown tool") || err_msg.contains("InvalidParams"),
        "Unexpected unknown-tool error: {}",
        err_msg
    );

    let tools = running
        .list_tools(rmcp::model::PaginatedRequestParam::default())
        .await
        .expect("server should still be alive after unknown tool error");
    assert_eq!(tools.tools.len(), 22, "server should not crash after error");

    running.cancel().await.ok();
}

#[cfg(unix)]
#[tokio::test]
#[ignore = "flaky — timing-sensitive SIGTERM test"]
async fn test_graceful_shutdown_sigterm_idle() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut child = tokio::process::Command::new(&binary)
        .arg("--mcp")
        .env("HOLDED_API_KEY", "smoke-test-key")
        .env_remove("RUST_LOG")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("server process should spawn");

    // Allow enough time for server init + signal handler setup.
    // 300ms works locally but is too tight in the nix sandbox.
    sleep(Duration::from_millis(1000)).await;

    let pid = child.id().expect("child PID should be available");
    let kill_status = std::process::Command::new("kill")
        .arg("-TERM")
        .arg(pid.to_string())
        .status()
        .expect("should send SIGTERM");
    assert!(kill_status.success(), "kill command should succeed");

    let status = timeout(Duration::from_secs(5), child.wait())
        .await
        .expect("server should exit within timeout")
        .expect("child wait should succeed");

    assert_eq!(
        status.code(),
        Some(0),
        "Expected clean exit code 0 on SIGTERM, got: {:?}",
        status
    );
}

#[tokio::test]
async fn test_server_reports_prompts() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let prompts = running
        .list_all_prompts()
        .await
        .expect("list_prompts should succeed");

    let names: Vec<&str> = prompts.iter().map(|p| p.name.as_ref()).collect();
    assert!(
        names.contains(&"process_invoice"),
        "Expected process_invoice prompt, got: {:?}",
        names
    );

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_process_invoice_prompt_content() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let params = GetPromptRequestParam {
        name: "process_invoice".to_string(),
        arguments: None,
    };

    let prompt_result = running
        .get_prompt(params)
        .await
        .expect("get_prompt should succeed");

    assert!(
        !prompt_result.messages.is_empty(),
        "Expected at least one message"
    );

    // Verify the prompt contains workflow instructions
    let has_user_message = prompt_result
        .messages
        .iter()
        .any(|msg| matches!(msg.role, PromptMessageRole::User));
    assert!(has_user_message, "Expected at least one user message");

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_invoice_loop_prompt_listed_and_returns_content() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    // Verify invoice_loop appears in prompt list
    let prompts = running
        .list_all_prompts()
        .await
        .expect("list_prompts should succeed");

    let names: Vec<&str> = prompts.iter().map(|p| p.name.as_ref()).collect();
    assert!(
        names.contains(&"invoice_loop"),
        "Expected invoice_loop prompt, got: {:?}",
        names
    );

    // Verify it requires invoice_dir argument
    let loop_prompt = prompts.iter().find(|p| p.name == "invoice_loop").unwrap();
    let args = loop_prompt
        .arguments
        .as_ref()
        .expect("should have arguments");
    assert!(
        args.iter().any(|a| a.name == "invoice_dir"),
        "Expected invoice_dir argument, got: {:?}",
        args
    );

    // Verify get_prompt substitutes INVOICE_DIR
    let params = GetPromptRequestParam {
        name: "invoice_loop".to_string(),
        arguments: Some(
            serde_json::json!({"invoice_dir": "/tmp/gastos"})
                .as_object()
                .unwrap()
                .clone(),
        ),
    };

    let result = running
        .get_prompt(params)
        .await
        .expect("get_prompt should succeed");

    assert!(!result.messages.is_empty(), "Expected at least one message");

    // Check that INVOICE_DIR was substituted
    if let rmcp::model::PromptMessageContent::Text { text } = &result.messages[0].content {
        assert!(
            text.contains("/tmp/gastos"),
            "Expected INVOICE_DIR to be substituted with /tmp/gastos"
        );
        assert!(
            !text.contains("${INVOICE_DIR}"),
            "INVOICE_DIR placeholder should have been replaced"
        );
        assert!(
            text.contains("expensesAccount"),
            "Prompt should contain expense account instructions"
        );
        assert!(
            text.contains("list_expenses_accounts"),
            "Prompt should instruct agent to query expense accounts"
        );
    } else {
        panic!("Expected text content in first message");
    }

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_invoice_loop_prompt_requires_invoice_dir() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    // Calling without invoice_dir should fail
    let params = GetPromptRequestParam {
        name: "invoice_loop".to_string(),
        arguments: None,
    };

    let result = running.get_prompt(params).await;
    assert!(
        result.is_err(),
        "Should fail without required invoice_dir argument"
    );

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_review_loop_prompt_listed_and_returns_content() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    // Verify review_loop appears in prompt list
    let prompts = running
        .list_all_prompts()
        .await
        .expect("list_prompts should succeed");

    let names: Vec<&str> = prompts.iter().map(|p| p.name.as_ref()).collect();
    assert!(
        names.contains(&"review_loop"),
        "Expected review_loop prompt, got: {:?}",
        names
    );

    // Verify it requires date_from and date_to arguments
    let review_prompt = prompts.iter().find(|p| p.name == "review_loop").unwrap();
    let args = review_prompt
        .arguments
        .as_ref()
        .expect("should have arguments");
    assert!(
        args.iter().any(|a| a.name == "date_from"),
        "Expected date_from argument, got: {:?}",
        args
    );
    assert!(
        args.iter().any(|a| a.name == "date_to"),
        "Expected date_to argument, got: {:?}",
        args
    );

    // Verify get_prompt substitutes dates
    let params = GetPromptRequestParam {
        name: "review_loop".to_string(),
        arguments: Some(
            serde_json::json!({"date_from": "2026-01-01", "date_to": "2026-03-31"})
                .as_object()
                .unwrap()
                .clone(),
        ),
    };

    let result = running
        .get_prompt(params)
        .await
        .expect("get_prompt should succeed");

    assert!(!result.messages.is_empty(), "Expected at least one message");

    // Check that dates were substituted and defaults to interactive mode
    if let rmcp::model::PromptMessageContent::Text { text } = &result.messages[0].content {
        assert!(
            text.contains("2026-01-01"),
            "Expected DATE_FROM to be substituted with 2026-01-01"
        );
        assert!(
            text.contains("2026-03-31"),
            "Expected DATE_TO to be substituted with 2026-03-31"
        );
        assert!(
            !text.contains("${DATE_FROM}"),
            "DATE_FROM placeholder should have been replaced"
        );
        assert!(
            !text.contains("${DATE_TO}"),
            "DATE_TO placeholder should have been replaced"
        );
        assert!(
            text.contains("## Mode: Interactive"),
            "Default mode should be Interactive"
        );
        assert!(
            text.contains("pause and present a report"),
            "Interactive mode should instruct to pause"
        );
        assert!(
            text.contains("get_document"),
            "Prompt should reference get_document tool"
        );
        assert!(
            text.contains("get_contact"),
            "Prompt should reference get_contact tool"
        );
        assert!(
            text.contains("update_contact"),
            "Prompt should reference update_contact tool"
        );
        assert!(
            text.contains("update_document"),
            "Prompt should reference update_document tool"
        );
        assert!(
            text.contains("calculate"),
            "Prompt should reference calculate tool"
        );
    } else {
        panic!("Expected text content in first message");
    }

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_review_loop_prompt_requires_date_from() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    // Calling with only date_to should fail (missing date_from)
    let params = GetPromptRequestParam {
        name: "review_loop".to_string(),
        arguments: Some(
            serde_json::json!({"date_to": "2026-03-31"})
                .as_object()
                .unwrap()
                .clone(),
        ),
    };

    let result = running.get_prompt(params).await;
    assert!(
        result.is_err(),
        "Should fail without required date_from argument"
    );

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_review_loop_prompt_requires_date_to() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    // Calling with only date_from should fail (missing date_to)
    let params = GetPromptRequestParam {
        name: "review_loop".to_string(),
        arguments: Some(
            serde_json::json!({"date_from": "2026-01-01"})
                .as_object()
                .unwrap()
                .clone(),
        ),
    };

    let result = running.get_prompt(params).await;
    assert!(
        result.is_err(),
        "Should fail without required date_to argument"
    );

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_review_loop_non_interactive_mode() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let params = GetPromptRequestParam {
        name: "review_loop".to_string(),
        arguments: Some(
            serde_json::json!({
                "date_from": "2026-01-01",
                "date_to": "2026-03-31",
                "output_file": "/tmp/my-review.md"
            })
            .as_object()
            .unwrap()
            .clone(),
        ),
    };

    let result = running
        .get_prompt(params)
        .await
        .expect("get_prompt should succeed");

    if let rmcp::model::PromptMessageContent::Text { text } = &result.messages[0].content {
        assert!(
            text.contains("## Mode: Non-interactive"),
            "Should be in non-interactive mode"
        );
        assert!(
            text.contains("/tmp/my-review.md"),
            "Report file path should be substituted"
        );
        assert!(
            text.contains("Do NOT pause"),
            "Non-interactive mode should instruct not to pause"
        );
        assert!(
            text.contains("Do NOT apply fixes"),
            "Non-interactive mode should instruct not to apply fixes"
        );
        assert!(
            !text.contains("${REPORT_FILE}"),
            "REPORT_FILE placeholder should have been replaced"
        );
        assert!(
            !text.contains("${INTERACTIVE_LABEL}"),
            "INTERACTIVE_LABEL placeholder should have been replaced"
        );
        // Guardrail: agent must never stop early
        assert!(
            text.contains("NEVER stop"),
            "Non-interactive mode should contain never-stop guardrail"
        );
        assert!(
            text.contains("WRITE BEFORE MOVING ON"),
            "Step 4 should enforce write-before-advance guardrail"
        );
        assert!(
            text.contains("lost forever"),
            "Step 4 should warn about consequences of skipping writes"
        );
        // Report template should include Holded link
        assert!(
            text.contains("https://app.holded.com/expenses#open:purchase-"),
            "Report template should include Holded deep link"
        );
        // Must not contain interactive-only content
        assert!(
            !text.contains("Shall I apply these fixes"),
            "Non-interactive should not contain interactive confirmation prompt"
        );
        assert!(
            !text.contains("Step 5"),
            "Non-interactive should not contain Step 5 (fix instructions)"
        );
    } else {
        panic!("Expected text content in first message");
    }

    running.cancel().await.ok();
}

#[tokio::test]
async fn test_review_loop_lists_output_file_arg() {
    let binary = std::env::var("CARGO_BIN_EXE_holded-mcp").unwrap();

    let mut cmd = tokio::process::Command::new(&binary);
    cmd.arg("--mcp");
    cmd.env("HOLDED_API_KEY", "smoke-test-key");
    cmd.env_remove("RUST_LOG");

    let transport = rmcp::transport::TokioChildProcess::new(&mut cmd).unwrap();
    let running = ().serve(transport).await.expect("server should start");

    let prompts = running
        .list_all_prompts()
        .await
        .expect("list_prompts should succeed");

    let review_prompt = prompts.iter().find(|p| p.name == "review_loop").unwrap();
    let args = review_prompt
        .arguments
        .as_ref()
        .expect("should have arguments");

    // output_file arg should be optional
    let output_file_arg = args.iter().find(|a| a.name == "output_file");
    assert!(
        output_file_arg.is_some(),
        "Expected output_file argument, got: {:?}",
        args
    );
    assert_eq!(
        output_file_arg.unwrap().required,
        Some(false),
        "output_file should be optional"
    );

    // no interactive or report_file args
    assert!(
        args.iter().all(|a| a.name != "interactive"),
        "interactive arg should not exist"
    );
    assert!(
        args.iter().all(|a| a.name != "report_file"),
        "report_file arg should not exist"
    );

    running.cancel().await.ok();
}
