use auroraview_cli::packed::startup::{
    has_compiled_loading_bridge, read_ready, NavigationEvent, NavigationGate, PongDeadline,
    StartupState,
};
use rstest::rstest;
use std::io::{BufRead, Cursor};
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

fn python_command() -> &'static str {
    if Command::new("python3")
        .arg("--version")
        .output()
        .map(|output| output.status.success())
        .unwrap_or(false)
    {
        "python3"
    } else {
        "python"
    }
}

#[rstest]
#[case(r#"{"type":"ready","handlers":[]}"#, true)]
#[case(r#"{"type":"ready","handlers":["echo"]}"#, true)]
#[case(r#"{"type":"other","handlers":[]}"#, false)]
#[case(r#"{"type":"ready","handlers":[1]}"#, false)]
#[case(r#"{"type":"ready"}"#, false)]
#[case("invalid JSON", false)]
#[case("", false)]
fn handshake_validation(#[case] line: &str, #[case] valid: bool) {
    assert_eq!(read_ready(&mut Cursor::new(line)).is_ok(), valid);
}

#[rstest]
fn handshake_preserves_responses() {
    let mut reader = Cursor::new("{\"type\":\"ready\",\"handlers\":[]}\nresponse\n");
    assert!(read_ready(&mut reader).unwrap().is_empty());
    let mut next = String::new();
    reader.read_line(&mut next).unwrap();
    assert_eq!(next, "response\n");
}

#[rstest]
#[case(false, &["loading/index.html"], false)]
#[case(true, &["loading/index.html"], false)]
#[case(true, &["loading/index.html", "loading/loading.abcd.js"], true)]
fn compiled_loading_bridge_requires_page_and_script(
    #[case] page_html: bool,
    #[case] paths: &[&str],
    #[case] expected: bool,
) {
    let paths = paths
        .iter()
        .map(|path| (*path).to_string())
        .collect::<Vec<_>>();
    assert_eq!(has_compiled_loading_bridge(page_html, &paths), expected);
}

#[test]
fn navigation_gate_handles_ready_events_in_either_order_once() {
    let mut missing = NavigationGate::new(false);
    assert!(missing.observe(NavigationEvent::BackendReady));
    assert!(!missing.observe(NavigationEvent::BackendReady));
    assert!(!missing.observe(NavigationEvent::NavigateToApp));

    for order in [
        [
            NavigationEvent::LoadingScreenReady,
            NavigationEvent::BackendReady,
            NavigationEvent::NavigateToApp,
        ],
        [
            NavigationEvent::BackendReady,
            NavigationEvent::LoadingScreenReady,
            NavigationEvent::NavigateToApp,
        ],
    ] {
        let mut gate = NavigationGate::new(true);
        assert!(!gate.observe(order[0]));
        assert!(!gate.observe(order[1]));
        assert!(gate.observe(order[2]));
        assert!(!gate.observe(NavigationEvent::NavigateToApp));
    }
}

#[rstest]
fn handshake_read_error_fails() {
    struct Broken;
    impl std::io::Read for Broken {
        fn read(&mut self, _: &mut [u8]) -> std::io::Result<usize> {
            Err(std::io::Error::from(std::io::ErrorKind::BrokenPipe))
        }
    }
    assert!(read_ready(&mut std::io::BufReader::new(Broken)).is_err());
}

#[rstest]
fn failed_start_cannot_be_revived() {
    let state = StartupState::default();
    assert!(state.fail());
    assert!(!state.ready());
    assert!(!state.fail());
    assert!(!state.is_ready());
}

#[rstest]
#[case(7)]
#[case(9)]
#[case(11)]
fn pong_window_starts_at_handshake(#[case] startup_seconds: u64) {
    let spawned = Instant::now();
    let ready = spawned + Duration::from_secs(startup_seconds);
    let mut deadline = PongDeadline::default();
    assert!(!deadline.expired(ready));
    deadline.refresh(ready);
    let pong = ready + Duration::from_millis(200);
    assert!(!deadline.expired(pong));
    deadline.refresh(pong);
    assert!(!deadline.expired(pong + Duration::from_millis(7999)));
    assert!(deadline.expired(pong + Duration::from_secs(8)));
}

#[rstest]
fn startup_result_has_one_winner() {
    let state = StartupState::default();
    let child = Command::new(python_command())
        .args(["-c", "pass"])
        .spawn()
        .unwrap();
    let child = Arc::new(std::sync::Mutex::new(child));
    state
        .track(child.clone(), Instant::now() + Duration::from_secs(30))
        .unwrap();
    std::thread::scope(|scope| {
        let ready = scope.spawn(|| state.ready());
        let failed = scope.spawn(|| state.fail());
        assert_ne!(ready.join().unwrap(), failed.join().unwrap());
    });
    child.lock().unwrap().wait().unwrap();
}

#[rstest]
#[case(true)]
#[case(false)]
fn startup_deadline_reaps_child_even_if_spawn_finishes_late(#[case] registered: bool) {
    let child = Command::new(python_command())
        .args(["-c", "import time; time.sleep(60)"])
        .spawn()
        .unwrap();
    let child = Arc::new(std::sync::Mutex::new(child));
    let startup = StartupState::default();
    if registered {
        startup
            .track(child.clone(), Instant::now() + Duration::from_secs(30))
            .unwrap();
    }
    assert!(startup.wait_for_deadline(
        Instant::now(),
        Instant::now() + Duration::from_millis(80),
        || {}
    ));
    if !registered {
        assert!(startup
            .track(child.clone(), Instant::now() + Duration::from_secs(30))
            .is_err());
    }
    assert!(child.lock().unwrap().try_wait().unwrap().is_some());
    assert!(!startup.ready());
}

#[rstest]
fn reader_cannot_win_after_the_deadline_before_watchdog_runs() {
    let mut child = Command::new(python_command())
        .args(["-u", "-c", r#"print('{"type":"ready","handlers":[]}')"#])
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let state = StartupState::default();
    let child = Arc::new(std::sync::Mutex::new(child));
    state.track(child.clone(), Instant::now()).unwrap();
    assert!(read_ready(&mut std::io::BufReader::new(stdout)).is_ok());
    assert!(!state.ready());
    assert!(state.fail());
    assert!(child.lock().unwrap().try_wait().unwrap().is_some());
}

#[rstest]
fn genuine_ready_after_the_slow_warning_is_accepted_once() {
    let mut child = Command::new(python_command())
        .args([
            "-u",
            "-c",
            r#"import sys
sys.stdin.readline()
print('{"type":"ready","handlers":[]}', flush=True)"#,
        ])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let child = Arc::new(std::sync::Mutex::new(child));
    let state = Arc::new(StartupState::default());
    let deadline = Instant::now() + Duration::from_secs(2);
    state.track(child.clone(), deadline).unwrap();
    let timer = state.clone();
    let guard = std::thread::spawn(move || {
        timer.wait_for_deadline(Instant::now(), deadline, || {
            use std::io::Write;
            writeln!(stdin, "continue").unwrap();
        })
    });
    let handlers = read_ready(&mut std::io::BufReader::new(stdout)).unwrap();
    assert!(handlers.is_empty());
    assert!(state.ready());
    assert!(!state.ready());
    assert!(!guard.join().unwrap());
    child.lock().unwrap().wait().unwrap();
}
