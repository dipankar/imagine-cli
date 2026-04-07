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
