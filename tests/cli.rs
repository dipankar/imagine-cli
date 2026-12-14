//! End-to-end tests: run the `imagine` binary against a mocked OpenRouter.

use std::path::Path;
use std::process::Output;
use wiremock::matchers::{body_partial_json, method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

const PNG_B64: &str = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNkYPhfDwAChwGA60e6kgAAAABJRU5ErkJggg==";

async fn imagine(home: &Path, base_url: &str, args: &[&str]) -> Output {
    let mut cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_imagine"));
    cmd.args(args)
        .env("IMAGINE_HOME", home)
        .env("OPENROUTER_BASE_URL", base_url)
        .env("OPENROUTER_API_KEY", "sk-or-test-key-123456789")
        .env("IMAGINE_MAX_RETRIES", "0")
        .env_remove("IMAGINE_PROVIDER")
        .env_remove("OLLAMA_HOST")
        .current_dir(home);
    cmd.output().await.unwrap()
}

fn json(bytes: &[u8]) -> serde_json::Value {
    serde_json::from_slice(bytes)
        .unwrap_or_else(|e| panic!("not JSON ({e}): {}", String::from_utf8_lossy(bytes)))
}

#[tokio::test]
async fn generate_saves_image_and_records_billed_cost() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .and(path("/chat/completions"))
        .and(body_partial_json(serde_json::json!({
            "model": "google/gemini-2.5-flash-image",
            "modalities": ["image", "text"],
            "image_config": {"aspect_ratio": "16:9"},
            "provider": {"data_collection": "deny"}
        })))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "id": "gen-123",
            "choices": [{"message": {"role": "assistant", "content": "done", "images": [
                {"type": "image_url", "image_url": {"url": format!("data:image/png;base64,{PNG_B64}")}}
            ]}}],
            "usage": {"prompt_tokens": 12, "completion_tokens": 1290, "total_tokens": 1302, "cost": 0.0387}
        })))
        .expect(1)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/generation"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "data": {"id": "gen-123", "total_cost": 0.039, "provider_name": "Google AI Studio"}
        })))
        .mount(&server)
        .await;

    let home = tempfile::tempdir().unwrap();
    let out = imagine(
        home.path(),
        &server.uri(),
        &[
            "generate",
            "--prompt",
            "a red fox",
            "--model",
            "google/gemini-2.5-flash-image",
            "--aspect-ratio",
            "16:9",
            "-o",
            "fox.png",
            "--data-collection",
            "deny",
        ],
    )
    .await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let result = json(&out.stdout);
    assert_eq!(result["status"], "success");
    assert_eq!(result["provider"], "openrouter");
    assert_eq!(result["actual_cost_usd"], 0.039);
    assert_eq!(result["cost_source"], "generation_stats");
    assert_eq!(result["served_by"], "Google AI Studio");
    assert_eq!(result["generation_id"], "gen-123");
    assert!(home.path().join("fox.png").exists());
    assert!(home.path().join("fox.json").exists());

    let stats = json(
        &imagine(home.path(), &server.uri(), &["history", "stats"])
            .await
            .stdout,
    );
    assert_eq!(stats["total_generations"], 1);
    assert_eq!(stats["total_cost_usd"], 0.039);
    assert_eq!(stats["provider_breakdown"][0]["provider"], "openrouter");
    assert_eq!(stats["entries_without_cost"], 0);
}

#[tokio::test]
async fn api_errors_are_json_on_stderr_with_mapped_exit_codes() {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/credits"))
        .respond_with(ResponseTemplate::new(401).set_body_json(
            serde_json::json!({"error": {"code": 401, "message": "User not found."}}),
        ))
        .mount(&server)
        .await;
    let home = tempfile::tempdir().unwrap();
    let out = imagine(home.path(), &server.uri(), &["credits"]).await;
    assert_eq!(out.status.code(), Some(2));
    assert!(out.stdout.is_empty());
    let err = json(&out.stderr);
    assert_eq!(err["error"]["code"], "AUTH_ERROR");
    assert_eq!(err["error"]["message"], "API error (401): User not found.");
    assert!(err["error"]["hint"].is_string());
}

#[tokio::test]
async fn usage_errors_exit_4_with_json() {
    let home = tempfile::tempdir().unwrap();
    let out = imagine(
        home.path(),
        "http://127.0.0.1:9",
        &["generate", "--seed", "x"],
    )
    .await;
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(json(&out.stderr)["error"]["code"], "INVALID_ARGUMENT");
}

