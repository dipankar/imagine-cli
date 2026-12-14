use serde::Serialize;
use std::process;

/// Process exit codes. 0-4 are the original documented codes; 5 and 6 were
/// added so agents can tell "back off and retry" apart from hard failures.
pub mod exit {
    pub const OK: i32 = 0;
    pub const GENERAL: i32 = 1;
    pub const AUTH: i32 = 2;
    pub const API: i32 = 3;
    pub const INVALID_ARGUMENT: i32 = 4;
    pub const RATE_LIMITED: i32 = 5;
    pub const NETWORK: i32 = 6;
}

#[derive(thiserror::Error, Debug)]
pub enum ImagineError {
    #[error("HTTP request failed: {0}")]
    Http(#[from] reqwest::Error),

    #[error("JSON error: {0}")]
    Json(#[from] serde_json::Error),

    #[error("API error ({code}): {message}")]
    Api { code: u16, message: String },

    #[error("Authentication error: {0}")]
    Auth(String),

    #[error("Configuration error: {0}")]
    Config(String),

    #[error("File I/O error: {0}")]
    Io(#[from] std::io::Error),

    #[error("No image in response{}", .0.as_deref().map(|t| format!(" (model said: {t})")).unwrap_or_default())]
    NoImageInResponse(Option<String>),

    #[error("Model not found: {0}")]
    ModelNotFound(String),

    #[error("Pricing unavailable for {0}: OpenRouter reports variable or unknown pricing for this model")]
    PricingUnavailable(String),

    #[error("Base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("{0}")]
    InvalidArgument(String),

    /// The selected provider cannot do this (e.g. image generation on Ollama).
    #[error("{0}")]
    Unsupported(String),

    /// A local provider (Ollama) is not reachable.
    #[error("{0}")]
    ProviderUnavailable(String),
}

pub type Result<T> = std::result::Result<T, ImagineError>;

impl ImagineError {
    pub fn exit_code(&self) -> i32 {
        match self {
            ImagineError::Auth(_) => exit::AUTH,
            ImagineError::Api { code, .. } => match code {
                401 | 403 => exit::AUTH,
                429 => exit::RATE_LIMITED,
                408 => exit::NETWORK,
                _ => exit::API,
            },
            ImagineError::Http(e) if e.is_timeout() || e.is_connect() => exit::NETWORK,
            ImagineError::Http(_) => exit::API,
            ImagineError::InvalidArgument(_) | ImagineError::Unsupported(_) => {
                exit::INVALID_ARGUMENT
            }
            ImagineError::ProviderUnavailable(_) => exit::NETWORK,
            _ => exit::GENERAL,
        }
    }

    /// Stable machine-readable error code for the JSON error envelope.
    pub fn code(&self) -> &'static str {
        match self {
            ImagineError::Auth(_) => "AUTH_ERROR",
            ImagineError::Api { code, .. } => match code {
                401 | 403 => "AUTH_ERROR",
                402 => "INSUFFICIENT_CREDITS",
                429 => "RATE_LIMITED",
                408 => "TIMEOUT",
                _ => "API_ERROR",
            },
            ImagineError::Http(e) if e.is_timeout() => "TIMEOUT",
            ImagineError::Http(e) if e.is_connect() => "NETWORK_ERROR",
            ImagineError::Http(_) => "HTTP_ERROR",
            ImagineError::Config(_) => "CONFIG_ERROR",
            ImagineError::Io(_) => "IO_ERROR",
            ImagineError::NoImageInResponse(_) => "NO_IMAGE",
            ImagineError::ModelNotFound(_) => "MODEL_NOT_FOUND",
            ImagineError::PricingUnavailable(_) => "PRICING_UNAVAILABLE",
            ImagineError::InvalidArgument(_) => "INVALID_ARGUMENT",
            ImagineError::Unsupported(_) => "UNSUPPORTED_BY_PROVIDER",
            ImagineError::ProviderUnavailable(_) => "PROVIDER_UNAVAILABLE",
            ImagineError::Json(_) => "JSON_ERROR",
            ImagineError::Base64(_) => "BASE64_ERROR",
            ImagineError::Toml(_) => "TOML_ERROR",
        }
    }

    /// A short, actionable suggestion for the caller (human or agent).
    pub fn hint(&self) -> Option<&'static str> {
        let hint = match self.code() {
            "AUTH_ERROR" => {
                "Set OPENROUTER_API_KEY or run 'imagine config set api_key <key>'; check the key at https://openrouter.ai/settings/keys"
            }
            "INSUFFICIENT_CREDITS" => "Add credits at https://openrouter.ai/settings/credits or pick a cheaper model ('imagine models list --sort price')",
            "RATE_LIMITED" => "Rate limited after retries; wait and try again later",
            "TIMEOUT" => "Request timed out; retry, or raise IMAGINE_TIMEOUT_SECS for slow models or large sizes",
            "NETWORK_ERROR" => "Could not reach OpenRouter; check network connectivity and retry",
            "MODEL_NOT_FOUND" => "Run 'imagine models list --refresh' to see valid model IDs",
            "PRICING_UNAVAILABLE" => "Pick a specific model instead of a router; see 'imagine models list --sort price'",
            "NO_IMAGE" => "The model returned no image; try a different prompt or an image-output model",
            "CONFIG_ERROR" | "TOML_ERROR" => "Check ~/.imagine/config.toml or recreate it with 'imagine config init'",
            "INVALID_ARGUMENT" => "Run 'imagine <command> --help' for usage",
            "UNSUPPORTED_BY_PROVIDER" => "Use --provider openrouter for this operation",
            "PROVIDER_UNAVAILABLE" => "Start Ollama with `ollama serve`, or set OLLAMA_HOST to where it runs",
            _ => return None,
        };
        Some(hint)
    }
}

#[derive(Serialize)]
struct ErrorOutput<'a> {
    error: ErrorDetail<'a>,
}

