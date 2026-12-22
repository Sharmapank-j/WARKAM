//! MCP (Model Context Protocol) JSON-RPC 2.0 server and codec routed strictly through
//! `ToolExecutor` + `PermissionEngine` (no sandbox bypass).

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use std::io::{BufRead, Write};
use std::path::PathBuf;
use warkam_core::{PermissionScope, Result, CURRENT_VERSION};

use crate::registry::CapabilityGraph;
use crate::tools::ToolExecutor;

pub const MCP_PROTOCOL_VERSION: &str = "2024-11-05";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpRequest {
    pub jsonrpc: String,
    pub id: Option<Value>,
    pub method: String,
    pub params: Option<Value>,
}

impl McpRequest {
    pub fn list_tools(id: u64) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id: Some(Value::from(id)),
            method: "tools/list".to_string(),
            params: None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct McpResponse {
    pub jsonrpc: String,
    pub id: Value,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result: Option<Value>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<Value>,
}

impl McpResponse {
    pub fn ok(id: Value, result: Value) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: Some(result),
            error: None,
        }
    }

    pub fn err(id: Value, code: i32, message: impl Into<String>) -> Self {
        Self {
            jsonrpc: "2.0".to_string(),
            id,
            result: None,
            error: Some(json!({"code": code, "message": message.into()})),
        }
    }
}

/// Permission-bounded stdio MCP server exposing WARKAM's registered capabilities.
#[derive(Debug, Clone)]
pub struct McpServer {
    pub graph: CapabilityGraph,
    pub executor: ToolExecutor,
    pub workspace_root: PathBuf,
    pub granted_permissions: Vec<PermissionScope>,
}

impl McpServer {
    pub fn new(
        graph: CapabilityGraph,
        executor: ToolExecutor,
        workspace_root: PathBuf,
        granted_permissions: Vec<PermissionScope>,
    ) -> Self {
        Self {
            graph,
            executor,
            workspace_root,
            granted_permissions,
        }
    }

    /// Processes a single JSON-RPC 2.0 request and returns `None` for notifications.
    pub fn handle_request(&self, req: McpRequest) -> Option<McpResponse> {
        if req.jsonrpc != "2.0" {
            let id = req.id.unwrap_or(Value::Null);
            return Some(McpResponse::err(
                id,
                -32600,
                "invalid JSON-RPC version; expected 2.0",
            ));
        }

        // Notifications omit `id` and expect no reply.
        let id = req.id?;

        let response = match req.method.as_str() {
            "initialize" => McpResponse::ok(
                id,
                json!({
                    "protocolVersion": MCP_PROTOCOL_VERSION,
                    "capabilities": { "tools": {} },
                    "serverInfo": {
                        "name": "warkam",
                        "version": CURRENT_VERSION,
                    }
                }),
            ),
            "ping" => McpResponse::ok(id, json!({})),
            "tools/list" => {
                let tools: Vec<Value> = self
                    .graph
                    .list()
                    .iter()
                    .map(|m| {
                        json!({
                            "name": m.id,
                            "description": m.description,
                            "inputSchema": m.input_schema,
                        })
                    })
                    .collect();
                McpResponse::ok(id, json!({ "tools": tools }))
            }
            "tools/call" => self.handle_tool_call(id, req.params.unwrap_or_else(|| json!({}))),
            other => McpResponse::err(id, -32601, format!("method not found: {other}")),
        };
        Some(response)
    }

    fn handle_tool_call(&self, id: Value, params: Value) -> McpResponse {
        let Some(name) = params.get("name").and_then(Value::as_str) else {
            return McpResponse::err(id, -32602, "tools/call requires string 'name'");
        };
        if self.graph.get(name).is_none() {
            return McpResponse::err(id, -32602, format!("unknown capability '{name}'"));
        }
        let args = params
            .get("arguments")
            .cloned()
            .unwrap_or_else(|| json!({}));

        match self
            .executor
            .execute(name, &args, &self.workspace_root, &self.granted_permissions)
        {
            Ok(res) => McpResponse::ok(
                id,
                json!({
                    "isError": false,
                    "content": [{
                        "type": "text",
                        "text": serde_json::to_string(&res.output).unwrap_or_else(|_| "{}".to_string())
                    }],
                    "evidenceDigest": res.evidence_digest,
                }),
            ),
            Err(err) => McpResponse::ok(
                id,
                json!({
                    "isError": true,
                    "content": [{
                        "type": "text",
                        "text": err.to_string()
                    }],
                }),
            ),
        }
    }

    /// Processes a raw JSON-RPC line from stdin and returns a serialized response line if any.
    pub fn handle_line(&self, line: &str) -> Option<String> {
        let trimmed = line.trim().trim_start_matches('\u{feff}');
        if trimmed.is_empty() {
            return None;
        }
        let resp = match serde_json::from_str::<McpRequest>(trimmed) {
            Ok(req) => self.handle_request(req)?,
            Err(e) => McpResponse::err(Value::Null, -32700, format!("parse error: {e}")),
        };
        serde_json::to_string(&resp).ok()
    }

    /// Blocking stdio transport loop for MCP clients (flushes after every response line).
    pub fn serve_stdio(&self) -> Result<()> {
        let stdin = std::io::stdin();
        let stdout = std::io::stdout();
        let mut out = stdout.lock();
        for line in stdin.lock().lines() {
            let line = line?;
            if let Some(reply) = self.handle_line(&line) {
                writeln!(out, "{reply}")?;
                out.flush()?;
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use warkam_security::{EmergencyStop, PermissionEngine, ProtectedPolicyKernel};

    fn test_server(root: PathBuf) -> McpServer {
        let engine = PermissionEngine::new(ProtectedPolicyKernel::default(), EmergencyStop::new());
        let perms = vec![PermissionScope::FsRead(root.clone())];
        McpServer::new(
            CapabilityGraph::with_builtins(),
            ToolExecutor::new(engine),
            root,
            perms,
        )
    }

    #[test]
    fn mcp_initialize_list_call_and_block_escape() {
        let dir = std::env::temp_dir().join(format!("warkam_mcp_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&dir).unwrap();
        let srv = test_server(dir.clone());

        let init = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":1,"method":"initialize"}"#)
            .unwrap();
        let init_v: Value = serde_json::from_str(&init).unwrap();
        assert_eq!(init_v["result"]["protocolVersion"], MCP_PROTOCOL_VERSION);

        // Notifications return no reply.
        assert!(srv
            .handle_line(r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#)
            .is_none());

        let list = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":2,"method":"tools/list"}"#)
            .unwrap();
        let list_v: Value = serde_json::from_str(&list).unwrap();
        assert!(list_v["result"]["tools"].as_array().unwrap().len() >= 10);

        let math = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":3,"method":"tools/call","params":{"name":"compute.eval_math","arguments":{"expr":"6 * 7"}}}"#)
            .unwrap();
        let math_v: Value = serde_json::from_str(&math).unwrap();
        assert_eq!(math_v["result"]["isError"], false);
        assert!(math_v["result"]["content"][0]["text"]
            .as_str()
            .unwrap()
            .contains("42"));

        // Path traversal through MCP must still be denied by PermissionEngine/PathGuard.
        let esc = srv
            .handle_line(r#"{"jsonrpc":"2.0","id":4,"method":"tools/call","params":{"name":"fs.read","arguments":{"path":"../../etc/passwd"}}}"#)
            .unwrap();
        let esc_v: Value = serde_json::from_str(&esc).unwrap();
        assert_eq!(esc_v["result"]["isError"], true);

        let _ = std::fs::remove_dir_all(&dir);
    }
}
