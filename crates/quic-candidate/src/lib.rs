//! M1b step 8, a measurement only (`docs/technical/plans/m1b-step-8.md`): the live stream over
//! Multipath QUIC with datagrams, `noq` as it is (its own path order, no patch), next to our
//! transport on the same bench. Never merged into `main`, never a replacement.

pub mod capacity;
pub mod keys;
pub mod settings;
pub mod tls;
pub mod transport;

/// The ALPN both sides speak, so nothing else talks to them by mistake.
pub const ALPN: &[u8] = b"freewheel-quic-candidate";

/// The name the box gives the server in TLS; unused for trust (the server's key is pinned).
pub const SERVER_NAME: &str = "freewheel";
