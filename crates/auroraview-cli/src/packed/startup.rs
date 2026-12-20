//! Startup transitions shared by the handshake reader and deadline guard.

use std::io::BufRead;
use std::process::Child;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

/// Pong deadlines only run after the handshake has completed.
#[derive(Default)]
pub struct PongDeadline(Option<Instant>);

impl PongDeadline {
    /// Begin monitoring, or refresh the deadline after a pong.
    pub fn refresh(&mut self, now: Instant) {
        self.0 = Some(now);
    }

    /// Detect a missing pong without charging time spent starting Python.
    pub fn expired(&self, now: Instant) -> bool {
        self.0
            .is_some_and(|last| now.duration_since(last) >= Duration::from_secs(8))
    }
}

#[derive(Default)]
enum Phase {
    #[default]
    Preparing,
    Waiting {
        child: Arc<Mutex<Child>>,
        deadline: Instant,
    },
    Ready,
    Failed,
}

/// The reader, watchdog and window-close path share one terminal decision.
#[derive(Default)]
pub struct StartupState(Mutex<Phase>);

impl StartupState {
    pub fn is_starting(&self) -> bool {
        matches!(
            *self.0.lock().unwrap(),
            Phase::Preparing | Phase::Waiting { .. }
        )
    }

    /// Take responsibility for reaping a child until its handshake is accepted.
    pub fn track(&self, child: Arc<Mutex<Child>>, deadline: Instant) -> std::io::Result<()> {
        let mut phase = self.0.lock().unwrap();
        if !matches!(*phase, Phase::Preparing) {
            drop(phase);
            reap(&mut child.lock().unwrap())?;
            return Err(std::io::Error::new(
                std::io::ErrorKind::Interrupted,
                "backend startup already ended",
            ));
        }
        *phase = Phase::Waiting { child, deadline };
        Ok(())
    }

    pub fn wait_for_deadline(
        &self,
        warning: Instant,
        deadline: Instant,
        warn: impl FnOnce(),
    ) -> bool {
        std::thread::sleep(
            warning
                .min(deadline)
                .saturating_duration_since(Instant::now()),
        );
        if !self.is_starting() {
            return false;
        }
        if Instant::now() < deadline {
            warn();
        }
        std::thread::sleep(deadline.saturating_duration_since(Instant::now()));
        self.fail()
    }

    pub fn ready(&self) -> bool {
        let mut phase = self.0.lock().unwrap();
        match &*phase {
            Phase::Waiting { deadline, .. } if Instant::now() >= *deadline => return false,
            Phase::Waiting { .. } => {}
            _ => return false,
        }
        *phase = Phase::Ready;
        true
    }

    pub fn fail(&self) -> bool {
        let previous = {
            let mut phase = self.0.lock().unwrap();
            if matches!(*phase, Phase::Ready | Phase::Failed) {
                return false;
            }
            std::mem::replace(&mut *phase, Phase::Failed)
        };
        if let Phase::Waiting { child, .. } = previous {
            if let Err(error) = reap(&mut child.lock().unwrap()) {
                tracing::warn!("Could not reap failed Python backend: {error}");
            }
        }
        true
    }

    pub fn is_ready(&self) -> bool {
        matches!(*self.0.lock().unwrap(), Phase::Ready)
    }
}

pub(super) fn reap(child: &mut Child) -> std::io::Result<()> {
    if child.try_wait()?.is_none() {
        child.kill()?;
        child.wait()?;
    }
    Ok(())
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NavigationEvent {
    BackendReady,
    LoadingScreenReady,
    NavigateToApp,
}

#[derive(Debug, Clone, Copy)]
pub struct NavigationGate {
    loading_bridge: bool,
    backend_ready: bool,
    loading_screen_ready: bool,
    navigated: bool,
}

impl NavigationGate {
    pub fn new(loading_bridge: bool) -> Self {
        Self {
            loading_bridge,
            backend_ready: false,
            loading_screen_ready: false,
            navigated: false,
        }
    }

    pub fn observe(&mut self, event: NavigationEvent) -> bool {
        match event {
            NavigationEvent::BackendReady => {
                self.backend_ready = true;
                if !self.loading_bridge {
                    return self.navigate_once();
                }
            }
            NavigationEvent::LoadingScreenReady => {
                self.loading_screen_ready = true;
            }
            NavigationEvent::NavigateToApp => {
                if self.backend_ready && self.loading_screen_ready {
                    return self.navigate_once();
                }
            }
        }
        false
    }

    fn navigate_once(&mut self) -> bool {
        if self.navigated {
            return false;
        }
        self.navigated = true;
        true
    }

    pub fn navigation_failed(&mut self) {
        self.navigated = false;
    }
}

#[doc(hidden)]
pub fn has_compiled_loading_bridge(page_html: bool, asset_paths: &[String]) -> bool {
    page_html
        && asset_paths
            .iter()
            .any(|path| path.starts_with("loading/") && path.ends_with(".js"))
}

/// Read exactly one handshake, preserving subsequent response lines.
pub fn read_ready(reader: &mut impl BufRead) -> Result<Vec<String>, String> {
    let mut line = String::new();
    match reader.read_line(&mut line) {
        Ok(0) => Err("Python stdout closed before ready signal".to_string()),
        Ok(_) => parse_ready(line.trim()),
        Err(e) => Err(format!("Failed to read ready signal: {e}")),
    }
}

/// Parse the first protocol line; an empty handler list is valid.
pub fn parse_ready(line: &str) -> Result<Vec<String>, String> {
    #[derive(serde::Deserialize)]
    struct Ready {
        #[serde(rename = "type")]
        kind: String,
        handlers: Vec<String>,
    }
    let ready: Ready =
        serde_json::from_str(line).map_err(|e| format!("Invalid ready signal: {e}"))?;
    if ready.kind != "ready" {
        return Err("Expected Python ready signal".to_string());
    }
    Ok(ready.handlers)
}