#[derive(Serialize)]
struct ErrorDetail<'a> {
    code: &'a str,
    message: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    hint: Option<&'a str>,
}

pub fn error_json(code: &str, message: String, hint: Option<&str>) -> String {
    let output = ErrorOutput {
        error: ErrorDetail {
            code,
            message,
            hint,
        },
    };
    serde_json::to_string_pretty(&output)
        .unwrap_or_else(|_| format!("{{\"error\":{{\"code\":\"{code}\"}}}}"))
}

pub fn print_error_and_exit(err: ImagineError) -> ! {
    eprintln!("{}", error_json(err.code(), err.to_string(), err.hint()));
    process::exit(err.exit_code());
}

#[cfg(test)]
mod tests {
    use super::*;

    fn api(code: u16) -> ImagineError {
        ImagineError::Api {
            code,
            message: "x".into(),
        }
    }

    #[test]
    fn http_status_maps_to_exit_code_and_error_code() {
        assert_eq!((api(401).exit_code(), api(401).code()), (2, "AUTH_ERROR"));
        assert_eq!((api(403).exit_code(), api(403).code()), (2, "AUTH_ERROR"));
        assert_eq!(
            (api(402).exit_code(), api(402).code()),
            (3, "INSUFFICIENT_CREDITS")
        );
        assert_eq!((api(429).exit_code(), api(429).code()), (5, "RATE_LIMITED"));
        assert_eq!((api(408).exit_code(), api(408).code()), (6, "TIMEOUT"));
        assert_eq!((api(500).exit_code(), api(500).code()), (3, "API_ERROR"));
        assert_eq!((api(400).exit_code(), api(400).code()), (3, "API_ERROR"));
    }

    #[test]
    fn non_http_errors_keep_documented_exit_codes() {
        assert_eq!(ImagineError::Auth("k".into()).exit_code(), 2);
        assert_eq!(ImagineError::InvalidArgument("x".into()).exit_code(), 4);
        assert_eq!(ImagineError::ModelNotFound("m".into()).exit_code(), 1);
        assert_eq!(ImagineError::NoImageInResponse(None).exit_code(), 1);
        assert_eq!(ImagineError::Config("c".into()).exit_code(), 1);
        assert_eq!(ImagineError::Unsupported("u".into()).exit_code(), 4);
        let down = ImagineError::ProviderUnavailable("down".into());
        assert_eq!((down.exit_code(), down.code()), (6, "PROVIDER_UNAVAILABLE"));
        assert!(down.hint().unwrap().contains("ollama serve"));
    }

    #[test]
    fn error_envelope_has_code_message_and_hint() {
        let err = ImagineError::ModelNotFound("foo/bar".into());
        let v: serde_json::Value =
            serde_json::from_str(&error_json(err.code(), err.to_string(), err.hint())).unwrap();
        assert_eq!(v["error"]["code"], "MODEL_NOT_FOUND");
        assert_eq!(v["error"]["message"], "Model not found: foo/bar");
        assert!(v["error"]["hint"].as_str().unwrap().contains("models list"));

        let err = ImagineError::Io(std::io::Error::other("boom"));
        let v: serde_json::Value =
            serde_json::from_str(&error_json(err.code(), err.to_string(), err.hint())).unwrap();
        assert!(v["error"].get("hint").is_none());
    }

    #[test]
    fn no_image_error_includes_model_text() {
        let err = ImagineError::NoImageInResponse(Some("I can't draw that".into()));
        assert_eq!(
            err.to_string(),
            "No image in response (model said: I can't draw that)"
        );
    }
}
