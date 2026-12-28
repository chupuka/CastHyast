use crate::config::SshTunnelConfig;
use std::collections::VecDeque;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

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
pub(crate) enum ErrKind {
    Bind,
    Terminal,
    Retryable,
}

pub(crate) fn classify(text: &str) -> (String, ErrKind) {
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
    if lowered.contains("authentication failed")
        || (lowered.contains("publickey") && lowered.contains("denied"))
    {
        return (
            "Ключ отклонён сервером — добавьте его в authorized_keys".to_string(),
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

pub(crate) const MAX_RECONNECT_ATTEMPTS: u32 = 3;

pub(crate) fn reason_label(text: &str) -> String {
    let lowered = text.to_ascii_lowercase();
    if lowered.contains("timed out") || lowered.contains("timeout") || lowered.contains("banner exchange") {
        return "таймаут".to_string();
    }
    if lowered.contains("connection refused") {
        return "отказ в соединении".to_string();
    }
    if lowered.contains("permission denied")
        || lowered.contains("publickey")
        || lowered.contains("authentication failed")
        || lowered.contains("ключ")
    {
        return "ошибка ключа".to_string();
    }
    if lowered.contains("could not resolve") || lowered.contains("name or service not known") {
        return "не удаётся найти сервер".to_string();
    }
    if lowered.contains("connection closed") {
        return "соединение закрыто".to_string();
    }
    String::new()
}

pub(crate) fn backoff(attempt: u32) -> Duration {
    Duration::from_secs(match attempt {
        0 | 1 => 2,
        _ => 3,
    })
}

pub(crate) fn pick_free_port() -> Option<u16> {
    let listener = TcpListener::bind("127.0.0.1:0").ok()?;
    listener.local_addr().ok().map(|addr| addr.port())
}

pub(crate) fn ssh_exe() -> String {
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

pub(crate) fn hidden_command(program: &str) -> Command {
    let mut command = Command::new(program);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    command
}

pub(crate) fn ssh_available() -> bool {
    match hidden_command(&ssh_exe()).arg("-V").output() {
        Ok(output) => {
            let stderr = String::from_utf8_lossy(&output.stderr);
            let stdout = String::from_utf8_lossy(&output.stdout);
            output.status.success() || stderr.contains("OpenSSH") || stdout.contains("OpenSSH")
        }
        Err(_) => false,
    }
}

pub(crate) fn take_errors(errors: &Arc<Mutex<VecDeque<String>>>) -> String {
    match errors.lock() {
        Ok(mut guard) => guard.drain(..).collect::<Vec<_>>().join("\n"),
        Err(poisoned) => poisoned
            .into_inner()
            .drain(..)
            .collect::<Vec<_>>()
            .join("\n"),
    }
}

pub(crate) fn last_line(text: &str) -> String {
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

pub(crate) fn ssh_dir() -> Option<PathBuf> {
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

pub(crate) fn identity_candidates(cfg: &SshTunnelConfig) -> Vec<PathBuf> {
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

pub(crate) fn primary_identity(cfg: &SshTunnelConfig) -> Option<PathBuf> {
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

pub(crate) fn key_needs_passphrase(path: &Path) -> Option<String> {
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
        assert_eq!(backoff(2), Duration::from_secs(3));
        assert_eq!(backoff(3), Duration::from_secs(3));
        assert_eq!(backoff(9), Duration::from_secs(3));
        assert_eq!(MAX_RECONNECT_ATTEMPTS, 3);
        let port = pick_free_port().expect("free port");
        assert_ne!(port, 0);
    }
}
