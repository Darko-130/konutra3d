//! Streamable HTTP on this computer only.

use crate::protocol::{
    HEADER_MISMATCH, METHOD_NOT_FOUND, PARSE_ERROR, Server, Tools, error, modern_version,
};
use base64::{Engine, prelude::BASE64_STANDARD};
use serde_json::Value;
use std::{
    io::{self, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};
use tiny_http::{Header, Method, Request, Response};

const PATH: &str = "/mcp";
/// Agents may send several calls at once.
const WORKERS: usize = 4;
const LARGEST_MESSAGE: u64 = 1 << 20;

pub fn url(port: u16) -> String {
    format!("http://127.0.0.1:{port}{PATH}")
}

/// Accepts connections until it is dropped.
pub struct Running {
    http: Arc<tiny_http::Server>,
    stop: Arc<AtomicBool>,
    port: u16,
}

impl Running {
    pub fn port(&self) -> u16 {
        self.port
    }
}

impl Drop for Running {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for _ in 0..WORKERS {
            self.http.unblock();
        }
    }
}

/// Starts in the background. Port 0 picks a free one.
pub fn start<T: Tools + 'static>(server: Server<T>, port: u16) -> io::Result<Running> {
    let http = tiny_http::Server::http((Ipv4Addr::LOCALHOST, port)).map_err(io::Error::other)?;
    let port = http.server_addr().to_ip().map_or(port, |a| a.port());
    let http = Arc::new(http);
    let server = Arc::new(server);
    let stop = Arc::new(AtomicBool::new(false));
    for _ in 0..WORKERS {
        let (http, server, stop) = (http.clone(), server.clone(), stop.clone());
        thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                if let Ok(mut request) = http.recv() {
                    let (status, body) = respond(&server, &mut request, port);
                    // The agent may be gone by now.
                    let _ = request.respond(response(status, body));
                }
            }
        });
    }
    Ok(Running { http, stop, port })
}

fn response(status: u16, body: Option<Value>) -> Response<io::Cursor<Vec<u8>>> {
    let header =
        |name: &str, value: &str| Header::from_bytes(name, value).expect("fixed headers are valid");
    let response = match body {
        Some(body) => Response::from_string(body.to_string())
            .with_header(header("Content-Type", "application/json")),
        None => Response::from_string(""),
    };
    let response = if status == 405 {
        response.with_header(header("Allow", "POST"))
    } else {
        response
    };
    response.with_status_code(status)
}

fn header<'a>(request: &'a Request, name: &'static str) -> Option<&'a str> {
    let header = request.headers().iter().find(|h| h.field.equiv(name))?;
    Some(header.value.as_str())
}

fn respond<T: Tools>(server: &Server<T>, request: &mut Request, port: u16) -> (u16, Option<Value>) {
    // Browsers name the web page behind a request. No page may use the tools, not
    // even through a domain that points to this computer.
    let host = header(request, "Host").unwrap_or_default();
    let local = ["127.0.0.1", "localhost"].map(|name| format!("{name}:{port}"));
    if header(request, "Origin").is_some() || !local.iter().any(|l| l.eq_ignore_ascii_case(host)) {
        return (403, None);
    }
    if request.url() != PATH {
        return (404, None);
    }
    if *request.method() != Method::Post {
        return (405, None);
    }
    let kind = header(request, "Content-Type").unwrap_or_default();
    let kind = kind.split(';').next().unwrap_or_default().trim();
    if !kind.eq_ignore_ascii_case("application/json") {
        return (415, None);
    }
    let mut text = String::new();
    let mut body = request.as_reader().take(LARGEST_MESSAGE + 1);
    if body.read_to_string(&mut text).is_err() {
        return (400, None);
    }
    if text.len() as u64 > LARGEST_MESSAGE {
        return (413, None);
    }
    let Ok(message) = serde_json::from_str::<Value>(&text) else {
        return (400, Some(error(&Value::Null, PARSE_ERROR, "Parse error")));
    };
    let modern = modern_version(&message).is_some();
    if modern && let Err(reason) = check_headers(request, &message) {
        return (400, Some(error(&message["id"], HEADER_MISMATCH, &reason)));
    }
    let answer = server.answer(&message);
    let status = match &answer {
        None => 202,
        Some(answer) if modern => match answer["error"]["code"].as_i64() {
            None => 200,
            Some(METHOD_NOT_FOUND) => 404,
            Some(_) => 400,
        },
        Some(_) => 200,
    };
    (status, answer)
}

/// Requests without a handshake repeat parts of the message in headers.
fn check_headers(request: &Request, message: &Value) -> Result<(), String> {
    let version = modern_version(message);
    let mut wanted = vec![
        ("MCP-Protocol-Version", version),
        ("Mcp-Method", message.get("method")),
    ];
    if message["method"] == "tools/call" {
        wanted.push(("Mcp-Name", message["params"].get("name")));
    }
    for (name, value) in wanted {
        let given = header(request, name).map(decoded);
        if given.is_none() || given.as_deref() != value.and_then(Value::as_str) {
            return Err(format!("Header mismatch: {name} does not match the body"));
        }
    }
    Ok(())
}

