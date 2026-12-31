//! What is wrong with a configuration is said before the live, without a secret.

#![allow(clippy::unwrap_used)]

mod support;

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use freewheel_studio::config::{Config, ConfigError};
use support::{folder, show_text};

const GOOD: &str = r#"{"version":1,"show":"show.json","media":"media","state":"state.json","control":"control.sock",
"inputs":[
 {"id":"first","listen":"127.0.0.1:5002","passphraseFile":null},
 {"id":"second","listen":"0.0.0.0:5003","passphraseFile":"passphrase"}],
"outputs":[{"id":"stream","pictureBps":6000000,"soundBps":128000,"platforms":[
 {"name":"YouTube","address":"rtmps://a.rtmps.youtube.com/live2","keyFile":"key"}]}]}"#;
const KEY: &str = "very-secret-key";
const PASSPHRASE: &str = "a very secret passphrase";

fn write_secret(file: &Path, secret: &str) {
    fs::write(file, format!("{secret}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o600)).unwrap();
}

fn written(name: &str) -> PathBuf {
    let folder = folder(name);
    fs::write(folder.join("show.json"), show_text()).unwrap();
    write_secret(&folder.join("key"), KEY);
    write_secret(&folder.join("passphrase"), PASSPHRASE);
    folder
}

fn read(folder: &Path, text: &str) -> Result<Config, ConfigError> {
    let file = folder.join("config.json");
    fs::write(&file, text).unwrap();
    Config::read(&file)
}

#[test]
fn a_whole_configuration_is_read() {
    let folder = written("whole");
    let config = read(&folder, GOOD).unwrap();
    assert_eq!(config.state, folder.join("state.json"));
    assert_eq!(config.control, Some(folder.join("control.sock")));
    assert!(config.inputs[0].srt.passphrase.is_none());
    assert!(config.inputs[1].srt.passphrase.is_some());
    let output = &config.outputs[0];
    assert_eq!((output.encoding.width, output.encoding.height), (160, 90));
    assert_eq!(output.platforms[0].name, "YouTube");
    let shown = format!("{config:?}");
    assert!(!shown.contains(KEY) && !shown.contains(PASSPHRASE));
}

#[test]
fn what_is_wrong_is_said() {
    let folder = written("wrong");
    let cases = [
        (r#""version":1"#, r#""version":2"#, "version"),
        (
            r#""id":"second""#,
            r#""id":"third""#,
            "no camera of the show",
        ),
        (r#""id":"second""#, r#""id":"first""#, "twice"),
        (r#""id":"stream""#, r#""id":"other""#, "outputs[0].id"),
        // Open to anybody.
        ("127.0.0.1:5002", "0.0.0.0:5002", "inputs[0].passphraseFile"),
        ("127.0.0.1:5002", "here", "inputs[0].listen"),
        // The key would travel in clear.
        ("rtmps://", "rtmp://", "platforms[0].address"),
        (r#""soundBps""#, r#""sound""#, "soundBps"),
        (
            r#""media":"media","#,
            r#""media":"media","more":1,"#,
            "more",
        ),
        (
            r#""keyFile":"key""#,
            r#""keyFile":"none""#,
            "none: cannot be read",
        ),
    ];
    for (good, bad, said) in cases {
        assert!(GOOD.contains(good), "{good}");
        let error = read(&folder, &GOOD.replacen(good, bad, 1)).unwrap_err().0;
        assert!(error.contains(said), "{bad}: {error}");
    }
    let one_input = GOOD.replace(
        r#",
 {"id":"second","listen":"0.0.0.0:5003","passphraseFile":"passphrase"}"#,
        "",
    );
    assert_ne!(one_input, GOOD);
    let error = read(&folder, &one_input).unwrap_err().0;
    assert!(error.contains("second is missing"), "{error}");
}

#[test]
fn a_secret_others_can_read_is_refused_and_never_repeated() {
    let folder = written("secret");
    fs::set_permissions(folder.join("key"), fs::Permissions::from_mode(0o644)).unwrap();
    let error = read(&folder, GOOD).unwrap_err().0;
    assert!(
        error.contains("chmod 600") && !error.contains(KEY),
        "{error}"
    );
    write_secret(&folder.join("key"), "not a key");
    let error = read(&folder, GOOD).unwrap_err().0;
    assert!(
        error.contains("stream key") && !error.contains("not a key"),
        "{error}"
    );
    write_secret(&folder.join("key"), KEY);
    write_secret(&folder.join("passphrase"), "short");
    let error = read(&folder, GOOD).unwrap_err().0;
    assert!(
        error.contains("10 to 79") && !error.contains("short"),
        "{error}"
    );
}
