#![cfg(windows)]

use auroraview_pack::{PackConfig, PackManager};
use rstest::rstest;
use std::os::windows::process::CommandExt;
use std::process::Command;

#[rstest]
fn packed_cli_preserves_redirected_streams_with_a_console_parent() {
    let dir = tempfile::tempdir().unwrap();
    let pack = PackConfig::url("https://example.invalid")
        .with_output("stream-test")
        .with_output_dir(dir.path());
    PackManager::new()
        .with_runtime(env!("CARGO_BIN_EXE_auroraview-cli"))
        .pack(&pack)
        .unwrap();

    // Give cmd a console without displaying a window. Its GUI-subsystem child
    // inherits the capture pipes and can also attach to that console.
    let run = |args: &str| {
        Command::new("cmd.exe")
            .args(["/d", "/c", &format!("stream-test.exe {args}")])
            .creation_flags(0x08000000) // CREATE_NO_WINDOW
            .current_dir(dir.path())
            .output()
            .unwrap()
    };
    let listed = run("list --json");
    assert!(listed.status.success());
    assert_eq!(String::from_utf8(listed.stdout).unwrap().trim(), "[]");
    assert!(listed.stderr.is_empty());

    let missing = run("run unregistered");
    assert_eq!(missing.status.code(), Some(2));
    assert!(missing.stdout.is_empty());
    assert!(String::from_utf8(missing.stderr)
        .unwrap()
        .contains("command not found"));

    // A single redirected stream coexists with the parent's console handles.
    let mixed = run("list --json <CONIN$ >commands.json 2>CONOUT$");
    assert!(mixed.status.success());
    assert_eq!(
        std::fs::read_to_string(dir.path().join("commands.json"))
            .unwrap()
            .trim(),
        "[]"
    );
    let mixed = run("run unregistered <CONIN$ >CONOUT$ 2>errors.txt");
    assert_eq!(mixed.status.code(), Some(2));
    assert!(std::fs::read_to_string(dir.path().join("errors.txt"))
        .unwrap()
        .contains("command not found"));
}
