//! A bad network between an SRT caller and a listener (`labs/camera/run.sh`).
//!
//! `lossy_relay <listen address> <to address> <percent lost>`, until killed. Each way, it loses
//! datagrams at random and holds the others 40 to 60 ms, so that some overtake others.

use std::collections::BTreeMap;
use std::error::Error;
use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

const HELD_MS: u64 = 40;
const HELD_MORE_MS: u64 = 20;
const LOOK_EVERY: Duration = Duration::from_millis(1);
const MAX_DATAGRAM_BYTES: usize = 65_535;

/// Xorshift: the same losses each time.
struct Random(u64);

impl Random {
    fn below(&mut self, limit: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % limit
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let [listen, to, percent_lost] = arguments.as_slice() else {
        return Err("lossy_relay <listen address> <to address> <percent lost>".into());
    };
    let percent_lost: u64 = percent_lost.parse()?;
    let near = UdpSocket::bind(listen)?;
    let far = UdpSocket::bind("127.0.0.1:0")?;
    far.connect(to)?;
    for socket in [&near, &far] {
        socket.set_nonblocking(true)?;
    }
    let mut random = Random(0x9E37_79B9_7F4A_7C15);
    let mut caller: Option<SocketAddr> = None;
    let mut under_way = BTreeMap::new();
    let mut count = 0_u64;
    let mut buffer = vec![0; MAX_DATAGRAM_BYTES];
    loop {
        for goes_far in [true, false] {
            loop {
                // An error is an empty socket, or somebody who is not there any more.
                let length = if goes_far {
                    near.recv_from(&mut buffer).ok().map(|(length, from)| {
                        caller = Some(from);
                        length
                    })
                } else {
                    far.recv(&mut buffer).ok()
                };
                let Some(datagram) = length.and_then(|length| buffer.get(..length)) else {
                    break;
                };
                if random.below(100) >= percent_lost {
                    let held = Duration::from_millis(HELD_MS + random.below(HELD_MORE_MS));
                    count += 1;
                    under_way.insert(
                        (Instant::now() + held, count),
                        (goes_far, datagram.to_vec()),
                    );
                }
            }
        }
        while let Some(next) = under_way.first_entry()
            && next.key().0 <= Instant::now()
        {
            let (goes_far, datagram) = next.remove();
            // Lost, then: that is what it is for.
            let _ = match caller {
                _ if goes_far => far.send(&datagram),
                Some(caller) => near.send_to(&datagram, caller),
                None => Ok(0),
            };
        }
        std::thread::sleep(LOOK_EVERY);
    }
}
