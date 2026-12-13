use crate::config::SshTunnelConfig;
use std::collections::VecDeque;
use std::io::{BufRead, BufReader};
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::{mpsc, Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

#[derive(Clone, Debug, PartialEq)]
pub enum TunnelState {
    Stopped,
    Starting,
    Connected { port: u16 },
    Reconnecting { attempt: u32 },
    Failed { message: String, detail: String },
}

enum TunnelCmd {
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

fn set_state(state: &Arc<Mutex<TunnelState>>, next: TunnelState) {
    *lock_state(state) = next;
}

pub fn validate(cfg: &SshTunnelConfig) -> Result<(), String> {
    if cfg.host.trim().is_empty() || cfg.host.chars().any(|ch| ch.is_whitespace()) {
        return Err("Не указан корректный хост SSH".to_string());
    }
    if cfg.user.trim().is_empty() || cfg.user.chars().any(|ch| ch.is_whitespace()) {
        return Err("Не указан корректный пользователь SSH".to_string());
    }
    if cfg.ssh_port == 0 {
        return Err("Некорректный порт SSH".to_string());
    }
    if cfg.local_port != 0 && cfg.local_port < 1024 {
        return Err("Локальный порт должен быть от 1024 или 0 (авто)".to_string());
    }
    let identity = cfg.identity_file.trim();
    if !identity.is_empty() && !Path::new(identity).exists() {
        return Err(format!("Файл ключа не найден: {identity}"));
    }
    Ok(())
}

#[derive(Clone, Debug, PartialEq)]
enum ErrKind {
    Bind,
    Terminal,
    Retryable,
}

fn classify(text: &str) -> (String, ErrKind) {
    let lowered = text.to_ascii_lowercase();
    if lowered.contains("host key verification failed")
        || lowered.contains("remote host identification has changed")
    {
        return (
            "Проверка ключа сервера не пройдена".to_string(),
            ErrKind::Terminal,
        );
    }
    if lowered.contains("bad permissions") || lowered.contains("unprotected private key") {
        return (
            "Права на файл ключа слишком открыты".to_string(),
            ErrKind::Terminal,
        );
    }
    if lowered.contains("permission denied") {
        return (
            "Доступ запрещён: проверьте ключ и пользователя".to_string(),
            ErrKind::Terminal,
        );
    }
    if lowered.contains("address already in use")
        || lowered.contains("cannot listen to port")
        || lowered.contains("bind:")
    {
        return ("Локальный порт уже занят".to_string(), ErrKind::Bind);
    }
    if lowered.contains("could not resolve")
        || lowered.contains("name or service not known")
        || lowered.contains("temporary failure in name resolution")
    {
        return ("Не удаётся найти сервер".to_string(), ErrKind::Retryable);
    }
    if lowered.contains("connection timed out")
        || lowered.contains("timed out")
        || lowered.contains("connection refused")
        || lowered.contains("network is unreachable")
        || lowered.contains("connection closed")
        || lowered.contains("banner exchange")
    {
        return (
            "Не удалось подключиться к серверу".to_string(),
            ErrKind::Retryable,
        );
    }
    ("SSH-туннель завершён".to_string(), ErrKind::Retryable)
}

fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(match attempt {
        0 | 1 => 2,
        2 => 5,
        3 => 15,
        _ => 30,
    })
}

fn pick_free_port() -> Option<u16> {
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    listener.local_addr().ok().map(|addr| addr.port())
}

fn ssh_exe() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let candidate = Path::new(&root)
        .join("System32")
        .join("OpenSSH")
        .join("ssh.exe");
    if candidate.exists() {
        candidate.display().to_string()
    } else {
        "ssh".to_string()
    }
}

fn hidden_command(program: &str) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

fn ssh_available() -> bool {
    match hidden_command(&ssh_exe()).arg("-V").output() {
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            output.status.success() || stderr.contains("OpenSSH") || stdout.contains("OpenSSH")
        }
        Err(_) => false,
    }
}

