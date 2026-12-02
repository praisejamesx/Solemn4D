use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};

/// Minimal, model-agnostic MCP bridge request.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpRequest {
    pub tool: String,
    pub params: serde_json::Value,
}

/// Expected bridge response.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct McpResponse {
    pub ok: bool,
    pub result: serde_json::Value,
    pub error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct McpClient {
    pub endpoint: String,
}

impl McpClient {
    pub fn new(endpoint: impl Into<String>) -> Self {
        Self {
            endpoint: endpoint.into(),
        }
    }

    /// Send a tool request to the bridge and parse the response.
    pub fn call(&self, request: &McpRequest) -> Result<McpResponse> {
        let client = reqwest::blocking::Client::new();
        let response = client
            .post(self.endpoint.as_str())
            .json(request)
            .send()
            .context("MCP request failed")?;

        let parsed = response
            .json::<McpResponse>()
            .context("MCP response parse failed")?;

        Ok(parsed)
    }

    /// Cheap liveness check. Any 2xx response counts as healthy.
    pub fn health(&self) -> bool {
        reqwest::blocking::get(self.endpoint.as_str())
            .map(|response| response.status().is_success())
            .unwrap_or(false)
    }
}
