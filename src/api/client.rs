use crate::api::types::*;
use crate::errors::{ImagineError, Result};
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, CONTENT_TYPE};

pub struct OpenRouterClient {
    client: reqwest::Client,
    api_key: String,
    base_url: String,
}

impl OpenRouterClient {
    pub fn new(api_key: &str) -> Result<Self> {
        let mut headers = HeaderMap::new();
        headers.insert(CONTENT_TYPE, HeaderValue::from_static("application/json"));
        headers.insert(
            AUTHORIZATION,
            HeaderValue::from_str(&format!("Bearer {api_key}"))
                .map_err(|e| ImagineError::Auth(format!("Invalid API key format: {e}")))?,
        );
        headers.insert(
            "HTTP-Referer",
            HeaderValue::from_static("https://github.com/dipankar/imagine-api"),
        );
        headers.insert(
            "X-Title",
            HeaderValue::from_static("imagine-cli"),
        );

        let client = reqwest::Client::builder()
            .default_headers(headers)
            .timeout(std::time::Duration::from_secs(120))
            .build()?;

        Ok(Self {
            client,
            api_key: api_key.to_string(),
            base_url: "https://openrouter.ai/api/v1".to_string(),
        })
    }

    pub async fn fetch_models(&self) -> Result<Vec<RawModel>> {
        let url = format!("{}/models?output_modalities=image", self.base_url);
        let resp = self.client.get(&url).send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ImagineError::Api {
                code: status,
                message: body,
            });
        }

        let models_resp: ModelsResponse = resp.json().await?;
        Ok(models_resp.data)
    }

    pub async fn fetch_vlm_models(&self) -> Result<Vec<RawModel>> {
        let url = format!("{}/models", self.base_url);
        let resp = self.client.get(&url).send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ImagineError::Api {
                code: status,
                message: body,
            });
        }

        let models_resp: ModelsResponse = resp.json().await?;
        // Filter: accepts image input, outputs text, does NOT output image
        let vlms = models_resp
            .data
            .into_iter()
            .filter(|m| {
                let arch = m.architecture.as_ref();
                let inputs = arch.and_then(|a| a.input_modalities.as_ref());
                let outputs = arch.and_then(|a| a.output_modalities.as_ref());
                let has_image_input = inputs.map_or(false, |i| i.iter().any(|x| x == "image"));
                let has_text_output = outputs.map_or(false, |o| o.iter().any(|x| x == "text"));
                let has_image_output = outputs.map_or(false, |o| o.iter().any(|x| x == "image"));
                has_image_input && has_text_output && !has_image_output
            })
            .collect();
        Ok(vlms)
    }

    pub async fn chat_completion(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse> {
        let url = format!("{}/chat/completions", self.base_url);
        let resp = self.client.post(&url).json(request).send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ImagineError::Api {
                code: status,
                message: body,
            });
        }

        let completion: ChatCompletionResponse = resp.json().await?;
        Ok(completion)
    }

    pub async fn generate_image(
        &self,
        request: &ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse> {
        let url = format!("{}/chat/completions", self.base_url);
        let resp = self.client.post(&url).json(request).send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ImagineError::Api {
                code: status,
                message: body,
            });
        }

        let completion: ChatCompletionResponse = resp.json().await?;
        Ok(completion)
    }

    pub async fn get_generation_stats(&self, gen_id: &str) -> Result<Option<GenerationStats>> {
        let url = format!("{}/generation?id={}", self.base_url, gen_id);
        let resp = self.client.get(&url).send().await?;

        if !resp.status().is_success() {
            return Ok(None);
        }

        let stats: GenerationStatsResponse = resp.json().await?;
        Ok(stats.data)
    }

    pub async fn fetch_model_endpoints(&self, canonical_slug: &str) -> Result<EndpointsResponse> {
        let url = format!("{}/models/{}/endpoints", self.base_url, canonical_slug);
        let resp = self.client.get(&url).send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ImagineError::Api {
                code: status,
                message: body,
            });
        }

        let endpoints: EndpointsResponse = resp.json().await?;
        Ok(endpoints)
    }

    pub async fn get_credits(&self) -> Result<CreditsResponse> {
        let url = format!("{}/credits", self.base_url);
        let resp = self.client.get(&url).send().await?;

        if !resp.status().is_success() {
            let status = resp.status().as_u16();
            let body = resp.text().await.unwrap_or_default();
            return Err(ImagineError::Api {
                code: status,
                message: body,
            });
        }

        let credits: CreditsResponse = resp.json().await?;
        Ok(credits)
    }
}
