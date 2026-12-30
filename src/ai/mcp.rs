//! MCP server for any AI program that supports it, started with `oxanva mcp`.

use crate::ai::activity::HEARTBEAT;
use crate::ai::live;
use crate::ai::tools::{ToolOutput, Toolbox, definitions};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use rmcp::model::{
    CallToolRequestParams, CallToolResponse, CallToolResult, ContentBlock, Implementation,
    ListToolsResult, PaginatedRequestParams, ServerCapabilities, ServerConfig, Tool,
    ToolAnnotations,
};
use rmcp::service::RequestContext;
use rmcp::{ErrorData, RoleServer, ServerHandler, ServiceExt};
use serde_json::Value;
use std::sync::{Arc, Mutex, PoisonError};

const INSTRUCTIONS: &str = "Oxanva is a program for designing interfaces of games, websites and mobile apps. When \
its window is open, your changes appear there live and the user can edit them. Without a window you work on a project in \
memory; save it with save_project. Start with get_document. Build screens from simple, clearly named items, use stacks \
for rows and lists, palette colors and components for what repeats, anchors so that screens fit other sizes, and check the result with render_preview.";

struct Server {
    /// Used while no editor window is open.
    local: Toolbox,
    client: Client,
}

/// Name of the program that uses this server, once it is known.
#[derive(Clone, Default)]
struct Client(Arc<Mutex<Option<String>>>);

impl Client {
    fn name(&self) -> Option<String> {
        self.0
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
    }

    /// Remembers who asks and returns the name.
    fn note(&self, context: &RequestContext<RoleServer>) -> String {
        let info = context.client_info();
        let mut name = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(info) = info {
            *name = Some(info.name);
        }
        name.clone().unwrap_or_default()
    }

    /// Lets the editor know that the program is there, for as long as this
    /// process runs. The editor may also be opened later.
    fn keep_greeting(self) {
        loop {
            if let Some(name) = self.name() {
                live::greet_editor(&name);
            }
            std::thread::sleep(HEARTBEAT);
        }
    }
}

fn run(local: &Toolbox, client: &str, name: &str, args: Value) -> Result<ToolOutput, String> {
    if let Some(result) = live::call_editor(client, name, &args) {
        return result;
    }
    local.call(name, args)
}

impl ServerHandler for Server {
    fn get_info(&self) -> ServerConfig {
        ServerConfig::new(ServerCapabilities::builder().enable_tools().build())
            .with_server_info(Implementation::new("oxanva", env!("CARGO_PKG_VERSION")))
            .with_instructions(INSTRUCTIONS)
    }

    async fn list_tools(
        &self,
        _request: Option<PaginatedRequestParams>,
        context: RequestContext<RoleServer>,
    ) -> Result<ListToolsResult, ErrorData> {
        let client = self.client.note(&context);
        // Every program asks for the tools first, so the editor shows it at once.
        tokio::task::spawn_blocking(move || live::greet_editor(&client));
        let tools = definitions().into_iter().map(|def| {
            let schema = match def.input {
                Value::Object(map) => map,
                _ => Default::default(),
            };
            let destructive = def.name == "delete_items" || def.uses_files;
            let hints = ToolAnnotations::new()
                .read_only(def.read_only)
                .destructive(destructive)
                .open_world(false);
            Tool::new(def.name, def.description, Arc::new(schema)).with_annotations(hints)
        });
        Ok(ListToolsResult::with_all_items(tools.collect()))
    }

    async fn call_tool(
        &self,
        request: CallToolRequestParams,
        context: RequestContext<RoleServer>,
    ) -> Result<CallToolResponse, ErrorData> {
        let client = self.client.note(&context);
        let local = self.local.clone();
        let args = request.arguments.map_or(Value::Null, Value::Object);
        // Rendering and the connection to the editor block, so they run on their own thread.
        let result = tokio::task::spawn_blocking(move || run(&local, &client, &request.name, args))
            .await
            .unwrap_or_else(|e| Err(format!("the tool crashed: {e}")));
        Ok(match result {
            Ok(out) => {
                let mut content = vec![ContentBlock::text(out.text)];
                content.extend(
                    out.png
                        .map(|p| ContentBlock::image(BASE64_STANDARD.encode(p), "image/png")),
                );
                CallToolResult::success(content).into()
            }
            Err(e) => CallToolResult::error(vec![ContentBlock::text(e)]).into(),
        })
    }
}

/// Serves MCP on standard input and output until the client disconnects.
pub fn serve() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let local = Toolbox::in_memory();
    let client = Client::default();
    let greeter = client.clone();
    // Without greetings only the display in the editor is missing.
    if let Err(e) = std::thread::Builder::new()
        .name("greeter".into())
        .spawn(move || greeter.keep_greeting())
    {
        log::warn!("could not start the greetings: {e}");
    }
    runtime.block_on(async {
        let service = Server { local, client }
            .serve(rmcp::transport::stdio())
            .await
            .map_err(|e| format!("MCP: {e}"))?;
        service.waiting().await.map_err(|e| format!("MCP: {e}"))?;
        Ok(())
    })
}