fn take_errors(errors: &Arc<Mutex<VecDeque<String>>>) -> String {
    match errors.lock() {
        Ok(mut guard) => guard.drain(..).collect::<Vec<_>>().join("\n"),
        Err(poisoned) => poisoned
            .into_inner()
            .drain(..)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

fn last_line(text: &str) -> String {
    let line = text
        .lines()
        .rev()
        .map(|item| item.trim())
        .find(|item| !item.is_empty())
        .unwrap_or("");
    let clean: String = line.chars().filter(|ch| !ch.is_control()).collect();
    if clean.chars().count() > 160 {
        clean.chars().take(160).collect()
    } else {
        clean
    }
}

fn ssh_dir() -> Option<PathBuf> {
    let base = std::env::var("USERPROFILE")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            std::env::var("HOME")
                .ok()
                .filter(|value| !value.trim().is_empty())
        })?;
    Some(Path::new(&base).join(".ssh"))
}

fn identity_candidates(cfg: &SshTunnelConfig) -> Vec<PathBuf> {
    let mut candidates: Vec<PathBuf> = Vec::new();
    let explicit = cfg.identity_file.trim();
    if !explicit.is_empty() {
        candidates.push(PathBuf::from(explicit));
    }
    if let Some(dir) = ssh_dir() {
        if let Ok(entries) = std::fs::read_dir(&dir) {
            let mut discovered: Vec<PathBuf> = entries
                .flatten()
                .filter_map(|entry| {
                    let path = entry.path();
                    let name = path.file_name()?.to_string_lossy().into_owned();
                    if path.is_file() && name.starts_with("id_") && !name.ends_with(".pub") {
                        Some(path)
                    } else {
                        None
                    }
                })
                .collect();
            discovered.sort();
            for path in discovered {
                if !candidates.contains(&path) {
                    candidates.push(path);
                }
            }
        }
    }
    candidates
}

fn primary_identity(cfg: &SshTunnelConfig) -> Option<PathBuf> {
    let explicit = cfg.identity_file.trim();
    if !explicit.is_empty() {
        return Some(PathBuf::from(explicit));
    }
    let candidate = ssh_dir()?.join("id_ed25519");
    if candidate.exists() {
        Some(candidate)
    } else {
        None
    }
}

pub(crate) fn ssh_keygen_exe() -> String {
    let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_string());
    let candidate = Path::new(&root)
        .join("System32")
        .join("OpenSSH")
        .join("ssh-keygen.exe");
    if candidate.exists() {
        candidate.display().to_string()
    } else {
        "ssh-keygen".to_string()
    }
}

fn key_needs_passphrase(path: &Path) -> Option<String> {
    let output = hidden_command(&ssh_keygen_exe())
        .arg("-y")
        .arg("-P")
        .arg("")
        .arg("-f")
        .arg(path)
        .output()
        .ok()?;
    if output.status.success() {
        return None;
    }
    let stderr = String::from_utf8_lossy(&output.stderr).to_string();
    let lowered = stderr.to_ascii_lowercase();
    if lowered.contains("passphrase") || lowered.contains("incorrect") {
        Some(last_line(&stderr))
    } else {
        None
    }
}

