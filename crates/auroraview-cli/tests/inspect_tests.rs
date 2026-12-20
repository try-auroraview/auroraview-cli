use auroraview_pack::{OverlayData, OverlayWriter, PackConfig};
use rstest::rstest;
use std::process::Command;

#[rstest]
#[case(
    vec![
        ("index.html", b"<html></html>".as_slice()),
        ("python/_deferred_loading.py", b"".as_slice()),
        ("python/loading_helpers.py", b"".as_slice()),
    ],
    "No loading page entry in overlay"
)]
#[case(
    vec![("loading/index.html", b"<html></html>".as_slice())],
    "Loading page entry found in overlay"
)]
fn inspect_reports_only_the_canonical_loading_entry(
    #[case] assets: Vec<(&str, &[u8])>,
    #[case] expected: &str,
) {
    let temp = tempfile::tempdir().unwrap();
    let executable = temp.path().join("inspect-client.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_auroraview-cli"), &executable).unwrap();
    let mut overlay = OverlayData::new(PackConfig::url("https://example.invalid"));
    for (path, content) in assets {
        overlay.add_asset(path, content.to_vec());
    }
    OverlayWriter::write(&executable, &overlay).unwrap();

    let result = Command::new(env!("CARGO_BIN_EXE_auroraview-cli"))
        .args(["inspect", executable.to_str().unwrap()])
        .output()
        .unwrap();
    assert!(result.status.success(), "{:?}", result);
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(stdout.contains(expected), "{stdout}");
    if expected == "No loading page entry in overlay" {
        assert!(!stdout.contains("Loading page assets found"));
    }
}
