mod runner;
mod tools;

use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ServerCapabilities, ServerInfo};
use rmcp::{tool, tool_handler, tool_router, ServerHandler, ServiceExt};

use tools::*;

#[derive(Debug, Clone)]
pub struct ImagineServer {
    tool_router: ToolRouter<Self>,
}

impl Default for ImagineServer {
    fn default() -> Self {
        Self::new()
    }
}

#[tool_router(router = tool_router)]
impl ImagineServer {
    pub fn new() -> Self {
        Self {
            tool_router: Self::tool_router(),
        }
    }

    #[tool(
        name = "imagine_models_list",
        description = "List available AI models. Use type='image' for image generation models, type='vlm' for vision/analysis models, type='all' for both."
    )]
    async fn models_list(
        &self,
        Parameters(params): Parameters<ModelsListParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec!["models".to_string(), "list".to_string()];
        args.push(format!(
            "--type={}",
            params.r#type.as_deref().unwrap_or("image")
        ));
        if let Some(ref sort) = params.sort {
            args.push(format!("--sort={sort}"));
        }
        if let Some(ref cap) = params.capability {
            args.push(format!("--capability={cap}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_models_search",
        description = "Search models by name, ID, or description."
    )]
    async fn models_search(
        &self,
        Parameters(params): Parameters<ModelsSearchParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec![
            "models".to_string(),
            "search".to_string(),
            params.query.clone(),
        ];
        if let Some(ref t) = params.r#type {
            args.push(format!("--type={t}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_models_info",
        description = "Get detailed model info: pricing, capabilities, strengths, use cases, search keywords, and live performance."
    )]
    async fn models_info(
        &self,
        Parameters(params): Parameters<ModelsInfoParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let args = vec![
            "models".to_string(),
            "info".to_string(),
            params.model_id.clone(),
        ];
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_cost",
        description = "Estimate image generation cost before committing. Returns estimated cost in USD with breakdown."
    )]
    async fn cost(
        &self,
        Parameters(params): Parameters<CostParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec!["cost".to_string(), params.model_id.clone()];
        if let Some(ref ar) = params.aspect_ratio {
            args.push(format!("--aspect-ratio={ar}"));
        }
        if let Some(ref s) = params.size {
            args.push(format!("--size={s}"));
        }
        if let Some(ref p) = params.prompt {
            args.push(format!("--prompt={p}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_generate",
        description = "Generate an image from a text prompt. Returns file path, cost, and metadata. Call imagine_cost first."
    )]
    async fn generate(
        &self,
        Parameters(params): Parameters<GenerateParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec![
            "generate".to_string(),
            format!("--prompt={}", params.prompt),
        ];
        if let Some(ref m) = params.model {
            args.push(format!("--model={m}"));
        }
        if let Some(ref ar) = params.aspect_ratio {
            args.push(format!("--aspect-ratio={ar}"));
        }
        if let Some(ref s) = params.size {
            args.push(format!("--size={s}"));
        }
        if let Some(ref o) = params.output {
            args.push(format!("--output={o}"));
        }
        if let Some(seed) = params.seed {
            args.push(format!("--seed={seed}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_edit",
        description = "Edit an existing image using AI with text instructions. Model must support image input."
    )]
    async fn edit(
        &self,
        Parameters(params): Parameters<EditParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec![
            "edit".to_string(),
            format!("--input={}", params.input),
            format!("--prompt={}", params.prompt),
        ];
        if let Some(ref m) = params.model {
            args.push(format!("--model={m}"));
        }
        if let Some(ref ar) = params.aspect_ratio {
            args.push(format!("--aspect-ratio={ar}"));
        }
        if let Some(ref s) = params.size {
            args.push(format!("--size={s}"));
        }
        if let Some(ref o) = params.output {
            args.push(format!("--output={o}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_describe",
        description = "Analyze/describe an image using a Vision Language Model. Returns text analysis."
    )]
    async fn describe(
        &self,
        Parameters(params): Parameters<DescribeParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec!["describe".to_string(), format!("--input={}", params.input)];
        if let Some(ref p) = params.prompt {
            args.push(format!("--prompt={p}"));
        }
        if let Some(ref m) = params.model {
            args.push(format!("--model={m}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_credits",
        description = "Check remaining OpenRouter API credits. Returns total, usage, and remaining balance in USD."
    )]
    async fn credits(&self) -> Result<CallToolResult, rmcp::ErrorData> {
        runner::run_imagine_owned(&["credits".to_string()]).await
    }

    #[tool(
        name = "imagine_history",
        description = "View past generations. action='last' for most recent, action='stats' for cost statistics."
    )]
    async fn history(
        &self,
        Parameters(params): Parameters<HistoryParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec!["history".to_string()];
        if let Some(ref action) = params.action {
            args.push(action.clone());
        }
        if let Some(limit) = params.limit {
            args.push(format!("--limit={limit}"));
        }
        if let Some(ref m) = params.model {
            args.push(format!("--model={m}"));
        }
        runner::run_imagine_owned(&args).await
    }

    #[tool(
        name = "imagine_examples",
        description = "Browse curated prompt examples by model family. Shows proven prompts with source URLs from official docs, Reddit, and community galleries. Use to find high-quality prompts before generating."
    )]
    async fn examples(
        &self,
        Parameters(params): Parameters<ExamplesParams>,
    ) -> Result<CallToolResult, rmcp::ErrorData> {
        let mut args = vec!["examples".to_string()];
        if let Some(ref family) = params.family {
            args.push(family.clone());
        }
        if let Some(ref tag) = params.tag {
            args.push(format!("--tag={tag}"));
        }
        if let Some(ref cat) = params.category {
            args.push(format!("--category={cat}"));
        }
        if params.random.unwrap_or(false) {
            args.push("--random".to_string());
        }
        runner::run_imagine_owned(&args).await
    }
}

#[tool_handler(router = self.tool_router)]
impl ServerHandler for ImagineServer {
    fn get_info(&self) -> ServerInfo {
        ServerInfo {
            instructions: Some(
                "Image generation, editing, and vision analysis tools powered by OpenRouter. \
                 Use imagine_models_list to discover models, imagine_cost to estimate costs, \
                 imagine_generate to create images, imagine_edit to modify images, \
                 and imagine_describe to analyze images with VLMs."
                    .into(),
            ),
            capabilities: ServerCapabilities::builder().enable_tools().build(),
            ..Default::default()
        }
    }
}

pub async fn run_server() -> crate::errors::Result<()> {
    let server = ImagineServer::new();
    let service = server
        .serve(rmcp::transport::io::stdio())
        .await
        .map_err(|e| crate::errors::ImagineError::Config(format!("MCP server error: {e}")))?;
    service
        .waiting()
        .await
        .map_err(|e| crate::errors::ImagineError::Config(format!("MCP server error: {e}")))?;
    Ok(())
}
