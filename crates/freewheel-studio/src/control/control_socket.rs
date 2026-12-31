//! The socket, and who calls.

use std::fs::{self, Permissions};
use std::io::{self, Write};
use std::net::Shutdown;
use std::os::unix::fs::{FileTypeExt, PermissionsExt};
use std::os::unix::net::{UnixListener, UnixStream};
use std::path::Path;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::thread;
use std::time::Duration;

use studio::json::{Fields, Json, JsonError, parse};
use studio::programme::{Command, Refusal};
use studio::show::Show;

use super::hub::Hub;
use super::{Frame, read_frame};

/// Its owner and its group may ask: the group is how the control room's server is let in.
const MODE: u32 = 0o660;
/// Commands waiting for the next picture. One more waits in its connection.
const MOST_ASKED: usize = 64;
/// A caller that takes nothing for this long is cut.
const SLOWEST_CALLER: Duration = Duration::from_secs(5);
/// Before calls are taken again, when the system refuses one.
const TRY_AGAIN_AFTER: Duration = Duration::from_millis(200);
/// Every whole number up to there is exact in JSON.
const LARGEST_NUMBER: f64 = 9_007_199_254_740_991.0;

/// The socket the studio is held by.
#[derive(Debug)]
pub struct Control {
    hub: Arc<Hub>,
    asked: Receiver<Asked>,
}

/// Something asked, to do then answer.
#[derive(Debug)]
pub struct Asked {
    /// What.
    pub command: Command,
    number: f64,
    caller: SyncSender<Frame>,
}

impl Asked {
    /// Tells who asked that it is done, or why not.
    pub fn answer(self, done: &Result<(), Refusal>) {
        let refused = done.as_ref().err().map(ToString::to_string);
        answer(&self.caller, self.number, refused.as_deref());
    }
}

/// What a caller says.
enum Request {
    /// It looks at the previews: they are made for a few seconds more.
    Watch,
    Ask(f64, Command),
}

impl Control {
    /// Listens on a socket at `path`, in place of the one a studio that is gone left there.
    ///
    /// # Errors
    /// It cannot be made there, or the system gives no thread.
    pub fn listen(path: &Path, show: &Show) -> io::Result<Self> {
        if fs::symlink_metadata(path).is_ok_and(|file| file.file_type().is_socket()) {
            fs::remove_file(path)?;
        }
        let listener = UnixListener::bind(path)?;
        fs::set_permissions(path, Permissions::from_mode(MODE))?;
        let hub = Arc::new(Hub::default());
        let (asks, asked) = sync_channel(MOST_ASKED);
        let hello = Frame::json(&format!("{{\"show\": {}}}", show.to_text()));
        thread::Builder::new().name("control".to_owned()).spawn({
            let (hub, show) = (Arc::clone(&hub), Arc::new(show.clone()));
            move || {
                for stream in listener.incoming() {
                    let welcomed =
                        stream.and_then(|stream| welcome(stream, &hub, &hello, &asks, &show));
                    if welcomed.is_err() {
                        thread::sleep(TRY_AGAIN_AFTER);
                    }
                }
            }
        })?;
        Ok(Self { hub, asked })
    }

    /// Everything asked since the last time.
    pub fn asked(&self) -> impl Iterator<Item = Asked> {
        self.asked.try_iter()
    }

    pub(super) const fn hub(&self) -> &Arc<Hub> {
        &self.hub
    }
}

/// Gives a caller its two threads: one tells, the other listens.
fn welcome(
    stream: UnixStream,
    hub: &Arc<Hub>,
    hello: &Frame,
    asks: &SyncSender<Asked>,
    show: &Arc<Show>,
) -> io::Result<()> {
    stream.set_write_timeout(Some(SLOWEST_CALLER))?;
    let mut from = stream.try_clone()?;
    let Some((caller, frames)) = hub.join(&stream, hello.clone())? else {
        return Ok(());
    };
    thread::Builder::new()
        .name("control-tells".to_owned())
        .spawn(move || tell(stream, &frames))?;
    let (hub, asks, show) = (Arc::clone(hub), asks.clone(), Arc::clone(show));
    thread::Builder::new()
        .name("control-hears".to_owned())
        .spawn(move || {
            // What is not a request ends the connection, as its end does.
            while let Ok(Some(text)) = read_frame(&mut from) {
                match read_request(&text, &show) {
                    Ok(Request::Watch) => hub.watch(),
                    Ok(Request::Ask(number, command)) => {
                        let asked = Asked {
                            command,
                            number,
                            caller: caller.clone(),
                        };
                        if asks.send(asked).is_err() {
                            break;
                        }
                    }
                    Err((Some(number), problem)) => {
                        answer(&caller, number, Some(&problem.to_string()));
                    }
                    Err((None, _)) => break,
                }
            }
            let _ = from.shutdown(Shutdown::Both);
        })?;
    Ok(())
}

fn tell(mut stream: UnixStream, frames: &Receiver<Frame>) {
    for frame in frames {
        if stream.write_all(frame.bytes()).is_err() {
            break;
        }
    }
    // The other thread hears it, and ends too.
    let _ = stream.shutdown(Shutdown::Both);
}

fn answer(caller: &SyncSender<Frame>, number: f64, refused: Option<&str>) {
    let json = Json::object([
        ("answer", Json::Number(number)),
        ("refused", refused.map_or(Json::Null, Json::text)),
    ]);
    // Gone, or not listening: it is cut at the next thing told to everybody.
    let _ = caller.try_send(Frame::json(&json.to_string()));
}

/// A request, or what is wrong with it and the number to answer to, when it has one.
fn read_request(text: &str, show: &Show) -> Result<Request, (Option<f64>, JsonError)> {
    let anonymous = |error| (None, error);
    let mut fields = Fields::of(parse(text).map_err(anonymous)?, "").map_err(anonymous)?;
    if let Ok(is_watching) = fields.boolean("watch") {
        fields.finish().map_err(anonymous)?;
        return if is_watching {
            Ok(Request::Watch)
        } else {
            Err((None, JsonError::new("watch", "must be true")))
        };
    }
    let number = fields
        .number("number", 0.0, LARGEST_NUMBER)
        .map_err(anonymous)?;
    let numbered = |error| (Some(number), error);
    let ask = fields.take("ask").map_err(numbered)?;
    fields.finish().map_err(numbered)?;
    let command = Command::read(ask, show).map_err(numbered)?;
    Ok(Request::Ask(number, command))
}
