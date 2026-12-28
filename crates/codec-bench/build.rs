//! Builds the C shims around libde265 and openh264 and links them, each when its header is
//! there. Without it, that decoder is a stub that never opens, so `cargo test --workspace` works
//! anywhere.

use std::env;
use std::path::{Path, PathBuf};
use std::process::Command;

/// Where Homebrew puts libraries on Apple silicon.
const HOMEBREW_PREFIX: &str = "/opt/homebrew";

/// Shim (`shim/<name>_shim.c`), library to link, `cfg` set when it is there.
const LIBRARIES: [(&str, &str, &str); 2] = [
    ("de265", "de265", "has_de265"),
    ("openh264", "openh264", "has_openh264"),
];

fn main() {
    println!("cargo::rerun-if-env-changed=CC");
    let Some(out) = env::var_os("OUT_DIR").map(PathBuf::from) else {
        return;
    };
    let on_macos = env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("macos");
    if on_macos {
        println!("cargo::rustc-link-search=native={HOMEBREW_PREFIX}/lib");
    }
    println!("cargo::rustc-link-search=native={}", out.display());
    for (name, library, flag) in LIBRARIES {
        println!("cargo::rustc-check-cfg=cfg({flag})");
        println!("cargo::rerun-if-changed=shim/{name}_shim.c");
        if archive(name, &out, on_macos) {
            println!("cargo::rustc-link-lib=static=freewheel_{name}_shim");
            println!("cargo::rustc-link-lib={library}");
            println!("cargo::rustc-cfg={flag}");
        } else {
            println!("cargo::warning=lib{library} not found: its decoder is a stub");
        }
    }
}

/// Compiles one shim into a static library; false when the library's header is missing.
fn archive(name: &str, out: &Path, on_macos: bool) -> bool {
    let compiler = env::var("CC").unwrap_or_else(|_| "cc".to_owned());
    let object = out.join(format!("{name}_shim.o"));
    let mut compile = Command::new(compiler);
    compile
        .args(["-O2", "-fPIC", "-c"])
        .arg(format!("shim/{name}_shim.c"));
    if on_macos {
        compile.arg(format!("-I{HOMEBREW_PREFIX}/include"));
    }
    compile.arg("-o").arg(&object);
    let succeeds = |command: &mut Command| command.status().is_ok_and(|status| status.success());
    succeeds(&mut compile)
        && succeeds(
            Command::new("ar")
                .arg("rcs")
                .arg(out.join(format!("libfreewheel_{name}_shim.a")))
                .arg(&object),
        )
}
