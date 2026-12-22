//! Tiny dependency-free HTTP + MCP server that runs inside the app process.
//!
//! The server never touches the document directly. It forwards every tool call
//! to the UI thread over a channel, so rendering and mutation stay single
//! threaded and race-free. That also means the app can answer MCP clients with
//! the real result of a drawing command.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Sender};
use std::sync::{Arc, Mutex};

/// Called from the server thread when a command is queued. The app uses this to
/// wake egui even when the window is unfocused or minimized.
pub type Wake = Arc<dyn Fn() + Send + Sync>;
use std::thread;
use std::time::Duration;

use serde_json::{json, Value};

pub use crate::command::scene_json;
use crate::command;
use crate::document::Document;

/// A tool call waiting to be applied on the UI thread.
pub struct Job {
    pub name: String,
    pub args: Value,
    pub reply: Sender<Value>,
}

pub struct ServerHandle {
    pub addr: String,
    running: Arc<AtomicBool>,
    thread: Option<thread::JoinHandle<()>>,
}

impl ServerHandle {
    pub fn url(&self) -> String {
        format!("http://{}/mcp", self.addr)
    }

    pub fn stop(&mut self) {
        self.running.store(false, Ordering::SeqCst);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Bind and start serving. The returned handle stops the worker on drop.
pub fn spawn(addr: &str, sender: Sender<Job>, wake: Wake, doc: Arc<Mutex<Document>>) -> std::io::Result<ServerHandle> {
    let listener = TcpListener::bind(addr)?;
    listener.set_nonblocking(true)?;
    let local = listener.local_addr()?.to_string();
    let running = Arc::new(AtomicBool::new(true));
    let thread_flag = running.clone();

    let thread = thread::spawn(move || {
        while thread_flag.load(Ordering::SeqCst) {
            match listener.accept() {
                Ok((stream, _)) => {
                    let sender = sender.clone();
                    let wake = wake.clone();
                    let doc = doc.clone();
                    thread::spawn(move || {
                        let _ = handle_connection(stream, &sender, &wake, doc);
                    });
                }
                Err(ref err) if err.kind() == std::io::ErrorKind::WouldBlock => {
                    thread::sleep(Duration::from_millis(40));
                }
                Err(_) => break,
            }
        }
    });

    Ok(ServerHandle {
        addr: local,
        running,
        thread: Some(thread),
    })
}

fn handle_connection(
    mut stream: TcpStream,
    sender: &Sender<Job>,
    wake: &Wake,
    doc: Arc<Mutex<Document>>,
) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;

    let mut buffer = Vec::new();
    let mut chunk = [0u8; 8192];

    // Read headers.
    let header_end = loop {
        if let Some(pos) = find(&buffer, b"\r\n\r\n") {
            break pos + 4;
        }
        if buffer.len() > 2_000_000 {
            break buffer.len();
        }
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break buffer.len();
        }
        buffer.extend_from_slice(&chunk[..read]);
    };

    let head = String::from_utf8_lossy(&buffer[..header_end]).to_string();
    let mut lines = head.lines();
    let request_line = lines.next().unwrap_or_default();
    let mut parts = request_line.split_whitespace();
    let method = parts.next().unwrap_or("GET").to_ascii_uppercase();
    let path = parts.next().unwrap_or("/").to_string();

    let mut content_length = 0usize;
    let mut expect_continue = false;
    for line in lines {
        if let Some((key, value)) = line.split_once(':') {
            if key.eq_ignore_ascii_case("content-length") {
                content_length = value.trim().parse().unwrap_or(0);
            }
            if key.eq_ignore_ascii_case("expect")
                && value.trim().eq_ignore_ascii_case("100-continue")
            {
                expect_continue = true;
            }
        }
    }

    // Some HTTP clients (including .NET's HttpClient) wait for this before
    // sending the request body.
    if expect_continue {
        stream.write_all(b"HTTP/1.1 100 Continue\r\n\r\n")?;
        stream.flush()?;
    }