fn spawn_reader(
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

fn spawn_ssh(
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
        .arg("ConnectTimeout=10")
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

enum Attempt {
    Running(Child, u16),
    Retryable(String, String),
    Terminal(String, String),
}

fn spawn_attempt(
    cfg: &SshTunnelConfig,
    errors: &Arc<Mutex<VecDeque<String>>>,
    log: &Arc<Mutex<VecDeque<String>>>,
) -> Attempt {
    if let Err(error) = validate(cfg) {
        return Attempt::Terminal(error, String::new());
    }
    if !ssh_available() {
        return Attempt::Terminal("Не найден OpenSSH (ssh.exe). Установите OpenSSH Client или используйте режим Внешний прокси".to_string(), String::new());
    }
    if let Some(primary) = primary_identity(cfg) {
        if let Some(detail) = key_needs_passphrase(&primary) {
            return Attempt::Terminal(
                "Ключ защищён паролем: скрытый процесс не может ввести пароль".to_string(),
                detail,
            );
        }
    }
    let manual = cfg.local_port != 0;
    let tries = if manual { 1 } else { 5 };
    for _ in 0..tries {
        let port = if manual {
            cfg.local_port
        } else {
            match pick_free_port() {
                Some(port) => port,
                None => continue,
            }
        };
        let mut child = match spawn_ssh(cfg, port, errors, log) {
            Ok(child) => child,
            Err(_) => {
                if manual {
                    return Attempt::Terminal(
                        "Не удалось запустить ssh.exe".to_string(),
                        String::new(),
                    );
                }
                continue;
            }
        };
        std::thread::sleep(Duration::from_millis(350));
        match child.try_wait() {
            Ok(Some(_)) => {
                let text = take_errors(errors);
                let detail = last_line(&text);
                let (message, kind) = classify(&text);
                match kind {
                    ErrKind::Bind => {
                        if manual {
                            return Attempt::Terminal(message, detail);
                        }
                        continue;
                    }
                    ErrKind::Terminal => return Attempt::Terminal(message, detail),
                    ErrKind::Retryable => return Attempt::Retryable(message, detail),
                }
            }
            Ok(None) => return Attempt::Running(child, port),
            Err(_) => return Attempt::Retryable("SSH-туннель завершён".to_string(), String::new()),
        }
    }
    Attempt::Retryable(
        "Не удалось подобрать свободный локальный порт".to_string(),
        String::new(),
    )
}

fn tunnel_listening(port: u16) -> bool {
    let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port));
    TcpStream::connect_timeout(&addr, Duration::from_millis(150)).is_ok()
}

fn kill_child(child: &mut Option<Child>) {
    if let Some(mut process) = child.take() {
        let _ = process.kill();
        let _ = process.wait();
    }
}

