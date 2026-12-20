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

#[rstest]
fn attached_console_handles_support_console_mode_queries() {
    use windows::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows::Win32::System::Console::{
        FreeConsole, GetConsoleMode, GetConsoleScreenBufferInfo, GetStdHandle, SetStdHandle,
        CONSOLE_MODE, CONSOLE_SCREEN_BUFFER_INFO, STD_ERROR_HANDLE, STD_INPUT_HANDLE,
        STD_OUTPUT_HANDLE,
    };

    if let Some(report_path) = std::env::var_os("AURORAVIEW_CONSOLE_MODE_PROBE") {
        let result = (|| -> Result<(), String> {
            unsafe {
                // Simulate a GUI-subsystem launch: no attached console and invalid std handles.
                let _ = FreeConsole();
                for stream in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                    SetStdHandle(stream, INVALID_HANDLE_VALUE)
                        .map_err(|e| format!("SetStdHandle({stream:?}) failed: {e}"))?;
                }
                if !auroraview_cli::packed::attach_parent_console() {
                    return Err("attach_parent_console returned false".into());
                }
                for stream in [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
                    let handle = GetStdHandle(stream)
                        .map_err(|e| format!("GetStdHandle({stream:?}) failed: {e}"))?;
                    if handle.is_invalid() {
                        return Err(format!("handle for {stream:?} remained invalid"));
                    }
                    let mut mode = CONSOLE_MODE::default();
                    GetConsoleMode(handle, &mut mode)
                        .map_err(|e| format!("GetConsoleMode({stream:?}) failed: {e}"))?;
                    if stream != STD_INPUT_HANDLE {
                        let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
                        GetConsoleScreenBufferInfo(handle, &mut info).map_err(|e| {
                            format!("GetConsoleScreenBufferInfo({stream:?}) failed: {e}")
                        })?;
                    }
                }
            }
            Ok(())
        })();
        if let Err(err) = result {
            let _ = std::fs::write(report_path, err);
            std::process::exit(1);
        }
        return;
    }

    let dir = tempfile::tempdir().unwrap();
    let report = dir.path().join("probe-error.txt");
    let exe = std::env::current_exe().unwrap();
    let name = exe.file_name().unwrap().to_str().unwrap();
    let status = Command::new("cmd.exe")
        .args([
            "/d",
            "/c",
            &format!(
                "{name} --exact attached_console_handles_support_console_mode_queries --nocapture"
            ),
        ])
        .env("AURORAVIEW_CONSOLE_MODE_PROBE", &report)
        .creation_flags(0x08000000) // CREATE_NO_WINDOW
        .current_dir(exe.parent().unwrap())
        .status()
        .unwrap();
    let details = std::fs::read_to_string(&report).unwrap_or_default();
    assert!(
        status.success(),
        "console mode probe failed ({status}): {details}"
    );
}