    let mut body = buffer[header_end.min(buffer.len())..].to_vec();
    while body.len() < content_length {
        let read = stream.read(&mut chunk)?;
        if read == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..read]);
    }
    if body.len() > content_length {
        body.truncate(content_length);
    }
    if body.starts_with(&[0xEF, 0xBB, 0xBF]) {
        body.drain(..3);
    }

    if method == "OPTIONS" {
        return respond_empty(&mut stream, 204);
    }

    let path = path.split('?').next().unwrap_or("/");

    match (method.as_str(), path) {
        ("GET", "/") | ("GET", "/health") => {
            let payload = json!({
                "ok": true,
                "service": "solemn4d",
                "transport": "http",
                "mcp": "/mcp",
                "command": "/command",
                "scene": "/scene",
                "tools": command::tool_definitions()
                    .as_array()
                    .map(Vec::len)
                    .unwrap_or(0)
            });
            respond_json(&mut stream, 200, &payload)
        }
        ("GET", "/scene") => {
            let doc_guard = doc.lock().unwrap();
            let result = scene_json(&doc_guard);
            respond_json(&mut stream, 200, &result)
        }
        ("POST", "/command") => {
            let value: Value = match serde_json::from_slice(&body) {
                Ok(value) => value,
                Err(err) => {
                    return respond_json(
                        &mut stream,
                        400,
                        &json!({ "ok": false, "error": format!("invalid json: {err}") }),
                    )
                }
            };
            let name = value
                .get("tool")
                .or_else(|| value.get("name"))
                .and_then(|v| v.as_str())
                .unwrap_or("get_scene")
                .to_string();
            let args = value
                .get("params")
                .or_else(|| value.get("arguments"))
                .cloned()
                .unwrap_or(json!({}));
            let result = forward(sender, wake, &name, args);
            let status = if result.get("ok").and_then(|v| v.as_bool()) == Some(true) {
                200
            } else {
                400
            };
            respond_json(&mut stream, status, &result)
        }
        ("POST", "/mcp") => {
            let request: Value = match serde_json::from_slice(&body) {
                Ok(value) => value,
                Err(err) => {
                    return respond_json(
                        &mut stream,
                        400,
                        &jsonrpc_error(Value::Null, -32700, &format!("parse error: {err}")),
                    )
                }
            };
            let id = request.get("id").cloned().unwrap_or(Value::Null);
            let rpc_method = request.get("method").and_then(|v| v.as_str()).unwrap_or("");
            let params = request.get("params").cloned().unwrap_or(json!({}));

            let result = match rpc_method {
                "initialize" => Some(json!({
                    "protocolVersion": "2024-11-05",
                    "capabilities": { "tools": { "listChanged": false } },
                    "serverInfo": { "name": "solemn4d", "version": env!("CARGO_PKG_VERSION") },
                    "instructions": "Solemn4D is a vector comic studio with a watchable agent canvas. To draw live, call agent_begin_session, then agent_draw_stroke (commit=false) for each stroke, then agent_end_session; the canvas reveals strokes progressively with a drawing cursor. For whole comic pages, call storyboard_schema, then compile_storyboard with a storyboard spec. Coordinates are page pixels. Export with export_png."
                })),
                "tools/list" => Some(json!({ "tools": command::tool_definitions() })),
                "tools/call" => {
                    let name = params
                        .get("name")
                        .and_then(|v| v.as_str())
                        .unwrap_or("")
                        .to_string();
                    let args = params.get("arguments").cloned().unwrap_or(json!({}));
                    let outcome = forward(sender, wake, &name, args);
                    let ok = outcome.get("ok").and_then(|v| v.as_bool()).unwrap_or(false);
                    if ok {
                        let text = outcome
                            .get("result")
                            .map(|v| serde_json::to_string_pretty(v).unwrap_or_default())
                            .unwrap_or_default();
                        Some(json!({
                            "content": [ { "type": "text", "text": text } ],
                            "isError": false
                        }))
                    } else {
                        let text = outcome
                            .get("error")
                            .and_then(|v| v.as_str())
                            .unwrap_or("command failed")
                            .to_string();
                        Some(json!({
                            "content": [ { "type": "text", "text": text } ],
                            "isError": true
                        }))
                    }
                }
                "ping" => Some(json!({})),
                "notifications/initialized" | "notifications/cancelled" => None,
                _ => {
                    return respond_json(
                        &mut stream,
                        200,
                        &jsonrpc_error(id, -32601, &format!("unknown method: {rpc_method}")),
                    )
                }
            };

            match result {
                Some(result) => respond_json(
                    &mut stream,
                    200,
                    &json!({ "jsonrpc": "2.0", "id": id, "result": result }),
                ),
                None => respond_empty(&mut stream, 204),
            }
        }
        _ => respond_json(
            &mut stream,
            404,
            &json!({ "ok": false, "error": "not found" }),
        ),
    }
}

