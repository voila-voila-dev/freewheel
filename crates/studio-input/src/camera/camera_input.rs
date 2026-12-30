//! A camera on threads of its own.

use std::io;
use std::net::UdpSocket;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use super::DecodingThread;
use super::player_output::{PlayerOutput, lock};
use crate::playback::Player;
use crate::srt::{Secret, SrtListener, SrtSettings, serve};

/// Before a socket that failed is tried again.
const TRY_AGAIN_AFTER: Duration = Duration::from_secs(1);

/// Listens for one camera, always, and plays it. Receiving has a thread, and decoding another: a
/// stream that is damaged, or made to harm, can stop the second, which is then replaced, but neither
/// the studio nor the way in.
#[derive(Debug)]
pub struct CameraInput {
    player: Arc<Mutex<Player>>,
    stop: Arc<AtomicBool>,
    receiving: Option<JoinHandle<()>>,
}

impl CameraInput {
    /// Listens on `socket`. The studio's time is counted from `began`.
    ///
    /// # Errors
    /// When the system gives no thread.
    pub fn start(
        socket: UdpSocket,
        settings: &SrtSettings,
        secret: Secret,
        began: Instant,
    ) -> io::Result<Self> {
        let player = Arc::new(Mutex::new(Player::new()));
        let stop = Arc::new(AtomicBool::new(false));
        let mut listener = SrtListener::new(Instant::now(), settings, secret);
        let mut decoding = DecodingThread::start({
            let player = Arc::clone(&player);
            move || {
                Box::new(PlayerOutput {
                    player: Arc::clone(&player),
                    began,
                })
            }
        })?;
        let receiving = thread::Builder::new().name("camera".to_owned()).spawn({
            let stop = Arc::clone(&stop);
            move || {
                while !stop.load(Ordering::Relaxed) {
                    let served = serve(&socket, &mut listener, &stop, &mut |event| {
                        decoding.receive(Instant::now(), event);
                    });
                    if served.is_err() {
                        thread::sleep(TRY_AGAIN_AFTER);
                    }
                }
            }
        })?;
        Ok(Self {
            player,
            stop,
            receiving: Some(receiving),
        })
    }

    /// What plays the camera. Decoding waits while it is held: only for as long as a picture takes to
    /// be made.
    pub fn player(&self) -> MutexGuard<'_, Player> {
        lock(&self.player)
    }

    /// The same, to keep.
    #[must_use]
    pub fn shared_player(&self) -> Arc<Mutex<Player>> {
        Arc::clone(&self.player)
    }
}

impl Drop for CameraInput {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(receiving) = self.receiving.take() {
            // It ends within a second; a panic there has nobody left to matter to.
            let _ = receiving.join();
        }
    }
}
