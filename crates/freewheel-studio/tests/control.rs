//! The real program, held by its socket.

#![allow(clippy::unwrap_used)]

mod support;

use std::fs;
use std::io::{ErrorKind, Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use freewheel_studio::control::{Control, InputRate, StateMessage, StateReport};
use freewheel_studio::on_air::PlatformStatus;
use studio::Id;
use studio::json::{Fields, Json, parse};
use studio::programme::{Settings, Studio};
use studio::show::Show;
use studio_platforms::{DestinationStatus, SendingState};
use support::{folder, show, show_text};

const CONFIG: &str = r#"{"version":1,"show":"show.json","media":".","state":"state.json","control":"control.sock",
"inputs":[{"id":"first","listen":"127.0.0.1:0","passphraseFile":null},{"id":"second","listen":"127.0.0.1:0","passphraseFile":null}],
"outputs":[{"id":"stream","pictureBps":500000,"soundBps":128000,"platforms":[]}]}"#;
const LONG_ENOUGH: Duration = Duration::from_secs(10);

/// The program, killed at the end of the test.
struct Program {
    folder: PathBuf,
    child: Child,
}

impl Program {
    fn new(name: &str) -> Self {
        let folder = folder(name);
        fs::write(folder.join("show.json"), show_text()).unwrap();
        fs::write(folder.join("config.json"), CONFIG).unwrap();
        let child = run(&folder);
        Self { folder, child }
    }

    /// Killed as by a power cut, and started again.
    fn crash(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
        self.child = run(&self.folder);
    }

    fn call(&self) -> Caller {
        let since = Instant::now();
        loop {
            match UnixStream::connect(self.folder.join("control.sock")) {
                Ok(stream) => {
                    stream.set_read_timeout(Some(LONG_ENOUGH)).unwrap();
                    return Caller { stream };
                }
                Err(_) if since.elapsed() < LONG_ENOUGH => thread::sleep(Duration::from_millis(20)),
                Err(error) => unreachable!("nobody answers: {error}"),
            }
        }
    }
}

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn run(folder: &Path) -> Child {
    Command::new(env!("CARGO_BIN_EXE_freewheel-studio"))
        .arg(folder.join("config.json"))
        .stderr(Stdio::null())
        .spawn()
        .unwrap()
}

/// Somebody connected.
struct Caller {
    stream: UnixStream,
}

impl Caller {
    fn say(&mut self, text: &str) {
        let length = u32::try_from(text.len()).unwrap().to_be_bytes();
        let message = [b"j", length.as_slice(), text.as_bytes()].concat();
        self.stream.write_all(&message).unwrap();
    }

    /// The next message, its kind first; `None` once cut.
    fn hear(&mut self) -> Option<(u8, Vec<u8>)> {
        let mut head = [0; 5];
        if let Err(error) = self.stream.read_exact(&mut head) {
            let cut = [ErrorKind::UnexpectedEof, ErrorKind::ConnectionReset];
            assert!(cut.contains(&error.kind()), "{error}");
            return None;
        }
        let length = u32::from_be_bytes(head[1..].try_into().unwrap());
        let mut bytes = vec![0; usize::try_from(length).unwrap()];
        self.stream.read_exact(&mut bytes).unwrap();
        Some((head[0], bytes))
    }

    /// The next JSON message that has this field.
    fn hear_of(&mut self, field: &str) -> Fields {
        loop {
            let (kind, bytes) = self.hear().unwrap();
            if kind == b'j' {
                let text = String::from_utf8(bytes).unwrap();
                let fields = Fields::of(parse(&text).unwrap(), "").unwrap();
                if text.starts_with(&format!("{{\n  \"{field}\"")) || field == "show" {
                    return fields;
                }
            }
        }
    }

