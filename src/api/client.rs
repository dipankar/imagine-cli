use crate::api::types::*;
use crate::errors::{ImagineError, Result};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE, RETRY_AFTER};
use reqwest::{Method, Response, StatusCode};
use std::time::Duration;

pub const DEFAULT_BASE_URL: &str = "https://openrouter.ai/api/v1";
const DEFAULT_TIMEOUT_SECS: u64 = 180;
const CONNECT_TIMEOUT_SECS: u64 = 15;
const DEFAULT_MAX_RETRIES: u32 = 3;
/// Upper bound on any single wait, including a server-provided Retry-After.
const MAX_BACKOFF: Duration = Duration::from_secs(60);

#[derive(Debug, Clone, Copy)]
pub struct RetryPolicy {
    pub max_retries: u32,
    pub base_delay: Duration,
}

impl Default for RetryPolicy {
    fn default() -> Self {
        Self {
            max_retries: env_u64("IMAGINE_MAX_RETRIES")
                .map(|n| n as u32)
                .unwrap_or(DEFAULT_MAX_RETRIES),
            base_delay: Duration::from_millis(500),
        }
    }
}

impl RetryPolicy {
    /// Exponential backoff with up to 50% added jitter, capped at MAX_BACKOFF.
    fn backoff(&self, attempt: u32) -> Duration {
        let exp = self
            .base_delay
            .saturating_mul(2u32.saturating_pow(attempt))
            .min(MAX_BACKOFF);
        let jitter_frac = (jitter_seed() % 500) as f64 / 1000.0;
        exp.mul_f64(1.0 + jitter_frac).min(MAX_BACKOFF)
    }
}

fn jitter_seed() -> u32 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .subsec_nanos()
}

fn env_u64(name: &str) -> Option<u64> {
    std::env::var(name).ok().and_then(|v| v.trim().parse().ok())
}

pub struct OpenRouterClient {
    client: reqwest::Client,
    base_url: String,
    retry: RetryPolicy,
}

