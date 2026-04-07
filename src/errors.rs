use serde::Serialize;
use std::process;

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

    #[error("No image in response")]
    NoImageInResponse,

    #[error("Model not found: {0}")]
    ModelNotFound(String),

    #[error("Base64 decode error: {0}")]
    Base64(#[from] base64::DecodeError),

    #[error("TOML parse error: {0}")]
    Toml(#[from] toml::de::Error),

    #[error("{0}")]
    InvalidArgument(String),
}

pub type Result<T> = std::result::Result<T, ImagineError>;

impl ImagineError {
    pub fn exit_code(&self) -> i32 {
        match self {
            ImagineError::Auth(_) => 2,
            ImagineError::Api { .. } => 3,
            ImagineError::Http(_) => 3,
            ImagineError::InvalidArgument(_) => 4,
            _ => 1,
        }
    }
}

#[derive(Serialize)]
struct ErrorOutput {
    error: ErrorDetail,
}

#[derive(Serialize)]
struct ErrorDetail {
    code: String,
    message: String,
}

pub fn print_error_and_exit(err: ImagineError) -> ! {
    let code = match &err {
        ImagineError::Auth(_) => "AUTH_ERROR",
        ImagineError::Api { .. } => "API_ERROR",
        ImagineError::Http(_) => "HTTP_ERROR",
        ImagineError::Config(_) => "CONFIG_ERROR",
        ImagineError::Io(_) => "IO_ERROR",
        ImagineError::NoImageInResponse => "NO_IMAGE",
        ImagineError::ModelNotFound(_) => "MODEL_NOT_FOUND",
        ImagineError::InvalidArgument(_) => "INVALID_ARGUMENT",
        ImagineError::Json(_) => "JSON_ERROR",
        ImagineError::Base64(_) => "BASE64_ERROR",
        ImagineError::Toml(_) => "TOML_ERROR",
    };

    let output = ErrorOutput {
        error: ErrorDetail {
            code: code.to_string(),
            message: err.to_string(),
        },
    };

    eprintln!("{}", serde_json::to_string_pretty(&output).unwrap());
    process::exit(err.exit_code());
}