fn run_loop(
    rx: mpsc::Receiver<TunnelCmd>,
    state: Arc<Mutex<TunnelState>>,
    errors: Arc<Mutex<VecDeque<String>>>,
    log: Arc<Mutex<VecDeque<String>>>,
) {
    let mut child: Option<Child> = None;
    let mut pending_port: Option<u16> = None;
    let mut connected_since: Option<Instant> = None;
    let mut cfg: Option<SshTunnelConfig> = None;
    let mut attempt: u32 = 0;
    let mut retry_at: Option<Instant> = None;
    loop {
        let command = match rx.recv_timeout(Duration::from_millis(200)) {
            Ok(command) => Some(command),
            Err(mpsc::RecvTimeoutError::Timeout) => None,
            Err(mpsc::RecvTimeoutError::Disconnected) => {
                kill_child(&mut child);
                break;
            }
        };
        if let Some(command) = command {
            match command {
                TunnelCmd::Start(next_cfg) => {
                    kill_child(&mut child);
                    pending_port = None;
                    connected_since = None;
                    cfg = Some(next_cfg);
                    attempt = 0;
                    retry_at = Some(Instant::now());
                    set_state(&state, TunnelState::Starting);
                }
                TunnelCmd::Stop => {
                    kill_child(&mut child);
                    pending_port = None;
                    connected_since = None;
                    cfg = None;
                    attempt = 0;
                    retry_at = None;
                    set_state(&state, TunnelState::Stopped);
                }
                TunnelCmd::Shutdown => {
                    kill_child(&mut child);
                    set_state(&state, TunnelState::Stopped);
                    break;
                }
            }
        }
        if let Some(current) = child.as_mut() {
            match current.try_wait() {
                Ok(Some(_)) => {
                    child = None;
                    pending_port = None;
                    let stable = connected_since
                        .map(|since| since.elapsed() >= Duration::from_secs(60))
                        .unwrap_or(false);
                    connected_since = None;
                    if stable {
                        attempt = 0;
                    }
                    if cfg.is_some() {
                        let reconnect =
                            cfg.as_ref().map(|active| active.reconnect).unwrap_or(false);
                        let manual_port = cfg
                            .as_ref()
                            .map(|active| active.local_port != 0)
                            .unwrap_or(false);
                        let text = take_errors(&errors);
                        let detail = last_line(&text);
                        let (message, kind) = classify(&text);
                        match kind {
                            ErrKind::Terminal => {
                                set_state(&state, TunnelState::Failed { message, detail });
                                cfg = None;
                                retry_at = None;
                            }
                            ErrKind::Bind if manual_port => {
                                set_state(&state, TunnelState::Failed { message, detail });
                                cfg = None;
                                retry_at = None;
                            }
                            _ => {
                                if reconnect {
                                    attempt += 1;
                                    set_state(&state, TunnelState::Reconnecting { attempt });
                                    retry_at = Some(Instant::now() + backoff(attempt));
                                } else {
                                    set_state(&state, TunnelState::Failed { message, detail });
                                    cfg = None;
                                    retry_at = None;
                                }
                            }
                        }
                    }
                }
                Ok(None) => {
                    if connected_since
                        .map(|since| since.elapsed() >= Duration::from_secs(60))
                        .unwrap_or(false)
                    {
                        attempt = 0;
                    }
                    if pending_port.is_some() && tunnel_listening(pending_port.unwrap()) {
                        let port = pending_port.take().unwrap();
                        connected_since = Some(Instant::now());
                        set_state(&state, TunnelState::Connected { port });
                        attempt = 0;
                    }
                }
                Err(_) => {
                    child = None;
                    pending_port = None;
                    connected_since = None;
                }
            }
        }
        if child.is_none() && pending_port.is_none() {
            if let Some(active_cfg) = cfg.clone() {
                if retry_at.map(|at| Instant::now() >= at).unwrap_or(false) {
                    set_state(&state, TunnelState::Starting);
                    match spawn_attempt(&active_cfg, &errors, &log) {
                        Attempt::Running(process, port) => {
                            child = Some(process);
                            pending_port = Some(port);
                            retry_at = None;
                        }
                        Attempt::Retryable(message, detail) => {
                            if active_cfg.reconnect {
                                attempt += 1;
                                set_state(&state, TunnelState::Reconnecting { attempt });
                                retry_at = Some(Instant::now() + backoff(attempt));
                            } else {
                                set_state(&state, TunnelState::Failed { message, detail });
                                cfg = None;
                                retry_at = None;
                            }
                        }
                        Attempt::Terminal(message, detail) => {
                            set_state(&state, TunnelState::Failed { message, detail });
                            cfg = None;
                            retry_at = None;
                        }
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn base_cfg() -> SshTunnelConfig {
        SshTunnelConfig {
            host: "vps.example.com".to_string(),
            user: "agent".to_string(),
            ssh_port: 22,
            identity_file: String::new(),
            local_port: 0,
            auto_connect: true,
            reconnect: true,
            show_exit_ip: true,
        }
    }

    #[test]
    fn validate_rejects_bad_fields() {
        let mut cfg = base_cfg();
        cfg.host = String::new();
        assert!(validate(&cfg).is_err());
        cfg = base_cfg();
        cfg.user = "a b".to_string();
        assert!(validate(&cfg).is_err());
        cfg = base_cfg();
        cfg.ssh_port = 0;
        assert!(validate(&cfg).is_err());
        cfg = base_cfg();
        cfg.local_port = 80;
        assert!(validate(&cfg).is_err());
        cfg = base_cfg();
        cfg.identity_file = "C:\\definitely\\missing\\key_ed25519".to_string();
        assert!(validate(&cfg).is_err());
        assert!(validate(&base_cfg()).is_ok());
    }

    #[test]
    fn classify_maps_known_errors() {
        assert_eq!(classify("bind: Address already in use").1, ErrKind::Bind);
        assert_eq!(
            classify("Permission denied (publickey).").1,
            ErrKind::Terminal
        );
        assert_eq!(
            classify("Host key verification failed.").1,
            ErrKind::Terminal
        );
        assert_eq!(
            classify("ssh: connect to host x port 22: Connection timed out").1,
            ErrKind::Retryable
        );
        assert_eq!(
            classify("ssh: Could not resolve hostname x").1,
            ErrKind::Retryable
        );
    }

    #[test]
    fn backoff_sequence_and_free_port() {
        assert_eq!(backoff(1), Duration::from_secs(2));
        assert_eq!(backoff(2), Duration::from_secs(5));
        assert_eq!(backoff(3), Duration::from_secs(15));
        assert_eq!(backoff(9), Duration::from_secs(30));
        let port = pick_free_port().expect("free port");
        assert_ne!(port, 0);
    }
}