impl OpenRouterClient {
    /// Builds a client for `OPENROUTER_BASE_URL` (default: the public OpenRouter API).
    /// Request timeout: `IMAGINE_TIMEOUT_SECS` (default 180s).
    pub fn new(api_key: &str) -> Result<Self> {
        let base_url = std::env::var("OPENROUTER_BASE_URL")
            .ok()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());
        let timeout =
            Duration::from_secs(env_u64("IMAGINE_TIMEOUT_SECS").unwrap_or(DEFAULT_TIMEOUT_SECS));
        Self::with_options(api_key, &base_url, timeout, RetryPolicy::default())
    }

    pub fn with_options(
        api_key: &str,
        base_url: &str,
        timeout: Duration,
        retry: RetryPolicy,
    ) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        let mut auth = HeaderValue::from_str(&format!("Bearer {api_key}")).map_err(|_| {
            ImagineError::Auth("Invalid API key format (contains invalid characters)".into())
        })?;
        auth.set_sensitive(true);
        headers.insert(AUTHORIZATION, auth);
        headers.insert(
            "HTTP-Referer",
            HeaderValue::from_static("https://github.com/dipankar/imagine-cli"),
        );
        headers.insert("X-Title", HeaderValue::from_static("imagine-cli"));

        let client = reqwest::Client::builder()
            .default_headers(headers)
            .user_agent(concat!("imagine-cli/", env!("CARGO_PKG_VERSION")))
            .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
            .timeout(timeout)
            .build()?;

        Ok(Self {
            client,
            base_url: base_url.trim_end_matches('/').to_string(),
            retry,
        })
    }

    pub fn base_url(&self) -> &str {
        &self.base_url
    }

    /// Sends a request, retrying transient failures.
    ///
    /// * Idempotent requests (GET) retry on 429/502/503/504, timeouts and
    ///   connection failures.
    /// * Non-idempotent requests (POST chat/completions, which is billed) retry
    ///   only when the request certainly was not processed: 429 and failures to
    ///   connect. A 5xx or a timeout after sending may already have been charged.
    ///
    /// `Retry-After` (seconds) is honoured, capped at 60s.
    async fn send(
        &self,
        method: Method,
        url: &str,
        body: Option<&ChatCompletionRequest>,
    ) -> Result<Response> {
        let idempotent = method == Method::GET;
        let mut attempt = 0;
        loop {
            let mut req = self.client.request(method.clone(), url);
            if let Some(b) = body {
                req = req.json(b);
            }
            let can_retry = attempt < self.retry.max_retries;
            match req.send().await {
                Ok(resp) if resp.status().is_success() => return Ok(resp),
                Ok(resp) => {
                    let status = resp.status();
                    let retryable = status == StatusCode::TOO_MANY_REQUESTS
                        || (idempotent
                            && matches!(
                                status,
                                StatusCode::BAD_GATEWAY
                                    | StatusCode::SERVICE_UNAVAILABLE
                                    | StatusCode::GATEWAY_TIMEOUT
                            ));
                    if retryable && can_retry {
                        let wait =
                            retry_after(&resp).unwrap_or_else(|| self.retry.backoff(attempt));
                        tokio::time::sleep(wait).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(api_error(resp).await);
                }
                Err(e) => {
                    let retryable = e.is_connect() || (idempotent && e.is_timeout());
                    if retryable && can_retry {
                        tokio::time::sleep(self.retry.backoff(attempt)).await;
                        attempt += 1;
                        continue;
                    }
                    return Err(e.into());
                }
            }
        }
    }

    async fn get_json<T: serde::de::DeserializeOwned>(&self, url: &str) -> Result<T> {
        let resp = self.send(Method::GET, url, None).await?;
        Ok(resp.json().await?)
    }

    pub async fn fetch_models(&self) -> Result<Vec<RawModel>> {
        let url = format!("{}/models?output_modalities=image", self.base_url);
        let models_resp: ModelsResponse = self.get_json(&url).await?;
        Ok(models_resp.data)
    }

    pub async fn fetch_vlm_models(&self) -> Result<Vec<RawModel>> {
        let url = format!("{}/models", self.base_url);
        let models_resp: ModelsResponse = self.get_json(&url).await?;
        // Filter: accepts image input, outputs text, does NOT output image
        let vlms = models_resp
            .data
            .into_iter()
            .filter(|m| {
                let arch = m.architecture.as_ref();
                let inputs = arch.and_then(|a| a.input_modalities.as_ref());
                let outputs = arch.and_then(|a| a.output_modalities.as_ref());
                let has_image_input = inputs.is_some_and(|i| i.iter().any(|x| x == "image"));
                let has_text_output = outputs.is_some_and(|o| o.iter().any(|x| x == "text"));
                let has_image_output = outputs.is_some_and(|o| o.iter().any(|x| x == "image"));
                has_image_input && has_text_output && !has_image_output
            })
            .collect();
        Ok(vlms)
    }

    /// POST /chat/completions. Used for generation, editing and description.
    pub async fn chat_completion(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse> {
        let url = format!("{}/chat/completions", self.base_url);
        let resp = self.send(Method::POST, &url, Some(request)).await?;
        Ok(resp.json().await?)
    }

    /// Looks up the billed cost of a completion. OpenRouter may answer 404 for
    /// a few moments after the completion finishes, so 404 is retried briefly.
    /// Any failure yields `None`: cost lookup must never fail a paid generation.
    pub async fn get_generation_stats(&self, gen_id: &str) -> Option<GenerationStats> {
        let url = format!("{}/generation", self.base_url);
        for attempt in 0..3u32 {
            let resp = self
                .client
                .get(&url)
                .query(&[("id", gen_id)])
                .send()
                .await
                .ok()?;
            if resp.status() == StatusCode::NOT_FOUND && attempt < 2 {
                tokio::time::sleep(self.retry.base_delay * (attempt + 1)).await;
                continue;
            }
            if !resp.status().is_success() {
                return None;
            }
            return resp
                .json::<GenerationStatsResponse>()
                .await
                .ok()
                .and_then(|s| s.data);
        }
        None
    }

    /// Billed cost of a completion. The authoritative source is
    /// `GET /generation?id=` (`data.total_cost`, which also names the upstream
    /// provider); if that is unavailable, `usage.cost` from the response is used.
    pub async fn billed_cost(&self, response: &ChatCompletionResponse) -> BilledCost {
        let stats = match response.id.as_deref() {
            Some(id) => self.get_generation_stats(id).await,
            None => None,
        };
        let served_by = stats.as_ref().and_then(|s| s.provider_name.clone());
        if let Some(cost) = stats.as_ref().and_then(|s| s.total_cost) {
            return BilledCost {
                cost_usd: Some(cost),
                source: Some("generation_stats"),
                served_by,
            };
        }
        match response.usage.as_ref().and_then(|u| u.cost) {
            Some(cost) => BilledCost {
                cost_usd: Some(cost),
                source: Some("usage"),
                served_by,
            },
            None => BilledCost {
                served_by,
                ..Default::default()
            },
        }
    }

    /// GET /key: limits and usage for the current API key.
    pub async fn get_key(&self) -> Result<KeyResponse> {
        let url = format!("{}/key", self.base_url);
        self.get_json(&url).await
    }

    pub async fn fetch_model_endpoints(&self, canonical_slug: &str) -> Result<EndpointsResponse> {
        let url = format!("{}/models/{}/endpoints", self.base_url, canonical_slug);
        self.get_json(&url).await
    }

    pub async fn get_credits(&self) -> Result<CreditsResponse> {
        let url = format!("{}/credits", self.base_url);
        self.get_json(&url).await
    }
}

#[derive(Debug, Default, Clone, PartialEq)]
pub struct BilledCost {
    pub cost_usd: Option<f64>,
    pub source: Option<&'static str>,
    pub served_by: Option<String>,
}

/// Downloads an image returned as a URL rather than inline data. Uses a
/// separate client so the OpenRouter API key is never sent to another host.
pub async fn download_image(url: &str) -> Result<Vec<u8>> {
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(CONNECT_TIMEOUT_SECS))
        .timeout(Duration::from_secs(120))
        .build()?;
    let resp = client.get(url).send().await?;
    if !resp.status().is_success() {
        return Err(api_error(resp).await);
    }
    Ok(resp.bytes().await?.to_vec())
}

