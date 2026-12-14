use rmcp::model::{CallToolResult, ContentBlock};

pub async fn run_imagine_owned(args: &[String]) -> Result<CallToolResult, rmcp::ErrorData> {
    let exe = std::env::current_exe().map_err(|e| {
        rmcp::ErrorData::internal_error(format!("Cannot find imagine binary: {e}"), None)
    })?;

    // The child inherits the environment (including OPENROUTER_API_KEY when
    // set). Forcing an empty value here used to mask the config-file key.
    let output = tokio::process::Command::new(&exe)
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .await
        .map_err(|e| {
            rmcp::ErrorData::internal_error(format!("Failed to run imagine: {e}"), None)
        })?;

    if output.status.success() {
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        Ok(CallToolResult::success(vec![ContentBlock::text(stdout)]))
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr).to_string();
        let stdout = String::from_utf8_lossy(&output.stdout).to_string();
        let error_text = if stderr.is_empty() { stdout } else { stderr };
        Ok(CallToolResult::error(vec![ContentBlock::text(error_text)]))
    }
}
