use crate::api::types::ChatCompletionResponse;
use crate::errors::{ImagineError, Result};
use base64::Engine;
use std::path::Path;

pub fn decode_base64_image(data_url: &str) -> Result<Vec<u8>> {
    // Format: "data:image/png;base64,iVBORw0KGgo..."
    let base64_data = if let Some(pos) = data_url.find(",") {
        &data_url[pos + 1..]
    } else {
        data_url
    };

    let bytes = base64::engine::general_purpose::STANDARD.decode(base64_data)?;
    Ok(bytes)
}

pub fn encode_image_to_base64(path: &Path) -> Result<String> {
    let bytes = std::fs::read(path)?;
    let mime = match path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_lowercase())
        .as_deref()
    {
        Some("png") => "image/png",
        Some("jpg") | Some("jpeg") => "image/jpeg",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => {
            return Err(ImagineError::InvalidArgument(format!(
                "Unsupported image format: {}",
                path.display()
            )));
        }
    };

    let encoded = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:{mime};base64,{encoded}"))
}

pub fn save_image(bytes: &[u8], output_path: &Path) -> Result<u64> {
    if let Some(parent) = output_path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    std::fs::write(output_path, bytes)?;
    let metadata = std::fs::metadata(output_path)?;
    Ok(metadata.len())
}

/// Returns the first image (a data URL or remote URL) from a chat completion,
/// plus any text the model returned alongside it. When there is no image the
/// error carries the model's text, which usually explains why (e.g. a refusal).
pub fn extract_image(response: &ChatCompletionResponse) -> Result<(String, Option<String>)> {
    let message = response
        .choices
        .as_ref()
        .and_then(|c| c.first())
        .and_then(|c| c.message.as_ref())
        .ok_or(ImagineError::NoImageInResponse(None))?;
    let text = message.content.clone().filter(|t| !t.trim().is_empty());
    let url = message
        .images
        .as_ref()
        .and_then(|imgs| imgs.iter().find_map(|i| i.image_url.as_ref()?.url.clone()))
        .ok_or_else(|| ImagineError::NoImageInResponse(text.clone()))?;
    Ok((url, text))
}

/// Raw base64 of an image file (no `data:` prefix), as Ollama expects.
/// Applies the same format validation as [`encode_image_to_base64`].
pub fn encode_image_raw_base64(path: &Path) -> Result<String> {
    let data_url = encode_image_to_base64(path)?;
    Ok(data_url
        .split_once(',')
        .map(|(_, b64)| b64.to_string())
        .unwrap_or(data_url))
}

/// File extension from an image's magic bytes (default `png`).
pub fn extension_for_bytes(bytes: &[u8]) -> &'static str {
    match bytes {
        [0xFF, 0xD8, 0xFF, ..] => "jpg",
        [b'R', b'I', b'F', b'F', _, _, _, _, b'W', b'E', b'B', b'P', ..] => "webp",
        [b'G', b'I', b'F', b'8', ..] => "gif",
        _ => "png",
    }
}

/// File extension matching a `data:image/...;base64,` URL (default `png`).
pub fn extension_for_data_url(data_url: &str) -> &'static str {
    let mime = data_url
        .strip_prefix("data:")
        .and_then(|s| s.split([';', ',']).next())
        .unwrap_or("");
    match mime {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/webp" => "webp",
        "image/gif" => "gif",
        _ => "png",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resp(v: serde_json::Value) -> ChatCompletionResponse {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn extracts_first_image_and_text() {
        let r = resp(serde_json::json!({"choices": [{"message": {
            "role": "assistant", "content": "Here you go",
            "images": [{"type": "image_url", "image_url": {"url": "data:image/png;base64,aGk="}}]
        }}]}));
        let (url, text) = extract_image(&r).unwrap();
        assert_eq!(url, "data:image/png;base64,aGk=");
        assert_eq!(text.as_deref(), Some("Here you go"));
        assert_eq!(decode_base64_image(&url).unwrap(), b"hi");
    }

    #[test]
    fn missing_image_reports_model_text() {
        let r =
            resp(serde_json::json!({"choices": [{"message": {"content": "I cannot do that"}}]}));
        let err = extract_image(&r).unwrap_err();
        assert!(err.to_string().contains("I cannot do that"));
        let r = resp(serde_json::json!({"choices": []}));
        assert_eq!(extract_image(&r).unwrap_err().code(), "NO_IMAGE");
    }

    #[test]
    fn extension_from_magic_bytes() {
        assert_eq!(extension_for_bytes(&[0xFF, 0xD8, 0xFF, 0xE0]), "jpg");
        assert_eq!(extension_for_bytes(b"RIFF\0\0\0\0WEBPVP8 "), "webp");
        assert_eq!(extension_for_bytes(b"\x89PNG"), "png");
    }

    #[test]
    fn raw_base64_has_no_data_prefix() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.png");
        std::fs::write(&p, b"hi").unwrap();
        assert_eq!(encode_image_raw_base64(&p).unwrap(), "aGk=");
    }

    #[test]
    fn extension_follows_mime_type() {
        assert_eq!(extension_for_data_url("data:image/jpeg;base64,xx"), "jpg");
        assert_eq!(extension_for_data_url("data:image/webp;base64,xx"), "webp");
        assert_eq!(extension_for_data_url("data:image/png;base64,xx"), "png");
        assert_eq!(extension_for_data_url("https://example.com/a"), "png");
    }

    #[test]
    fn unsupported_input_format_is_invalid_argument() {
        let dir = tempfile::tempdir().unwrap();
        let p = dir.path().join("x.bmp");
        std::fs::write(&p, b"x").unwrap();
        assert_eq!(encode_image_to_base64(&p).unwrap_err().exit_code(), 4);
    }
}