    /// Asks, and says why it was refused.
    fn ask(&mut self, number: u32, command: &str) -> Option<String> {
        self.say(&format!(r#"{{"number":{number},"ask":{command}}}"#));
        let mut answer = self.hear_of("answer");
        assert_eq!(answer.take("answer"), Ok(Json::Number(number.into())));
        match answer.take("refused").unwrap() {
            Json::Text(why) => Some(why),
            other => {
                assert_eq!(other, Json::Null);
                None
            }
        }
    }

    /// Hears states until one is as wanted.
    fn wait_for(&mut self, wanted: &str) -> Duration {
        let since = Instant::now();
        while since.elapsed() < LONG_ENOUGH {
            let state = self.hear_of("state").take("state").unwrap().to_string();
            if state.contains(wanted) {
                return since.elapsed();
            }
        }
        unreachable!("never {wanted}");
    }

    fn is_cut(&mut self) -> bool {
        while let Some(_heard) = self.hear() {}
        true
    }
}

#[test]
fn everybody_sees_what_one_asks() {
    let program = Program::new("everybody");
    let (mut one, mut other) = (program.call(), program.call());
    let mut show = one.hear_of("show").object("show").unwrap();
    assert_eq!(show.list("scenes").unwrap().len(), 3);
    one.wait_for(r#""onAir": "ready""#);

    assert_eq!(one.ask(1, r#"{"do":"start"}"#), None);
    other.wait_for(r#""onAir": "live""#);
    other.wait_for(r#""shown": "waiting""#);
    assert_eq!(
        other.ask(7, r#"{"do":"hide","output":null,"private":true}"#),
        None
    );
    let took = one.wait_for(r#""shown": "private""#);
    assert!(took < Duration::from_millis(500), "{took:?}");
    let mut figures = one.hear_of("state").object("figures").unwrap();
    assert!(figures.number("liveMs", 1.0, 60_000.0).is_ok());
}

#[test]
fn a_refusal_says_why_and_a_stranger_is_cut() {
    let program = Program::new("refusals");
    let mut caller = program.call();
    let why = caller.ask(1, r#"{"do":"choose","output":"stream","scene":"moon"}"#);
    assert_eq!(why.as_deref(), Some("there is no scene moon"));
    let why = caller.ask(2, r#"{"do":"dance"}"#).unwrap();
    assert!(why.contains("not a command"), "{why}");

    for strange in ["", "{", "[]", r#"{"number":-1,"ask":{}}"#, r#"{"watch":0}"#] {
        let mut stranger = program.call();
        stranger.say(strange);
        assert!(stranger.is_cut(), "{strange}");
    }
    let mut stranger = program.call();
    stranger
        .stream
        .write_all(b"GET / HTTP/1.1\r\n\r\n")
        .unwrap();
    assert!(stranger.is_cut());
    assert_eq!(caller.ask(3, r#"{"do":"start"}"#), None);
}

#[test]
fn previews_are_made_only_while_somebody_looks() {
    let program = Program::new("previews");
    let mut caller = program.call();
    caller.ask(1, r#"{"do":"start"}"#);
    let previews = |caller: &mut Caller, for_ms| {
        let since = Instant::now();
        let mut previews = 0;
        while since.elapsed() < Duration::from_millis(for_ms) {
            let (kind, bytes) = caller.hear().unwrap();
            if kind == b'p' {
                let (name, jpeg) = bytes[1..].split_at(bytes[0].into());
                assert_eq!(name, b"outputs/stream", "the camera is away");
                assert!(jpeg.starts_with(&[0xff, 0xd8]));
                previews += 1;
            }
        }
        previews
    };
    assert_eq!(previews(&mut caller, 1500), 0);
    caller.say(r#"{"watch":true}"#);
    let seen = previews(&mut caller, 2000);
    assert!((4..=10).contains(&seen), "{seen} previews in 2 s");
    previews(&mut caller, 2500);
    assert_eq!(previews(&mut caller, 1500), 0);
}

/// The control room's tests read the same file: what the studio says is what they understand.
#[test]
fn what_it_says_is_what_the_control_room_reads() {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../packages/domain/fixtures");
    let read = |name: &str| std::fs::read_to_string(fixtures.join(name)).unwrap();
    let show = Show::parse(&read("show-match.json")).unwrap();
    let mut studio = Studio::new(show, Settings::default());
    let path = folder("fixture").join("control.sock");
    let control = Control::listen(&path, studio.show()).unwrap();
    let mut caller = Caller {
        stream: UnixStream::connect(&path).unwrap(),
    };
    caller.hear_of("show");
    studio.start(0);
    let id = |text: &str| Id::new(text).unwrap();
    studio.lock(&id("giant-screen"), true).unwrap();
    studio.mute(Some(&id("stream")), true).unwrap();
    let live_us = 8_050_000_000;
    studio.picture(&id("wide"), live_us).unwrap();
    let platform = |name, state| PlatformStatus {
        output: 0,
        name,
        status: Some(DestinationStatus {
            state,
            sent_bytes: 0,
            lost_pictures: 0,
            interruptions: 0,
        }),
    };
    StateMessage::default().follow(
        &control,
        &StateReport {
            studio: &studio,
            now_us: live_us,
            inputs: &[InputRate {
                input: id("wide"),
                bps: 3_120_000,
            }],
            platforms: vec![
                platform("YouTube", SendingState::Accepted),
                platform("Twitch", SendingState::Connecting),
            ],
            late_us: 21_000,
        },
    );
    let mut heard = caller.hear_of("state");
    let said = Json::object([
        ("state", heard.take("state").unwrap()),
        ("figures", heard.take("figures").unwrap()),
    ]);
    assert_eq!(said, parse(&read("studio-news.json")).unwrap(), "{said}");
}

#[test]
fn whoever_does_not_listen_is_cut_and_holds_nobody() {
    let folder = folder("deaf");
    let mut studio = Studio::new(show(), Settings::default());
    let path = folder.join("control.sock");
    let control = Control::listen(&path, studio.show()).unwrap();
    let mut deaf = Caller {
        stream: UnixStream::connect(&path).unwrap(),
    };
    deaf.hear_of("show");
    let mut message = StateMessage::default();
    let since = Instant::now();
    for now_us in 0..5000 {
        studio.mute(None, now_us % 2 == 0).unwrap();
        message.follow(
            &control,
            &StateReport {
                studio: &studio,
                now_us,
                inputs: &[],
                platforms: Vec::new(),
                late_us: 0,
            },
        );
    }
    // Far less than the 5 s a connection that takes nothing is given.
    assert!(
        since.elapsed() < Duration::from_secs(4),
        "it held the studio"
    );
    assert!(deaf.is_cut());
}

#[test]
fn what_was_asked_survives_a_crash() {
    let mut program = Program::new("crash");
    let mut caller = program.call();
    caller.ask(1, r#"{"do":"start"}"#);
    caller.ask(2, r#"{"do":"hide","output":null,"private":true}"#);
    // Far less than the second between two states.
    thread::sleep(Duration::from_millis(200));
    program.crash();
    let mut caller = program.call();
    caller.wait_for(r#""shown": "private""#);
    let socket = fs::metadata(program.folder.join("control.sock")).unwrap();
    assert_eq!(socket.permissions().mode() & 0o777, 0o660);
}
