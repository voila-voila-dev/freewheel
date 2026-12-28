//! `freewheel-upload-status`, the program itself (M1b step 9).

use std::error::Error;
use std::fs;
use std::process::{Command, Output};
use std::time::{Duration, SystemTime};

use bonding_sender::server::UploadStatus;

fn run(argument: Option<&std::path::Path>) -> std::io::Result<Output> {
    Command::new(env!("CARGO_BIN_EXE_freewheel-upload-status"))
        .env_remove("FREEWHEEL_UPLOAD_STATUS")
        .args(argument)
        .output()
}

#[test]
fn it_says_where_the_upload_stands_or_that_nobody_does() -> Result<(), Box<dyn Error>> {
    const NOT_RUNNING: &str = "The box's sender is not running.\n";
    let path = std::env::temp_dir().join(format!("freewheel-status-{}", std::process::id()));
    let _ = fs::remove_file(&path);
    let said = |output: &Output| String::from_utf8_lossy(&output.stdout).into_owned();

    assert!(!run(None)?.status.success(), "no file given");
    let missing = run(Some(&path))?;
    assert_eq!(said(&missing), NOT_RUNNING);
    assert!(!missing.status.success());

    fs::write(&path, UploadStatus::default().encode())?;
    // Fresh for a while, however slow this machine is.
    let file = fs::File::options().write(true).open(&path)?;
    file.set_modified(SystemTime::now() + Duration::from_secs(60))?;
    let fresh = run(Some(&path))?;
    assert_eq!(said(&fresh), "No network, no recording.\n");
    assert!(fresh.status.success());

    file.set_modified(SystemTime::now() - Duration::from_secs(6))?;
    assert_eq!(said(&run(Some(&path))?), NOT_RUNNING, "nobody writes it");
    fs::remove_file(&path)?;
    Ok(())
}
