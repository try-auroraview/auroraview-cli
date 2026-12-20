//! Exercise the production FullStack launcher without a native window.
#![cfg(feature = "test-helpers")]

use auroraview_cli::packed::{
    start_python_backend_with_ipc, startup::StartupState, PythonBackend, UserEvent,
};
use auroraview_pack::{BundleStrategy, OverlayData, PackConfig, PackMode, PackedMetrics};
use rstest::rstest;
use std::sync::{mpsc, Arc};
use std::time::{Duration, Instant};

#[rstest]
fn backend_is_available_when_ready_and_shuts_down_on_eof() {
    let temp = tempfile::tempdir().unwrap();
    let closed = temp.path().join("stdin-closed.txt");
    let marker = serde_json::to_string(closed.to_str().unwrap()).unwrap();
    let script = format!(
        r#"import json, pathlib, sys
print(json.dumps({{"type": "ready", "handlers": ["echo"]}}), flush=True)
for line in sys.stdin:
    request = json.loads(line)
    print(json.dumps({{"id": request["id"], "result": request["method"]}}), flush=True)
pathlib.Path({marker}).write_text("closed")
"#
    );
    let (backend, rx, startup) = launch(&script);
    let deadline = Instant::now() + Duration::from_secs(10);
    let result = (|| -> anyhow::Result<()> {
        let mut ready = false;
        loop {
            match rx.recv_timeout(deadline.saturating_duration_since(Instant::now()))? {
                UserEvent::PythonReady { handlers } => {
                    anyhow::ensure!(!ready && handlers == ["echo"]);
                    ready = true;
                    backend.send_request(r#"{"id":"1","method":"echo","params":{}}"#)?;
                }
                UserEvent::PythonResponse(line) => {
                    let r: serde_json::Value = serde_json::from_str(&line)?;
                    if r["id"] == "1" {
                        anyhow::ensure!(ready && r["result"] == "echo");
                        break;
                    }
                }
                UserEvent::ShowError { message, .. } => anyhow::bail!("{message}"),
                _ => {}
            }
        }
        Ok(())
    })();
    startup.fail();
    backend.shutdown();
    assert!(!backend.is_alive());
    assert!(result.is_ok(), "{result:?}\n{}", backend.get_last_stderr());
    assert_eq!(std::fs::read_to_string(closed).unwrap(), "closed");
}

fn launch(
    script: &str,
) -> (
    Arc<PythonBackend>,
    mpsc::Receiver<UserEvent>,
    Arc<StartupState>,
) {
    let mut config = PackConfig::fullstack("site", "main.py");
    let PackMode::FullStack { python, .. } = &mut config.mode else {
        unreachable!()
    };
    python.strategy = BundleStrategy::System;
    python.isolation.path = false;
    python.isolation.pythonpath = false;
    let python = python.clone();
    let mut overlay = OverlayData::new(config);
    overlay.add_asset("python/main.py", script.as_bytes().to_vec());
    overlay.compute_content_hash();

    let (tx, rx) = mpsc::channel();
    let startup = Arc::new(StartupState::default());
    let mut handle = None;
    start_python_backend_with_ipc(
        &overlay,
        &python,
        move |event| tx.send(event),
        &mut PackedMetrics::new(),
        startup.clone(),
        |backend| {
            handle = Some(backend);
            Ok(())
        },
    )
    .unwrap();
    (handle.unwrap(), rx, startup)
}

#[rstest]
#[case("raise SystemExit(23)", "stdout closed before ready")]
#[case(
    "import time; print('invalid', flush=True); time.sleep(90)",
    "Invalid ready signal"
)]
#[case("import time; time.sleep(90)", "within 30 seconds")]
fn initialization_failure_reports_error_and_reaps_process(
    #[case] script: &str,
    #[case] expected: &str,
) {
    let (backend, rx, startup) = launch(script);
    let deadline = Instant::now() + Duration::from_secs(45);
    let error = loop {
        match rx.recv_timeout(deadline.saturating_duration_since(Instant::now())) {
            Ok(UserEvent::ShowError { message, .. }) => break message,
            Ok(UserEvent::PythonReady { .. }) => break "unexpected ready event".into(),
            Err(e) => break e.to_string(),
            _ => {}
        }
    };
    let terminated = !backend.is_alive();
    startup.fail();
    backend.shutdown();
    assert!(error.contains(expected), "{error}");
    assert!(terminated);
    assert!(!startup.is_ready());
}