#[tokio::test]
async fn dry_run_sends_nothing() {
    let server = MockServer::start().await;
    Mock::given(method("POST"))
        .respond_with(ResponseTemplate::new(500))
        .expect(0)
        .mount(&server)
        .await;
    Mock::given(method("GET"))
        .and(path("/models"))
        .respond_with(
            ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": [{
                "id": "m/img", "name": "Img",
                "architecture": {"input_modalities": ["text"], "output_modalities": ["image"]},
                "pricing": {"prompt": "0", "completion": "0", "image": "0.04"}
            }]})),
        )
        .mount(&server)
        .await;
    let home = tempfile::tempdir().unwrap();
    let out = imagine(
        home.path(),
        &server.uri(),
        &["generate", "--prompt", "x", "--model", "m/img", "--dry-run"],
    )
    .await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out.stdout);
    assert_eq!(v["dry_run"], true);
    assert_eq!(v["body"]["model"], "m/img");
    assert_eq!(v["estimated_cost_usd"], 0.04);
}

#[tokio::test]
async fn config_show_redacts_key_and_file_is_private() {
    let home = tempfile::tempdir().unwrap();
    let out = imagine(
        home.path(),
        "http://127.0.0.1:9",
        &["config", "set", "api_key", "sk-or-v1-abcdefghijklmnop"],
    )
    .await;
    assert!(out.status.success());
    assert!(!String::from_utf8_lossy(&out.stdout).contains("abcdefghijkl"));
    let shown = imagine(home.path(), "http://127.0.0.1:9", &["config", "show"]).await;
    assert!(!String::from_utf8_lossy(&shown.stdout).contains("abcdefghijkl"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(home.path().join("config.toml"))
            .unwrap()
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
    }
}

async fn mock_ollama() -> MockServer {
    let server = MockServer::start().await;
    Mock::given(method("GET"))
        .and(path("/api/tags"))
        .respond_with(ResponseTemplate::new(200).set_body_json(
            serde_json::json!({"models": [{"name": "gemma3:4b", "model": "gemma3:4b"}]}),
        ))
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/show"))
        .respond_with(
            ResponseTemplate::new(200)
                .set_body_json(serde_json::json!({"capabilities": ["completion", "vision"]})),
        )
        .mount(&server)
        .await;
    Mock::given(method("POST"))
        .and(path("/api/chat"))
        .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
            "model": "gemma3:4b",
            "message": {"role": "assistant", "content": "{\"subject\": \"a red fox\"}"},
            "done": true, "prompt_eval_count": 300, "eval_count": 9
        })))
        .expect(1)
        .mount(&server)
        .await;
    server
}

async fn imagine_ollama(home: &Path, ollama: &str, args: &[&str]) -> Output {
    let mut cmd = tokio::process::Command::new(env!("CARGO_BIN_EXE_imagine"));
    cmd.args(args)
        .env("IMAGINE_HOME", home)
        .env("IMAGINE_PROVIDER", "ollama")
        .env("OLLAMA_HOST", ollama)
        .env_remove("OPENROUTER_API_KEY")
        .current_dir(home);
    cmd.output().await.unwrap()
}

#[tokio::test]
async fn ollama_analysis_is_structured_and_recorded_at_zero_cost() {
    let server = mock_ollama().await;
    let home = tempfile::tempdir().unwrap();
    std::fs::write(home.path().join("fox.png"), b"png").unwrap();
    let out = imagine_ollama(
        home.path(),
        &server.uri(),
        &["analyze", "-i", "fox.png", "--fields", "subject"],
    )
    .await;
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let v = json(&out.stdout);
    assert_eq!(v["provider"], "ollama");
    assert_eq!(v["model"], "gemma3:4b");
    assert_eq!(v["structured"]["subject"], "a red fox");
    assert_eq!(v["actual_cost_usd"], 0.0);

    let stats = json(
        &imagine_ollama(home.path(), &server.uri(), &["history", "stats"])
            .await
            .stdout,
    );
    assert_eq!(stats["total_analyses"], 1);
    assert_eq!(stats["total_generations"], 0);
    assert_eq!(stats["provider_breakdown"][0]["provider"], "ollama");
    assert_eq!(stats["provider_breakdown"][0]["total_cost"], 0.0);
}

#[tokio::test]
async fn ollama_generation_is_unsupported_and_down_is_network_error() {
    let home = tempfile::tempdir().unwrap();
    let out = imagine_ollama(
        home.path(),
        "http://127.0.0.1:9",
        &["generate", "--prompt", "x", "--model", "m"],
    )
    .await;
    assert_eq!(out.status.code(), Some(4));
    assert_eq!(
        json(&out.stderr)["error"]["code"],
        "UNSUPPORTED_BY_PROVIDER"
    );

    let out = imagine_ollama(home.path(), "http://127.0.0.1:9", &["models", "list"]).await;
    assert_eq!(out.status.code(), Some(6));
    let err = json(&out.stderr);
    assert_eq!(err["error"]["code"], "PROVIDER_UNAVAILABLE");
    assert!(err["error"]["hint"]
        .as_str()
        .unwrap()
        .contains("ollama serve"));
}
