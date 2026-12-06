//! `quic-keygen [--force] KEY_FILE`: a new Ed25519 key for `quic-sender` or `quic-receiver`.
//! Writes `KEY_FILE` (PKCS#8) and `KEY_FILE.pub` (hex), and prints the public key.

use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

use quic_candidate::keys::KeyFile;

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    let force = arguments.iter().any(|argument| argument == "--force");
    let Some(path) = arguments
        .iter()
        .find(|argument| *argument != "--force")
        .map(PathBuf::from)
    else {
        eprintln!("usage: quic-keygen [--force] KEY_FILE");
        return ExitCode::from(2);
    };
    if path.exists() && !force {
        eprintln!("{} exists (--force to replace it)", path.display());
        return ExitCode::FAILURE;
    }
    let key = match KeyFile::generate() {
        Ok(key) => key,
        Err(error) => {
            eprintln!("{error}");
            return ExitCode::FAILURE;
        }
    };
    let mut public_path = path.clone().into_os_string();
    public_path.push(".pub");
    if let Err(error) = fs::write(&path, &key.pkcs8)
        .and_then(|()| fs::write(&public_path, format!("{}\n", key.public_hex())))
    {
        eprintln!("cannot write {}: {error}", path.display());
        return ExitCode::FAILURE;
    }
    println!("{}", key.public_hex());
    ExitCode::SUCCESS
}
