//! Messages, independent of how they arrive.

use serde_json::{Value, json};

/// Every request names its version and stands on its own.
const MODERN: &str = "2026-07-28";
/// Start with a handshake. Newest first.
const LEGACY: [&str; 4] = ["2025-11-25", "2025-06-18", "2025-03-26", "2024-11-05"];

const VERSION_KEY: &str = "io.modelcontextprotocol/protocolVersion";
const CAPABILITIES_KEY: &str = "io.modelcontextprotocol/clientCapabilities";
const SERVER_KEY: &str = "io.modelcontextprotocol/serverInfo";

pub(crate) const PARSE_ERROR: i64 = -32700;
const INVALID_REQUEST: i64 = -32600;
pub(crate) const METHOD_NOT_FOUND: i64 = -32601;
const INVALID_PARAMS: i64 = -32602;
pub(crate) const HEADER_MISMATCH: i64 = -32020;
const UNSUPPORTED_VERSION: i64 = -32022;

pub trait Tools: Send + Sync {
    /// Definitions with `name`, `description` and `inputSchema`.
    fn list(&self) -> &[Value];

    /// Runs a listed tool. Returns `content` and possibly `isError`, see [`text`]
    /// and [`failure`].
    fn call(&self, name: &str, arguments: &Value) -> Value;
}

/// Result of a tool call.
pub fn text(text: &str) -> Value {
    json!({ "content": [{ "type": "text", "text": text }] })
}

/// Result of a tool call that failed. Agents read it and try again.
pub fn failure(reason: &str) -> Value {
    let mut result = text(reason);
    result["isError"] = true.into();
    result
}

pub struct Server<T> {
    pub tools: T,
    pub name: &'static str,
    pub version: &'static str,
    /// Explains to the agent what the program does.
    pub instructions: &'static str,
}

fn supported_versions() -> Vec<&'static str> {
    [&[MODERN], &LEGACY[..]].concat()
}

/// Version that a request without a handshake names.
pub(crate) fn modern_version(message: &Value) -> Option<&Value> {
    message["params"]["_meta"].get(VERSION_KEY)
}

pub(crate) fn error(id: &Value, code: i64, message: &str) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "error": { "code": code, "message": message } })
}

impl<T: Tools> Server<T> {
    /// Answers a message, or several at once. Notifications get no answer.
    pub fn answer(&self, message: &Value) -> Option<Value> {
        let Some(messages) = message.as_array().filter(|list| !list.is_empty()) else {
            return self.answer_one(message);
        };
        let answers: Vec<_> = messages.iter().filter_map(|m| self.answer_one(m)).collect();
        (!answers.is_empty()).then(|| answers.into())
    }

