//! Standard input and output, for agents that start their tools themselves.
//!
//! The tools run in a separate program, which outlives the agent and is only
//! started for the first call.

use crate::{
    http,
    protocol::{PARSE_ERROR, Server, Tools, error, failure},
};
use serde_json::{Value, json};
use std::{
    io::{self, BufRead, Write},
    thread,
    time::{Duration, Instant},
};

/// Answers one message per line until the input ends.
pub fn serve<T: Tools>(
    server: &Server<T>,
    input: impl BufRead,
    mut output: impl Write,
) -> io::Result<()> {
    for line in input.lines() {
        let line = line?;
        if line.trim().is_empty() {
            continue;
        }
        let answer = match serde_json::from_str(&line) {
            Ok(message) => server.answer(&message),
            Err(_) => Some(error(&Value::Null, PARSE_ERROR, "Parse error")),
        };
        if let Some(answer) = answer {
            writeln!(output, "{answer}")?;
            output.flush()?;
        }
    }
    Ok(())
}

/// Passes calls on to the program that listens on `port`.
pub struct Remote<F> {
    pub tools: Vec<Value>,
    pub port: u16,
    /// Starts the program if nobody listens.
    pub launch: F,
}

/// Until the program listens after its start.
const START: Duration = Duration::from_secs(40);
/// Longer than any tool takes.
const ANSWER: Duration = Duration::from_secs(60);

impl<F: Fn() -> io::Result<()> + Send + Sync> Remote<F> {
    fn forward(&self, message: &Value) -> io::Result<Value> {
        let send = || http::post(self.port, message, ANSWER);
        let refused = |e: &io::Error| e.kind() == io::ErrorKind::ConnectionRefused;
        let mut answer = send();
        if answer.as_ref().is_err_and(refused) {
            (self.launch)()?;
            let start = Instant::now();
            while answer.as_ref().is_err_and(refused) && start.elapsed() < START {
                thread::sleep(Duration::from_millis(200));
                answer = send();
            }
        }
        answer
    }
}

impl<F: Fn() -> io::Result<()> + Send + Sync> Tools for Remote<F> {
    fn list(&self) -> &[Value] {
        &self.tools
    }

    fn call(&self, name: &str, arguments: &Value) -> Value {
        let params = json!({ "name": name, "arguments": arguments });
        let message =
            json!({ "jsonrpc": "2.0", "id": 1, "method": "tools/call", "params": params });
        match self.forward(&message) {
            Ok(mut answer) if answer["result"].is_object() => answer["result"].take(),
            Ok(answer) => failure(&format!(
                "The program refused the call: {}",
                answer["error"]
            )),
            Err(reason) => failure(&format!("The program cannot be reached: {reason}")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::protocol::tests::server;
    use std::sync::Mutex;

    #[test]
    fn starts_the_program_for_the_first_call() {
        // A port that is free right now.
        let port = http::start(server(), 0).unwrap().port();
        thread::sleep(Duration::from_millis(100));
        let running = Mutex::new(Vec::new());
        let bridge = Server {
            tools: Remote {
                tools: server().tools.list().to_vec(),
                port,
                launch: || {
                    running.lock().unwrap().push(http::start(server(), port)?);
                    Ok(())
                },
            },
            name: "test",
            version: "1",
            instructions: "",
        };
        let list = r#"{"jsonrpc":"2.0","id":1,"method":"tools/list"}"#;
        let call = r#"{"jsonrpc":"2.0","id":2,"method":"tools/call","params":{"name":"echo","arguments":{"a":1}}}"#;
        let mut output = Vec::new();
        serve(&bridge, format!("{list}\n").as_bytes(), &mut output).unwrap();
        assert!(running.lock().unwrap().is_empty());
        output.clear();
        let input = format!("{call}\n\nnonsense\n{call}\n");
        serve(&bridge, input.as_bytes(), &mut output).unwrap();
        assert_eq!(running.lock().unwrap().len(), 1);
        let output = String::from_utf8(output).unwrap();
        let answers: Vec<Value> = output
            .lines()
            .map(|line| serde_json::from_str(line).unwrap())
            .collect();
        assert_eq!(answers.len(), 3);
        for answer in [&answers[0], &answers[2]] {
            assert_eq!(answer["result"]["content"][0]["text"], r#"{"a":1}"#);
        }
        assert_eq!(answers[1]["error"]["code"], PARSE_ERROR);
    }
}
