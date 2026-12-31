//! Where the recordings are archived, from the environment (`ArchiveSettings::from_environment`).

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use recording_archive::{
    ArchiveSettings, HOST_VARIABLE, KEEP_LOCAL_VARIABLE, KEY_VARIABLE, KNOWN_HOSTS_VARIABLE,
    NAMES_DIRECTORY_VARIABLE, PERIOD_VARIABLE, PORT_VARIABLE, SETTLE_VARIABLE,
    STORAGE_DIRECTORY_VARIABLE, StorageAccess, USER_VARIABLE,
};

const RECORDINGS_VARIABLE: &str = "FREEWHEEL_RECORDING_DIR";
const NEEDED: [(&str, &str); 5] = [
    (RECORDINGS_VARIABLE, "/var/recordings"),
    (HOST_VARIABLE, "u1.your-storagebox.de"),
    (USER_VARIABLE, "u1"),
    (KEY_VARIABLE, "/etc/freewheel/archive.key"),
    (KNOWN_HOSTS_VARIABLE, "/etc/freewheel/archive.known"),
];

fn read(more: &[(&str, &str)]) -> Result<ArchiveSettings, String> {
    let variables: HashMap<&str, &str> = NEEDED.iter().chain(more).copied().collect();
    ArchiveSettings::from_environment(|name| variables.get(name).map(|&value| value.to_owned()))
        .map_err(|error| error.to_string())
}

#[test]
fn what_is_needed_alone_takes_every_default() {
    let expected = ArchiveSettings {
        recordings: PathBuf::from("/var/recordings"),
        storage: StorageAccess {
            host: "u1.your-storagebox.de".to_owned(),
            port: 23,
            user: "u1".to_owned(),
            private_key: PathBuf::from("/etc/freewheel/archive.key"),
            known_hosts: PathBuf::from("/etc/freewheel/archive.known"),
            directory: "recordings".to_owned(),
        },
        names_directory: None,
        keep_local: Duration::from_hours(3 * 24),
        settle: Duration::from_mins(10),
        period: Duration::from_mins(1),
    };
    assert_eq!(read(&[]), Ok(expected));
}

#[test]
fn everything_is_a_setting() {
    let settings = read(&[
        (PORT_VARIABLE, "2222"),
        (STORAGE_DIRECTORY_VARIABLE, "rides/2027/"),
        (NAMES_DIRECTORY_VARIABLE, "/var/boxes"),
        (KEEP_LOCAL_VARIABLE, "86400"),
        (SETTLE_VARIABLE, "0"),
        (PERIOD_VARIABLE, "5"),
    ]);
    assert_eq!(
        settings.map(|settings| (
            settings.storage.port,
            settings.storage.directory,
            settings.names_directory,
            settings.keep_local.as_secs(),
            settings.settle.as_secs(),
            settings.period.as_secs(),
        )),
        Ok((
            2222,
            "rides/2027".to_owned(),
            Some(PathBuf::from("/var/boxes")),
            86_400,
            0,
            5
        ))
    );
}

#[test]
fn what_is_missing_or_dangerous_is_refused_with_its_variable() {
    for (name, _) in NEEDED {
        let error = read(&[(name, "")]).err().unwrap_or_default();
        assert!(error.starts_with(&format!("{name}=: expected ")), "{error}");
    }
    for (name, value) in [
        (HOST_VARIABLE, "-oProxyCommand=evil"),
        (HOST_VARIABLE, "host;evil"),
        (USER_VARIABLE, "a b"),
        (STORAGE_DIRECTORY_VARIABLE, "rides\nrm x"),
        (PORT_VARIABLE, "0"),
        (PORT_VARIABLE, "ssh"),
        (KEEP_LOCAL_VARIABLE, "3 days"),
        (SETTLE_VARIABLE, "-1"),
    ] {
        let error = read(&[(name, value)]).err().unwrap_or_default();
        assert!(error.starts_with(&format!("{name}=")), "{error}");
    }
}
