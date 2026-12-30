//! Lets AI agents use the open editor through the Model Context Protocol.
//!
//! A thread of `mcp_server` receives the calls, and the window works through them
//! between two frames. Whoever sits in front of it sees every step and can undo it.

mod tools;

use crate::{
    camera::OrbitCamera,
    document::{Document, Message},
    library::Library,
    motion::Playback,
    scene::{Figure, FigureHeight, ShapeSet, Shaper, Visible},
    sculpt::Sculpt,
    ui::Tab,
};
use base64::{Engine, prelude::BASE64_STANDARD};
use bevy::{
    ecs::system::SystemParam,
    prelude::*,
    render::view::window::screenshot::{Screenshot, ScreenshotCaptured},
};
use image::codecs::jpeg::JpegEncoder;
use mcp_server::{Server, Tools, http, stdio};
use serde_json::{Value, json};
use std::{
    io,
    os::unix::process::CommandExt,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        Mutex,
        mpsc::{Receiver, Sender, channel},
    },
    time::{Duration, Instant},
};

const PORT: u16 = 47163;
/// Argument that opens the window with the connection switched on.
pub const ALLOW: &str = "--allow-agents";
/// A hidden window may not draw, so do not wait forever.
const PATIENCE: Duration = Duration::from_secs(30);
/// Until a change is shaped and measured.
const FRAMES_TO_SHAPE: u8 = 3;
/// Until it is certainly on the screen, with new textures too.
const FRAMES_TO_DRAW: u8 = 8;
const PICTURE_SIZE: u32 = 1024;

pub fn address() -> String {
    http::url(PORT)
}

pub fn claude_command() -> String {
    format!("claude mcp add --transport http konutra3d {}", address())
}

/// For apps that start the connection themselves.
pub fn configuration() -> String {
    let command = program().unwrap_or_else(|_| "konutra3d".into());
    let entry = json!({ "command": command, "args": ["--mcp"] });
    format!("{:#}", json!({ "mcpServers": { "konutra3d": entry } }))
}

/// An AppImage unpacks to a new place each time; the file itself stays.
fn program() -> io::Result<PathBuf> {
    match std::env::var_os("APPIMAGE") {
        Some(path) => Ok(path.into()),
        None => std::env::current_exe(),
    }
}

fn server<T: Tools>(tools: T) -> Server<T> {
    Server {
        tools,
        name: "konutra3d",
        version: env!("CARGO_PKG_VERSION"),
        instructions: tools::INSTRUCTIONS,
    }
}

/// Connects an agent through standard input and output, see `mcp_server::stdio`.
pub fn bridge() -> AppExit {
    let launch = || {
        // Without ties to the agent, which would otherwise take the window along.
        Command::new(program()?)
            .arg(ALLOW)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .process_group(0)
            .spawn()
            .map(drop)
    };
    let remote = stdio::Remote {
        tools: tools::definitions(),
        port: PORT,
        launch,
    };
    match stdio::serve(&server(remote), io::stdin().lock(), io::stdout().lock()) {
        Ok(()) => AppExit::Success,
        Err(error) => {
            eprintln!("{error}");
            AppExit::error()
        }
    }
}

struct Call {
    tool: String,
    arguments: Value,
    answer: Sender<Value>,
    until: Instant,
}

/// Hands calls from the threads to the window.
struct Calls {
    tools: Vec<Value>,
    window: Sender<Call>,
}

impl Tools for Calls {
    fn list(&self) -> &[Value] {
        &self.tools
    }

    fn call(&self, tool: &str, arguments: &Value) -> Value {
        let (answer, answers) = channel();
        let call = Call {
            tool: tool.to_owned(),
            arguments: arguments.clone(),
            answer,
            until: Instant::now() + PATIENCE,
        };
        let sent = self.window.send(call);
        let answer = sent.ok().and_then(|()| answers.recv_timeout(PATIENCE).ok());
        answer.unwrap_or_else(|| {
            mcp_server::failure(
                "The editor did not answer. Its window may be hidden or minimised; \
                 ask the user to bring it to the front.",
            )
        })
    }
}

/// Connection for agents, off unless someone switches it on.
#[derive(Resource, Default)]
pub struct Agents {
    link: Option<Link>,
    pub error: Option<String>,
}

struct Link {
    _http: http::Running,
    calls: Mutex<Receiver<Call>>,
}

impl Agents {
    pub fn is_on(&self) -> bool {
        self.link.is_some()
    }

    pub fn switch(&mut self, on: bool) {
        self.link = None;
        self.error = None;
        if on {
            let (window, calls) = channel();
            let tools = tools::definitions();
            match http::start(server(Calls { tools, window }), PORT) {
                Ok(http) => {
                    let calls = Mutex::new(calls);
                    self.link = Some(Link { _http: http, calls });
                }
                Err(error) => self.error = Some(error.to_string()),
            }
        }
    }