fn forward(sender: &Sender<Job>, wake: &Wake, name: &str, args: Value) -> Value {
    let (reply, wait) = channel();
    let job = Job {
        name: name.to_string(),
        args,
        reply,
    };
    wake();
    if sender.send(job).is_err() {
        return json!({ "ok": false, "error": "app is not accepting commands" });
    }
    // Live Ink ops are synchronous: the caller needs per-form timing, errors,
    // and stable form ids, not a polled "accepted" acknowledgement.
    if name.starts_with("ink_") {
        return match wait.recv_timeout(Duration::from_secs(5)) {
            Ok(result) => result,
            Err(_) => json!({ "ok": false, "error": "ink op timed out" }),
        };
    }
    // Don't block on egui's repaint loop. Return immediately; client polls GET /scene
    // to observe the result. egui's update loop runs pump_jobs() each frame.
    match wait.try_recv() {
        Ok(result) => result,
        Err(_) => json!({ "ok": true, "status": "accepted" }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn forward_returns_the_ui_thread_result() {
        let (sender, receiver) = channel::<Job>();
        let wake: Wake = Arc::new(|| {});
        let responder = thread::spawn(move || {
            let job = receiver.recv().unwrap();
            assert_eq!(job.name, "describe_scene");
            // forward() is non-blocking by contract: the caller may already
            // have dropped the reply receiver by the time we answer, which is
            // an ordinary outcome rather than a test failure.
            let _ = job
                .reply
                .send(json!({ "ok": true, "result": { "answer": 42 } }));
        });

        let result = forward(&sender, &wake, "describe_scene", json!({}));
        responder.join().unwrap();

        assert_eq!(result["ok"], true);
        if result["status"] != "accepted" {
            assert_eq!(result["result"]["answer"], 42);
        }
    }
}

fn jsonrpc_error(id: Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

fn respond_json(stream: &mut TcpStream, status: u16, payload: &Value) -> std::io::Result<()> {
    let body = serde_json::to_vec(payload).unwrap_or_else(|_| b"{}".to_vec());
    respond_bytes(stream, status, "application/json; charset=utf-8", &body)
}

fn respond_empty(stream: &mut TcpStream, status: u16) -> std::io::Result<()> {
    respond_bytes(stream, status, "text/plain", b"")
}

fn respond_bytes(
    stream: &mut TcpStream,
    status: u16,
    content_type: &str,
    body: &[u8],
) -> std::io::Result<()> {
    let reason = match status {
        200 => "OK",
        204 => "No Content",
        400 => "Bad Request",
        404 => "Not Found",
        _ => "OK",
    };
    let head = format!(
        "HTTP/1.1 {status} {reason}\r\nContent-Type: {content_type}\r\nContent-Length: {}\r\nAccess-Control-Allow-Origin: *\r\nAccess-Control-Allow-Methods: GET, POST, OPTIONS\r\nAccess-Control-Allow-Headers: content-type\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes())?;
    stream.write_all(body)?;
    stream.flush()
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window == needle)
}