fn retry_after(resp: &Response) -> Option<Duration> {
    let secs: u64 = resp
        .headers()
        .get(RETRY_AFTER)?
        .to_str()
        .ok()?
        .trim()
        .parse()
        .ok()?;
    Some(Duration::from_secs(secs).min(MAX_BACKOFF))
}

/// Converts a non-success response into `ImagineError::Api`, extracting the
/// message from OpenRouter's `{"error": {"message": ...}}` envelope if present.
async fn api_error(resp: Response) -> ImagineError {
    let code = resp.status().as_u16();
    let body = resp.text().await.unwrap_or_default();
    ImagineError::Api {
        code,
        message: error_message_from_body(&body, code),
    }
}

pub(crate) fn error_message_from_body(body: &str, code: u16) -> String {
    let parsed = serde_json::from_str::<serde_json::Value>(body).ok();
    let msg = parsed.as_ref().and_then(|v| {
        v.pointer("/error/message")
            .or_else(|| v.get("message"))
            .and_then(|m| m.as_str())
            .map(str::to_string)
    });
    match msg {
        Some(m) if !m.is_empty() => m,
        _ if body.trim().is_empty() => StatusCode::from_u16(code)
            .ok()
            .and_then(|s| s.canonical_reason())
            .unwrap_or("Unknown error")
            .to_string(),
        _ => body.chars().take(500).collect(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::matchers::{method, path, query_param};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    fn client(server: &MockServer, max_retries: u32) -> OpenRouterClient {
        OpenRouterClient::with_options(
            "sk-test",
            &server.uri(),
            Duration::from_secs(5),
            RetryPolicy {
                max_retries,
                base_delay: Duration::from_millis(1),
            },
        )
        .unwrap()
    }

    fn credits_body() -> serde_json::Value {
        serde_json::json!({"data": {"total_credits": 10.0, "total_usage": 2.5}})
    }

    fn chat_request() -> ChatCompletionRequest {
        ChatCompletionRequest {
            model: "m".into(),
            messages: vec![],
            modalities: None,
            image_config: None,
            stream: None,
            seed: None,
            models: None,
            provider: None,
            response_format: None,
        }
    }

    #[test]
    fn parses_openrouter_error_envelope() {
        let body = r#"{"error":{"code":402,"message":"Insufficient credits"}}"#;
        assert_eq!(error_message_from_body(body, 402), "Insufficient credits");
        assert_eq!(error_message_from_body("", 503), "Service Unavailable");
        assert_eq!(error_message_from_body("plain text", 500), "plain text");
    }

    #[test]
    fn backoff_grows_and_is_capped() {
        let p = RetryPolicy {
            max_retries: 3,
            base_delay: Duration::from_millis(100),
        };
        let d0 = p.backoff(0);
        assert!(d0 >= Duration::from_millis(100) && d0 < Duration::from_millis(150));
        let d3 = p.backoff(3);
        assert!(d3 >= Duration::from_millis(800) && d3 < Duration::from_millis(1200));
        assert_eq!(p.backoff(30), MAX_BACKOFF);
    }

    #[tokio::test]
    async fn sends_auth_header_and_parses_credits() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .and(wiremock::matchers::header(
                "authorization",
                "Bearer sk-test",
            ))
            .respond_with(ResponseTemplate::new(200).set_body_json(credits_body()))
            .expect(1)
            .mount(&server)
            .await;
        let c = client(&server, 0).get_credits().await.unwrap();
        assert_eq!(c.data.total_credits, 10.0);
    }

    #[tokio::test]
    async fn get_retries_on_503_then_succeeds() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .respond_with(ResponseTemplate::new(503))
            .up_to_n_times(2)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .respond_with(ResponseTemplate::new(200).set_body_json(credits_body()))
            .mount(&server)
            .await;
        let c = client(&server, 3).get_credits().await.unwrap();
        assert_eq!(c.data.total_usage, 2.5);
        assert_eq!(server.received_requests().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn gives_up_after_max_retries_with_rate_limit_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .respond_with(
                ResponseTemplate::new(429).set_body_json(
                    serde_json::json!({"error": {"code": 429, "message": "slow down"}}),
                ),
            )
            .mount(&server)
            .await;
        let err = client(&server, 2).get_credits().await.unwrap_err();
        assert_eq!(err.code(), "RATE_LIMITED");
        assert_eq!(err.exit_code(), 5);
        assert!(err.to_string().contains("slow down"));
        assert_eq!(server.received_requests().await.unwrap().len(), 3);
    }

    #[tokio::test]
    async fn honours_retry_after_header() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .respond_with(ResponseTemplate::new(429).insert_header("retry-after", "1"))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .respond_with(ResponseTemplate::new(200).set_body_json(credits_body()))
            .mount(&server)
            .await;
        let start = std::time::Instant::now();
        client(&server, 1).get_credits().await.unwrap();
        assert!(start.elapsed() >= Duration::from_secs(1));
    }

    #[tokio::test]
    async fn post_is_not_retried_on_5xx() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .respond_with(ResponseTemplate::new(502))
            .mount(&server)
            .await;
        let err = client(&server, 3)
            .chat_completion(&chat_request())
            .await
            .unwrap_err();
        assert_eq!(err.code(), "API_ERROR");
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn post_is_retried_on_429() {
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .respond_with(ResponseTemplate::new(429))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"id": "gen-1"})),
            )
            .mount(&server)
            .await;
        let resp = client(&server, 3)
            .chat_completion(&chat_request())
            .await
            .unwrap();
        assert_eq!(resp.id.as_deref(), Some("gen-1"));
    }

    #[tokio::test]
    async fn unauthorized_maps_to_auth_error() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/credits"))
            .respond_with(ResponseTemplate::new(401).set_body_json(
                serde_json::json!({"error": {"code": 401, "message": "No auth credentials found"}}),
            ))
            .mount(&server)
            .await;
        let err = client(&server, 3).get_credits().await.unwrap_err();
        assert_eq!((err.code(), err.exit_code()), ("AUTH_ERROR", 2));
        assert_eq!(server.received_requests().await.unwrap().len(), 1);
    }

    #[tokio::test]
    async fn connection_refused_maps_to_network_error() {
        // Bind then drop a listener to get a port nothing listens on.
        let port = std::net::TcpListener::bind("127.0.0.1:0")
            .unwrap()
            .local_addr()
            .unwrap()
            .port();
        let c = OpenRouterClient::with_options(
            "k",
            &format!("http://127.0.0.1:{port}"),
            Duration::from_secs(2),
            RetryPolicy {
                max_retries: 1,
                base_delay: Duration::from_millis(1),
            },
        )
        .unwrap();
        let err = c.get_credits().await.unwrap_err();
        assert_eq!((err.code(), err.exit_code()), ("NETWORK_ERROR", 6));
    }

    #[tokio::test]
    async fn billed_cost_prefers_generation_stats() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .and(query_param("id", "gen-1"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "data": {"id": "gen-1", "total_cost": 0.039, "provider_name": "Google AI Studio"}
            })))
            .mount(&server)
            .await;
        let resp: ChatCompletionResponse = serde_json::from_value(serde_json::json!({
            "id": "gen-1",
            "usage": {"prompt_tokens": 10, "completion_tokens": 1290, "total_tokens": 1300, "cost": 0.0387}
        }))
        .unwrap();
        let billed = client(&server, 0).billed_cost(&resp).await;
        assert_eq!(billed.cost_usd, Some(0.039));
        assert_eq!(billed.source, Some("generation_stats"));
        assert_eq!(billed.served_by.as_deref(), Some("Google AI Studio"));
    }

    #[tokio::test]
    async fn billed_cost_retries_early_404_then_reads_stats() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .and(query_param("id", "gen-2"))
            .respond_with(ResponseTemplate::new(404))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .and(query_param("id", "gen-2"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(
                    serde_json::json!({"data": {"id": "gen-2", "total_cost": 0.04}}),
                ),
            )
            .mount(&server)
            .await;
        let resp: ChatCompletionResponse =
            serde_json::from_value(serde_json::json!({"id": "gen-2"})).unwrap();
        let billed = client(&server, 0).billed_cost(&resp).await;
        assert_eq!(billed.cost_usd, Some(0.04));
    }

    #[tokio::test]
    async fn billed_cost_falls_back_to_usage_cost() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let resp: ChatCompletionResponse =
            serde_json::from_value(serde_json::json!({"id": "gen-4", "usage": {"cost": 0.02}}))
                .unwrap();
        let billed = client(&server, 0).billed_cost(&resp).await;
        assert_eq!(
            (billed.cost_usd, billed.source),
            (Some(0.02), Some("usage"))
        );
    }

    #[tokio::test]
    async fn billed_cost_is_empty_when_nothing_is_known() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/generation"))
            .respond_with(ResponseTemplate::new(500))
            .mount(&server)
            .await;
        let resp: ChatCompletionResponse =
            serde_json::from_value(serde_json::json!({"id": "gen-3"})).unwrap();
        assert_eq!(
            client(&server, 0).billed_cost(&resp).await,
            BilledCost::default()
        );
    }

    #[tokio::test]
    async fn key_info_is_parsed() {
        let server = MockServer::start().await;
        Mock::given(method("GET"))
            .and(path("/key"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"data": {
                    "label": "sk-or-v1-au7...890", "limit": 100, "limit_remaining": 74.5,
                    "limit_reset": "monthly", "usage": 25.5, "is_free_tier": false
                }})),
            )
            .mount(&server)
            .await;
        let key = client(&server, 0).get_key().await.unwrap().data;
        assert_eq!((key.limit, key.limit_remaining), (Some(100.0), Some(74.5)));
        assert_eq!(key.is_free_tier, Some(false));
    }
}
