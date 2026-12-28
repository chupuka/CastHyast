use super::keys::*;
use super::tunnel::{set_state, spawn_ssh, TunnelCmd, TunnelState, SSH_CONNECT_TIMEOUT_SECS};
use crate::config::SshTunnelConfig;
use std::collections::VecDeque;
use std::net::{Ipv4Addr, SocketAddr, SocketAddrV4, TcpStream};
use std::process::Child;
use std::sync::mpsc;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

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

fn short_error(message: &str, detail: &str) -> String {
    let label = reason_label(&format!("{message} {detail}"));
    if label.is_empty() {
        message.to_string()
    } else {
        label
    }
}

fn apply_reconnect(
    state: &Arc<Mutex<TunnelState>>,
    attempt: &mut u32,
    message: String,
    detail: String,
    cfg: &mut Option<SshTunnelConfig>,
    retry_at: &mut Option<Instant>,
) {
    let last_error = short_error(&message, &detail);
    *attempt += 1;
    if *attempt > MAX_RECONNECT_ATTEMPTS {
        set_state(
            state,
            TunnelState::Failed {
                message: format!(
                    "Не удалось подключиться после {MAX_RECONNECT_ATTEMPTS} попыток: {last_error}"
                ),
                detail,
            },
        );
        *cfg = None;
        *retry_at = None;
    } else {
        set_state(
            state,
            TunnelState::Reconnecting {
                attempt: *attempt,
                last_error: Some(last_error),
            },
        );
        *retry_at = Some(Instant::now() + backoff(*attempt));
    }
}

fn tunnel_listening(port: u16) -> bool {
    let addr = SocketAddr::V4(SocketAddrV4::new(Ipv4Addr::LOCALHOST, port));
    match TcpStream::connect_timeout(&addr, Duration::from_millis(150)) {
        Ok(stream) => {
            let _ = stream.set_nodelay(true);
            true
        }
        Err(_) => false,
    }
}

fn kill_child(child: &mut Option<Child>) {
    if let Some(mut process) = child.take() {
        let _ = process.kill();
        let _ = process.wait();
    }
}

pub(crate) fn run_loop(
    rx: mpsc::Receiver<TunnelCmd>,
    state: Arc<Mutex<TunnelState>>,
    errors: Arc<Mutex<VecDeque<String>>>,
    log: Arc<Mutex<VecDeque<String>>>,
) {
    let mut child: Option<Child> = None;
    let mut pending_port: Option<u16> = None;
    let mut pending_since: Option<Instant> = None;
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
                    pending_since = None;
                    connected_since = None;
                    cfg = Some(next_cfg);
                    attempt = 0;
                    retry_at = Some(Instant::now());
                    set_state(&state, TunnelState::Starting);
                }
                TunnelCmd::Stop => {
                    kill_child(&mut child);
                    pending_port = None;
                    pending_since = None;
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
        let mut expired_failure: Option<(String, String, ErrKind)> = None;
        if let Some(current) = child.as_mut() {
            match current.try_wait() {
                Ok(Some(_)) => {
                    child = None;
                    pending_port = None;
                    pending_since = None;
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
                                    apply_reconnect(
                                        &state,
                                        &mut attempt,
                                        message,
                                        detail,
                                        &mut cfg,
                                        &mut retry_at,
                                    );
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
                        pending_since = None;
                        connected_since = Some(Instant::now());
                        set_state(&state, TunnelState::Connected { port });
                        attempt = 0;
                    } else if pending_since
                        .map(|since| {
                            since.elapsed() >= Duration::from_secs(SSH_CONNECT_TIMEOUT_SECS)
                        })
                        .unwrap_or(false)
                    {
                        let _ = current.kill();
                        let _ = current.wait();
                        std::thread::sleep(Duration::from_millis(100));
                        let text = take_errors(&errors);
                        let detail = last_line(&text);
                        let (mut message, kind) = classify(&text);
                        if kind != ErrKind::Terminal {
                            message = format!(
                                "Не удалось подключиться к серверу за {SSH_CONNECT_TIMEOUT_SECS} секунд — проверьте хост, порт и сеть"
                            );
                        }
                        expired_failure = Some((message, detail, kind));
                    }
                }
                Err(_) => {
                    child = None;
                    pending_port = None;
                    pending_since = None;
                    connected_since = None;
                }
            }
        }
        if let Some((message, detail, kind)) = expired_failure {
            child = None;
            pending_port = None;
            pending_since = None;
            connected_since = None;
            if cfg.is_some() {
                let reconnect = cfg
                    .as_ref()
                    .map(|active| active.reconnect)
                    .unwrap_or(false);
                match kind {
                    ErrKind::Terminal => {
                        set_state(&state, TunnelState::Failed { message, detail });
                        cfg = None;
                        retry_at = None;
                    }
                    _ if reconnect => {
                        apply_reconnect(&state, &mut attempt, message, detail, &mut cfg, &mut retry_at);
                    }
                    _ => {
                        set_state(&state, TunnelState::Failed { message, detail });
                        cfg = None;
                        retry_at = None;
                    }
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
                            pending_since = Some(Instant::now());
                            retry_at = None;
                        }
                        Attempt::Retryable(message, detail) => {
                            if active_cfg.reconnect {
                                apply_reconnect(
                                    &state,
                                    &mut attempt,
                                    message,
                                    detail,
                                    &mut cfg,
                                    &mut retry_at,
                                );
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
