use super::keys::*;
use super::runner::run_loop;
use crate::config::SshTunnelConfig;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::process::{Child, Stdio};
use std::sync::{mpsc, Arc, Mutex, OnceLock};

pub(crate) const SSH_CONNECT_TIMEOUT_SECS: u64 = 10;

#[derive(Clone, Debug, PartialEq)]
pub enum TunnelState {
    Stopped,
    Starting,
    Connected { port: u16 },
    Reconnecting {
        attempt: u32,
        last_error: Option<String>,
    },
    Failed { message: String, detail: String },
}

pub(crate) enum TunnelCmd {
    Start(SshTunnelConfig),
    Stop,
    Shutdown,
}

pub struct SshTunnel {
    state: Arc<Mutex<TunnelState>>,
    log: Arc<Mutex<VecDeque<String>>>,
    tx: mpsc::Sender<TunnelCmd>,
    join: Arc<Mutex<Option<std::thread::JoinHandle<()>>>>,
}

static TUNNEL: OnceLock<SshTunnel> = OnceLock::new();

pub fn global_tunnel() -> &'static SshTunnel {
    TUNNEL.get_or_init(SshTunnel::new)
}

impl SshTunnel {
    pub fn new() -> Self {
        let state = Arc::new(Mutex::new(TunnelState::Stopped));
        let errors = Arc::new(Mutex::new(VecDeque::<String>::new()));
        let log = Arc::new(Mutex::new(VecDeque::<String>::new()));
        let (tx, rx) = mpsc::channel();
        let thread_state = Arc::clone(&state);
        let thread_errors = Arc::clone(&errors);
        let thread_log = Arc::clone(&log);
        let join =
            std::thread::spawn(move || run_loop(rx, thread_state, thread_errors, thread_log));
        Self {
            state,
            log,
            tx,
            join: Arc::new(Mutex::new(Some(join))),
        }
    }

    pub fn state(&self) -> TunnelState {
        lock_state(&self.state).clone()
    }

    pub fn connected_port(&self) -> Option<u16> {
        match self.state() {
            TunnelState::Connected { port } => Some(port),
            _ => None,
        }
    }

    pub fn tunnel_ready(&self) -> bool {
        self.connected_port().is_some()
    }

    pub fn last_error(&self) -> Option<String> {
        match self.state() {
            TunnelState::Reconnecting { last_error, .. } => last_error,
            TunnelState::Failed { message, .. } => Some(message),
            _ => None,
        }
    }

    pub fn recent_log(&self) -> Vec<String> {
        let guard = self
            .log
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let all: Vec<String> = guard.iter().cloned().collect();
        let start = all.len().saturating_sub(15);
        all[start..].to_vec()
    }

    pub fn start(&self, cfg: &SshTunnelConfig) -> Result<(), String> {
        if let Err(error) = validate(cfg) {
            set_state(
                &self.state,
                TunnelState::Failed {
                    message: error.clone(),
                    detail: String::new(),
                },
            );
            return Err(error);
        }
        set_state(&self.state, TunnelState::Starting);
        self.tx.send(TunnelCmd::Start(cfg.clone())).map_err(|_| {
            set_state(
                &self.state,
                TunnelState::Failed {
                    message: "Супервизор туннеля недоступен".to_string(),
                    detail: String::new(),
                },
            );
            "Супервизор туннеля недоступен".to_string()
        })
    }

    pub fn stop(&self) {
        set_state(&self.state, TunnelState::Stopped);
        let _ = self.tx.send(TunnelCmd::Stop);
    }

    pub fn shutdown(&self) {
        let _ = self.tx.send(TunnelCmd::Shutdown);
        let handle = self
            .join
            .lock()
            .map(|mut guard| guard.take())
            .unwrap_or(None);
        if let Some(handle) = handle {
            let _ = handle.join();
        }
    }
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        let _ = self.tx.send(TunnelCmd::Shutdown);
    }
}

fn lock_state(state: &Arc<Mutex<TunnelState>>) -> std::sync::MutexGuard<'_, TunnelState> {
    state
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

pub(crate) fn set_state(state: &Arc<Mutex<TunnelState>>, next: TunnelState) {
    *lock_state(state) = next;
}

pub(crate) fn spawn_reader(
    stderr: std::process::ChildStderr,
    errors: Arc<Mutex<VecDeque<String>>>,
    log: Arc<Mutex<VecDeque<String>>>,
) {
    std::thread::spawn(move || {
        let reader = BufReader::new(stderr);
        for line in reader.lines() {
            let Ok(line) = line else { break };
            let trimmed = line.trim().to_string();
            if let Ok(mut guard) = errors.lock() {
                guard.push_back(trimmed.clone());
                while guard.len() > 20 {
                    guard.pop_front();
                }
            }
            if let Ok(mut guard) = log.lock() {
                guard.push_back(trimmed);
                while guard.len() > 40 {
                    guard.pop_front();
                }
            }
        }
    });
}

pub(crate) fn spawn_ssh(
    cfg: &SshTunnelConfig,
    port: u16,
    errors: &Arc<Mutex<VecDeque<String>>>,
    log: &Arc<Mutex<VecDeque<String>>>,
) -> std::io::Result<Child> {
    let mut command = hidden_command(&ssh_exe());
    command
        .arg("-T")
        .arg("-N")
        .arg("-D")
        .arg(format!("127.0.0.1:{port}"))
        .arg("-p")
        .arg(cfg.ssh_port.to_string());
    if std::env::var("CASTHYAST_SSH_VERBOSE").as_deref() == Ok("1") {
        command.arg("-v");
    }
    for identity in identity_candidates(cfg) {
        command.arg("-i").arg(identity);
    }
    command
        .arg("-o")
        .arg("BatchMode=yes")
        .arg("-o")
        .arg("ExitOnForwardFailure=yes")
        .arg("-o")
        .arg("ServerAliveInterval=30")
        .arg("-o")
        .arg("ServerAliveCountMax=3")
        .arg("-o")
        .arg(format!("ConnectTimeout={SSH_CONNECT_TIMEOUT_SECS}"))
        .arg("-o")
        .arg("ConnectionAttempts=1")
        .arg("-o")
        .arg("StrictHostKeyChecking=accept-new")
        .arg(format!("{}@{}", cfg.user.trim(), cfg.host.trim()))
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped());
    if let Ok(mut guard) = errors.lock() {
        guard.clear();
    }
    let mut child = command.spawn()?;
    if let Some(stderr) = child.stderr.take() {
        spawn_reader(stderr, Arc::clone(errors), Arc::clone(log));
    }
    Ok(child)
}
