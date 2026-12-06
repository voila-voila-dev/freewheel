//! Keys: made, written, read back, listed.

#![allow(clippy::unwrap_used)]

use quic_candidate::keys::{KeyFile, parse_public_keys, to_hex};

#[test]
fn a_key_reads_back_with_the_same_public_key() {
    let directory = std::env::temp_dir().join(format!("quic-keys-{}", std::process::id()));
    std::fs::create_dir_all(&directory).unwrap();
    let path = directory.join("box.key");
    let key = KeyFile::generate().unwrap();
    std::fs::write(&path, &key.pkcs8).unwrap();
    let read = KeyFile::read(&path).unwrap();
    assert_eq!(read.public_spki, key.public_spki);
    assert_eq!(key.public_spki.len(), 44);
    std::fs::remove_dir_all(&directory).unwrap();
}

#[test]
fn authorised_list_skips_comments_and_names() {
    let key = KeyFile::generate().unwrap();
    let text = format!("# boxes\n\n{} sender-1\n", key.public_hex());
    assert_eq!(parse_public_keys(&text).unwrap(), vec![key.public_spki]);
    assert!(parse_public_keys("zz").is_err());
    assert_eq!(to_hex(&[0, 255]), "00ff");
}