    fn next(&mut self) -> Option<Call> {
        let calls = self.link.as_mut()?.calls.get_mut().ok()?;
        // Whoever has given up would not expect a late change.
        calls.try_iter().find(|call| Instant::now() < call.until)
    }
}

pub struct AgentPlugin {
    pub on: bool,
}

impl Plugin for AgentPlugin {
    fn build(&self, app: &mut App) {
        let mut agents = Agents::default();
        if self.on {
            agents.switch(true);
            if let Some(error) = &agents.error {
                error!("AI agents cannot connect: {error}");
            }
        }
        app.insert_resource(agents)
            .add_systems(Update, work.before(ShapeSet));
    }
}

/// Everything the tools can reach.
#[derive(SystemParam)]
struct Editor<'w, 's> {
    figure: ResMut<'w, Figure>,
    document: ResMut<'w, Document>,
    library: Res<'w, Library>,
    shaper: Res<'w, Shaper>,
    height: Res<'w, FigureHeight>,
    playback: ResMut<'w, Playback>,
    tab: ResMut<'w, Tab>,
    visible: ResMut<'w, Visible>,
    sculpt: ResMut<'w, Sculpt>,
    camera: Single<'w, 's, (&'static Camera, &'static mut OrbitCamera)>,
}

/// What a tool leaves behind.
enum Outcome {
    Text(String),
    /// The figure is new; report on it once it has been shaped.
    Changed,
    Picture,
}

struct Pending {
    answer: Sender<Value>,
    outcome: Outcome,
    frames: u8,
}

/// One call after the other, so that each is a step of its own.
fn work(
    mut agents: ResMut<Agents>,
    buttons: Res<ButtonInput<MouseButton>>,
    mut editor: Editor,
    mut pending: Local<Option<Pending>>,
    mut commands: Commands,
) {
    if let Some(waiting) = &mut *pending {
        if matches!(waiting.outcome, Outcome::Picture) {
            editor.camera.1.jump();
        }
        if waiting.frames > 0 {
            waiting.frames -= 1;
            return;
        }
        let Some(Pending {
            answer, outcome, ..
        }) = pending.take()
        else {
            return;
        };
        let text = match outcome {
            Outcome::Text(text) => text,
            Outcome::Changed => editor.report(),
            Outcome::Picture => {
                photograph(&mut commands, editor.camera.0, answer);
                return;
            }
        };
        // The agent may have given up; the change stays.
        let _ = answer.send(mcp_server::text(&text));
        return;
    }
    // Do not take the figure out of someone's hands.
    if !agents.is_on() || buttons.get_pressed().len() > 0 {
        return;
    }
    let Some(call) = agents.bypass_change_detection().next() else {
        return;
    };
    match editor.run(&call.tool, &call.arguments) {
        Ok(outcome) => {
            let frames = match outcome {
                Outcome::Text(_) => 0,
                Outcome::Changed => FRAMES_TO_SHAPE,
                Outcome::Picture => FRAMES_TO_DRAW,
            };
            *pending = Some(Pending {
                answer: call.answer,
                outcome,
                frames,
            });
        }
        Err(reason) => {
            let _ = call.answer.send(mcp_server::failure(&reason));
        }
    }
}

/// Sends what the 3D view shows, without the panel.
fn photograph(commands: &mut Commands, camera: &Camera, answer: Sender<Value>) {
    let view = camera.physical_viewport_rect();
    commands.spawn(Screenshot::primary_window()).observe(
        move |captured: On<ScreenshotCaptured>, mut sculpt: ResMut<Sculpt>| {
            sculpt.hidden = false;
            let result = picture(&captured.image, view).unwrap_or_else(|reason| {
                mcp_server::failure(&format!("The picture failed: {reason}"))
            });
            let _ = answer.send(result);
        },
    );
}

fn picture(window: &Image, view: Option<URect>) -> Result<Value, String> {
    let window = window.clone().try_into_dynamic();
    let mut picture = window.map_err(|e| e.to_string())?;
    if let Some(view) = view {
        picture = picture.crop_imm(view.min.x, view.min.y, view.width(), view.height());
    }
    if picture.width().max(picture.height()) > PICTURE_SIZE {
        picture = picture.thumbnail(PICTURE_SIZE, PICTURE_SIZE);
    }
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, 88)
        .encode_image(&picture.to_rgb8())
        .map_err(|e| e.to_string())?;
    let data = BASE64_STANDARD.encode(jpeg);
    Ok(json!({
        "content": [{ "type": "image", "data": data, "mimeType": "image/jpeg" }],
    }))
}

impl Editor<'_, '_> {
    /// Takes over a new figure as one step for undo.
    fn change(&mut self, tool: &str, character: character_core::Character) -> Outcome {
        self.document.history.commit(&self.figure.0);
        self.document.history.commit(&character);
        self.figure.0 = character;
        self.document.message = Some(Message::Agent(tool.to_owned()));
        Outcome::Changed
    }
}