    fn answer_one(&self, message: &Value) -> Option<Value> {
        let Some(method) = message["method"].as_str() else {
            // Answers to requests, which this server never makes.
            let answer = message.get("result").or(message.get("error")).is_some();
            return (!answer).then(|| error(&Value::Null, INVALID_REQUEST, "Invalid request"));
        };
        let id = message.get("id")?;
        let params = &message["params"];
        let modern = modern_version(message);
        if let Some(version) = modern
            && version != MODERN
        {
            let mut answer = error(id, UNSUPPORTED_VERSION, "Unsupported protocol version");
            let supported = supported_versions();
            answer["error"]["data"] = json!({ "supported": supported, "requested": version });
            return Some(answer);
        }
        if modern.is_some() && !params["_meta"][CAPABILITIES_KEY].is_object() {
            let reason = format!("Missing _meta field {CAPABILITIES_KEY}");
            return Some(error(id, INVALID_PARAMS, &reason));
        }
        match self.run(method, params, modern.is_some()) {
            Ok(result) => Some(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
            Err((code, reason)) => Some(error(id, code, &reason)),
        }
    }

    fn run(&self, method: &str, params: &Value, modern: bool) -> Result<Value, (i64, String)> {
        let info = json!({ "name": self.name, "version": self.version });
        let mut result = match method {
            "initialize" if !modern => {
                let wanted = params["protocolVersion"].as_str();
                let version = LEGACY.into_iter().find(|v| Some(*v) == wanted);
                return Ok(json!({
                    "protocolVersion": version.unwrap_or(LEGACY[0]),
                    "capabilities": { "tools": {} },
                    "serverInfo": info,
                    "instructions": self.instructions,
                }));
            }
            "ping" if !modern => return Ok(json!({})),
            "server/discover" => json!({
                "supportedVersions": supported_versions(),
                "capabilities": { "tools": {} },
                "instructions": self.instructions,
            }),
            "tools/list" => json!({ "tools": self.tools.list() }),
            "tools/call" => {
                let name = params["name"].as_str().unwrap_or_default();
                if !self.tools.list().iter().any(|tool| tool["name"] == name) {
                    return Err((INVALID_PARAMS, format!("Unknown tool: {name}")));
                }
                let none = json!({});
                let arguments = params.get("arguments").unwrap_or(&none);
                if !arguments.is_object() {
                    return Err((INVALID_PARAMS, "arguments must be an object".into()));
                }
                self.tools.call(name, arguments)
            }
            _ => return Err((METHOD_NOT_FOUND, format!("Method not found: {method}"))),
        };
        if modern || method == "server/discover" {
            result["resultType"] = "complete".into();
            result["_meta"] = json!({ SERVER_KEY: info });
            if method != "tools/call" {
                // The next start may bring another version of the program.
                result["ttlMs"] = 60_000.into();
                result["cacheScope"] = "public".into();
            }
        }
        Ok(result)
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub struct Echo(Vec<Value>);

    impl Tools for Echo {
        fn list(&self) -> &[Value] {
            &self.0
        }

        fn call(&self, _: &str, arguments: &Value) -> Value {
            text(&arguments.to_string())
        }
    }

    pub fn server() -> Server<Echo> {
        let tool = json!({ "name": "echo", "inputSchema": { "type": "object" } });
        Server {
            tools: Echo(vec![tool]),
            name: "test",
            version: "1",
            instructions: "",
        }
    }

    pub fn modern(method: &str, mut params: Value) -> Value {
        params["_meta"] = json!({ VERSION_KEY: MODERN, CAPABILITIES_KEY: {} });
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
    }

    fn legacy(method: &str, params: Value) -> Value {
        json!({ "jsonrpc": "2.0", "id": 1, "method": method, "params": params })
    }

    #[test]
    fn handshake_agrees_on_a_version() {
        for (wanted, given) in [("2025-06-18", "2025-06-18"), ("1999-01-01", "2025-11-25")] {
            let message = legacy("initialize", json!({ "protocolVersion": wanted }));
            let answer = server().answer(&message).unwrap();
            assert_eq!(answer["result"]["protocolVersion"], given);
        }
        let done = json!({ "jsonrpc": "2.0", "method": "notifications/initialized" });
        assert_eq!(server().answer(&done), None);
    }

    #[test]
    fn requests_without_handshake_are_checked() {
        let answer = server().answer(&modern("server/discover", json!({})));
        assert_eq!(answer.unwrap()["result"]["resultType"], "complete");

        let mut other = modern("tools/list", json!({}));
        other["params"]["_meta"][VERSION_KEY] = "2099-01-01".into();
        let answer = server().answer(&other).unwrap();
        assert_eq!(answer["error"]["code"], UNSUPPORTED_VERSION);
        assert_eq!(answer["error"]["data"]["supported"][0], MODERN);

        let mut incomplete = modern("tools/list", json!({}));
        incomplete["params"]["_meta"] = json!({ VERSION_KEY: MODERN });
        let answer = server().answer(&incomplete).unwrap();
        assert_eq!(answer["error"]["code"], INVALID_PARAMS);
    }

    #[test]
    fn tools_are_called_and_mistakes_explained() {
        let call = |params| server().answer(&legacy("tools/call", params)).unwrap();
        let answer = call(json!({ "name": "echo", "arguments": { "a": 1 } }));
        assert_eq!(answer["result"]["content"][0]["text"], r#"{"a":1}"#);
        assert_eq!(answer["result"].get("resultType"), None);
        for bad in [
            json!({ "name": "other" }),
            json!({ "name": "echo", "arguments": 3 }),
        ] {
            assert_eq!(call(bad)["error"]["code"], INVALID_PARAMS);
        }
        let answer = server().answer(&legacy("resources/list", json!({})));
        assert_eq!(answer.unwrap()["error"]["code"], METHOD_NOT_FOUND);
        for bad in [json!(3), json!([]), json!({ "id": 1 })] {
            assert_eq!(
                server().answer(&bad).unwrap()["error"]["code"],
                INVALID_REQUEST
            );
        }
    }

    #[test]
    fn several_messages_get_one_answer() {
        let ping = legacy("ping", json!({}));
        let note = json!({ "jsonrpc": "2.0", "method": "notifications/x" });
        let answer = server().answer(&json!([ping, note, ping])).unwrap();
        assert_eq!(answer.as_array().unwrap().len(), 2);
        assert_eq!(server().answer(&json!([note])), None);
    }
}
