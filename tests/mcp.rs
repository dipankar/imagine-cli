//! Exercise the actual MCP stdio entry point without a provider account.
use serde_json::{json, Value};
use std::{collections::BTreeSet, process::Stdio, time::Duration};
use tokio::{
    io::{AsyncBufRead, AsyncBufReadExt, AsyncWrite, AsyncWriteExt, BufReader},
    process::Command,
    time::timeout,
};
use wiremock::{
    matchers::{method, path},
    Mock, MockServer, ResponseTemplate,
};

async fn send(w: &mut (impl AsyncWrite + Unpin), message: Value) {
    let mut line = serde_json::to_vec(&message).unwrap();
    line.push(b'\n');
    w.write_all(&line).await.unwrap();
    w.flush().await.unwrap();
}

async fn request(
    w: &mut (impl AsyncWrite + Unpin),
    r: &mut (impl AsyncBufRead + Unpin),
    id: u32,
    method: &str,
    params: Value,
) -> Value {
    send(
        w,
        json!({"jsonrpc":"2.0","id":id,"method":method,"params":params}),
    )
    .await;
    let mut line = String::new();
    assert_ne!(r.read_line(&mut line).await.unwrap(), 0, "EOF for {method}");
    let response: Value = serde_json::from_str(&line).expect("MCP stdout must contain JSON");
    assert_eq!(response["jsonrpc"], "2.0");
    assert_eq!(response["id"], id, "{method}: {response}");
    assert!(response.get("error").is_none(), "{method}: {response}");
    response["result"].clone()
}

fn tool_text(result: &Value) -> Value {
    let content = result["content"].as_array().expect("tool content array");
    assert_eq!(content.len(), 1);
    assert_eq!(content[0]["type"], "text");
    serde_json::from_str(content[0]["text"].as_str().expect("tool text"))
        .expect("tool text contains CLI JSON")
}

#[tokio::test]
async fn stdio_lists_tools_and_preserves_cli_results() {
    let server = MockServer::start().await;
    let message = "distinctive test-only credits refusal";
    Mock::given(method("GET"))
        .and(path("/credits"))
        .respond_with(ResponseTemplate::new(401).set_body_json(json!({
            "error": {"code": 401, "message": message}
        })))
        .expect(1)
        .mount(&server)
        .await;
    let home = tempfile::tempdir().unwrap();
    // No inherited credentials or proxy settings; every HTTP request uses the
    // loopback mock. Dropping the child on panic/timeout kills the MCP process.
    let mut child = Command::new(env!("CARGO_BIN_EXE_imagine"))
        .arg("mcp")
        .env_clear()
        .env("IMAGINE_HOME", home.path())
        .env("HOME", home.path())
        .env("OPENROUTER_BASE_URL", server.uri())
        .env("OPENROUTER_API_KEY", "sk-or-test-key-123456789")
        .env("IMAGINE_MAX_RETRIES", "0")
        .current_dir(home.path())
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true)
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut stdout = BufReader::new(child.stdout.take().unwrap());

    timeout(Duration::from_secs(30), async {
        let initialized = request(
            &mut stdin,
            &mut stdout,
            1,
            "initialize",
            json!({"protocolVersion":"2025-11-25","capabilities":{},
                "clientInfo":{"name":"imagine-integration-test","version":"1"}}),
        )
        .await;
        assert!(initialized["protocolVersion"].is_string());
        assert!(initialized["capabilities"]["tools"].is_object());
        send(
            &mut stdin,
            json!({"jsonrpc":"2.0","method":"notifications/initialized"}),
        )
        .await;

        let list = request(&mut stdin, &mut stdout, 2, "tools/list", json!({})).await;
        let tools = list["tools"].as_array().expect("tools array");
        let names: BTreeSet<_> = tools
            .iter()
            .map(|tool| {
                assert!(!tool["description"]
                    .as_str()
                    .expect("description")
                    .is_empty());
                assert!(tool["inputSchema"].is_object());
                tool["name"].as_str().expect("name")
            })
            .collect();
        assert_eq!(tools.len(), 11);
        assert_eq!(
            names,
            BTreeSet::from([
                "imagine_models_list",
                "imagine_models_search",
                "imagine_models_info",
                "imagine_cost",
                "imagine_generate",
                "imagine_edit",
                "imagine_describe",
                "imagine_account",
                "imagine_credits",
                "imagine_history",
                "imagine_examples",
            ])
        );

        let history = request(
            &mut stdin,
            &mut stdout,
            3,
            "tools/call",
            json!({"name":"imagine_history","arguments":{}}),
        )
        .await;
        assert!(matches!(
            history.get("isError"),
            None | Some(Value::Bool(false))
        ));
        assert_eq!(tool_text(&history), json!([]));

        let credits = request(
            &mut stdin,
            &mut stdout,
            4,
            "tools/call",
            json!({"name":"imagine_credits","arguments":{}}),
        )
        .await;
        assert_eq!(credits["isError"], true);
        let error = tool_text(&credits);
        assert_eq!(error["error"]["code"], "AUTH_ERROR");
        assert!(error["error"]["message"]
            .as_str()
            .expect("message")
            .contains(message));
        assert!(error["error"]["hint"].is_string());
    })
    .await
    .expect("MCP exchange timed out");
    child.kill().await.expect("stop MCP child");
    server.verify().await;
}
