//! Runs the built `loopcut` binary. Output is always piped, so on Windows the call waits for the
//! GUI-subsystem exe to finish. If an argument wrongly opened a window these tests would hang.

use std::process::{Command, Output};

fn loopcut(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_loopcut"))
        .args(args)
        .output()
        .unwrap()
}

fn text(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).into_owned()
}

#[test]
fn version_prints_the_version_and_exits_zero() {
    let out = loopcut(&["--version"]);
    assert!(out.status.success());
    assert_eq!(
        text(&out.stdout).trim(),
        format!("loopcut {}", env!("CARGO_PKG_VERSION"))
    );
    assert!(out.stderr.is_empty());
}

#[test]
fn help_describes_the_program_and_exits_zero() {
    let out = loopcut(&["--help"]);
    assert!(out.status.success());
    let stdout = text(&out.stdout);
    assert!(stdout.contains("GIF, WebP, WebM or MP4"), "{stdout}");
    assert!(stdout.contains("Usage: loopcut\n"), "{stdout}"); // not "loopcut.exe"
}

#[test]
fn an_unknown_argument_fails_with_a_reason_on_stderr() {
    let out = loopcut(&["--no-such-flag"]);
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    assert!(text(&out.stderr).contains("--no-such-flag"));
}