/// Values that do not fit into a header are sent as Base64.
fn decoded(value: &str) -> String {
    value
        .strip_prefix("=?base64?")
        .and_then(|rest| rest.strip_suffix("?="))
        .and_then(|encoded| BASE64_STANDARD.decode(encoded).ok())
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .unwrap_or_else(|| value.to_owned())
}

/// Sends one message to a running server.
pub(crate) fn post(port: u16, message: &Value, patience: Duration) -> io::Result<Value> {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let mut stream = TcpStream::connect_timeout(&address, Duration::from_secs(2))?;
    stream.set_read_timeout(Some(patience))?;
    let body = message.to_string();
    // Version 1.0 keeps the answer in one piece.
    write!(
        stream,
        "POST {PATH} HTTP/1.0\r\nHost: 127.0.0.1:{port}\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )?;
    let mut answer = Vec::new();
    stream.read_to_end(&mut answer)?;
    let end = answer.windows(4).position(|part| part == b"\r\n\r\n");
    let body = end.map_or(&[][..], |end| &answer[end + 4..]);
    serde_json::from_slice(body).map_err(io::Error::other)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::tests::{modern, server};
    use serde_json::json;

    /// Status of a request with exactly these headers.
    fn status(port: u16, method: &str, path: &str, headers: &[&str], body: &str) -> u16 {
        let mut stream = TcpStream::connect((Ipv4Addr::LOCALHOST, port)).unwrap();
        let headers: String = headers.iter().map(|h| format!("{h}\r\n")).collect();
        let length = body.len();
        write!(
            stream,
            "{method} {path} HTTP/1.0\r\n{headers}Content-Length: {length}\r\n\r\n{body}"
        )
        .unwrap();
        let mut answer = String::new();
        stream.read_to_string(&mut answer).unwrap();
        answer.split(' ').nth(1).unwrap().parse().unwrap()
    }

    #[test]
    fn answers_programs_but_no_web_pages() {
        let running = start(server(), 0).unwrap();
        let port = running.port();
        let ping = json!({ "jsonrpc": "2.0", "id": 7, "method": "ping" });
        let answer = post(port, &ping, Duration::from_secs(5)).unwrap();
        assert_eq!(answer["id"], 7);

        let host = &*format!("Host: localhost:{port}");
        let json = "Content-Type: application/json";
        let ping = &ping.to_string();
        let post = |headers: &[&str], body: &str| status(port, "POST", PATH, headers, body);
        assert_eq!(post(&[host, json], ping), 200);
        assert_eq!(post(&[host, json, "Origin: http://a.example"], ping), 403);
        assert_eq!(post(&["Host: a.example", json], ping), 403);
        assert_eq!(post(&[host, "Content-Type: text/plain"], ping), 415);
        assert_eq!(post(&[host, json], "{"), 400);
        let note = r#"{"jsonrpc":"2.0","method":"notifications/initialized"}"#;
        assert_eq!(post(&[host, json], note), 202);
        assert_eq!(status(port, "GET", PATH, &[host], ""), 405);
        assert_eq!(status(port, "POST", "/", &[host, json], ping), 404);
        let long = " ".repeat(LARGEST_MESSAGE as usize + 1);
        assert_eq!(post(&[host, json], &long), 413);
    }

    #[test]
    fn headers_have_to_match() {
        let running = start(server(), 0).unwrap();
        let port = running.port();
        let host = &*format!("Host: 127.0.0.1:{port}");
        let send = |name: &str, method: &str, message: Value| {
            let headers = [
                host,
                "Content-Type: application/json",
                "MCP-Protocol-Version: 2026-07-28",
                &format!("Mcp-Method: {method}"),
                &format!("Mcp-Name: {name}"),
            ];
            status(port, "POST", PATH, &headers, &message.to_string())
        };
        let call = || modern("tools/call", json!({ "name": "echo" }));
        assert_eq!(send("echo", "tools/call", call()), 200);
        assert_eq!(send("=?base64?ZWNobw==?=", "tools/call", call()), 200);
        assert_eq!(send("other", "tools/call", call()), 400);
        assert_eq!(send("echo", "tools/list", call()), 400);
        assert_eq!(send("", "x/y", modern("x/y", json!({}))), 404);
    }

    #[test]
    fn stops_when_dropped() {
        let running = start(server(), 0).unwrap();
        let port = running.port();
        drop(running);
        let gone = (0..50).any(|_| {
            thread::sleep(Duration::from_millis(20));
            TcpStream::connect((Ipv4Addr::LOCALHOST, port)).is_err()
        });
        assert!(gone);
    }
}
