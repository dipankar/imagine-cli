use rmcp::model::{CallToolResult, Content};

pub async fn run_imagine_owned(args: &[String]) -> Result<CallToolResult, rmcp::ErrorData> {
    let exe = std::env::current_exe().map_err(|e| {
        rmcp::ErrorData::internal_error(format!("Cannot find imagine binary: {e}"), None)
    })?;

    let output = tokio::process::Command::new(&exe)
        .args(args)
        .env(
            "OPENROUTER_API_KEY",
            std::env::var("OPENROUTER_API_KEY").unwrap_or_default(),
        )
        .output()
        .await
        .map_err(|e| {
            rmcp::ErrorData::internal_error(format!("Failed to run imagine: {e}"), None)
        })?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        Ok(CallToolResult::success(vec![Content::text(stdout)]))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let error_text = if stderr.is_empty() { stdout } else { stderr };
        Ok(CallToolResult::error(vec![Content::text(error_text)]))
    }
}
