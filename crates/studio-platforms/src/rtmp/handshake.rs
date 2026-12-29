//! The first bytes of a connection.

/// The version both sides say first.
pub const RTMP_VERSION: u8 = 3;
/// Bytes of each of the two parts that follow it.
pub const HANDSHAKE_BYTES: usize = 1536;

/// What we say first: the version, no time, four zeros (the plain handshake), then anything.
pub fn hello(out: &mut Vec<u8>) {
    out.push(RTMP_VERSION);
    out.extend_from_slice(&[0; 8]);
    // Meant to tell a connection from an echo of itself, not to be secret.
    let filler = (0..=u8::MAX).cycle().map(|byte| byte.wrapping_mul(167));
    out.extend(filler.take(HANDSHAKE_BYTES - 8));
}

/// What the server says: its version, its part, and ours back, which some servers get wrong.
pub const SERVER_BYTES: usize = 1 + 2 * HANDSHAKE_BYTES;

/// The server's part, which it waits for, from all it said; `None` when it speaks something else.
pub fn server_part(said: &[u8; SERVER_BYTES]) -> Option<&[u8]> {
    let [version, rest @ ..] = said;
    (*version == RTMP_VERSION).then(|| &rest[..HANDSHAKE_BYTES])
}
