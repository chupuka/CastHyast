pub mod keys;
pub mod runner;
pub mod tunnel;

pub(crate) use keys::ssh_keygen_exe;
pub use tunnel::{global_tunnel, TunnelState};

use crate::api;
use crate::config::{AppConfig, ProxyMode};
use crate::ui::CastApp;
use std::sync::mpsc;
use std::time::Instant;

impl CastApp {
    pub(crate) fn poll_tunnel(&mut self) {
        if self.config.proxy_mode != ProxyMode::Builtin {
            return;
        }
        let connected = crate::net::global_tunnel().tunnel_ready();
        if crate::net::global_tunnel().last_error().is_some() {
            self.exit_ip.clear();
        }
        if connected && !self.tunnel_was_connected && self.config.ssh.show_exit_ip {
            self.spawn_exit_ip_check();
        }
        self.tunnel_was_connected = connected;
    }

    pub(crate) fn spawn_exit_ip_check(&mut self) {
        if self.probe_rx.is_some() {
            return;
        }
        self.exit_ip = "проверка…".to_string();
        let (sender, receiver) = tokio::sync::mpsc::channel(1);
        self.probe_rx = Some(receiver);
        let config = self.config.clone();
        self.runtime.spawn(async move {
            let _ = sender.send(api::fetch_exit_ip(&config).await).await;
        });
    }

    pub(crate) fn poll_probe(&mut self) {
        let received = match self.probe_rx.as_mut() {
            Some(receiver) => receiver.try_recv(),
            None => return,
        };
        match received {
            Ok(Ok(ip)) => {
                self.probe_rx = None;
                self.exit_ip = format!("внешний IP: {ip}");
            }
            Ok(Err(error)) => {
                self.probe_rx = None;
                self.exit_ip = format!("Ошибка проверки: {error}");
            }
            Err(tokio::sync::mpsc::error::TryRecvError::Disconnected) => {
                self.probe_rx = None;
            }
            Err(tokio::sync::mpsc::error::TryRecvError::Empty) => {}
        }
    }

    pub(crate) fn poll_keygen(&mut self) {
        let received = self
            .keygen_rx
            .as_ref()
            .and_then(|receiver| receiver.try_recv().ok());
        if let Some((result, path)) = received {
            self.keygen_rx = None;
            match result {
                Ok(pubkey) => {
                    self.config.ssh.identity_file = path.display().to_string();
                    self.generated_pubkey = pubkey;
                    self.ssh_notice.clear();
                    self.config.save();
                    self.saved_at = Some(Instant::now());
                }
                Err(error) => {
                    self.ssh_notice = error;
                }
            }
        }
    }

    pub(crate) fn generate_key(&mut self) {
        if self.keygen_rx.is_some() {
            return;
        }
        let Some(parent) = AppConfig::path().parent().map(|path| path.to_path_buf()) else {
            return;
        };
        let dir = parent.join("ssh");
        let path = dir.join("id_ed25519");
        let pub_path = dir.join("id_ed25519.pub");
        if path.exists() {
            self.config.ssh.identity_file = path.display().to_string();
            self.generated_pubkey = std::fs::read_to_string(&pub_path)
                .map(|text| text.trim().to_string())
                .unwrap_or_default();
            self.ssh_notice.clear();
            return;
        }
        let (sender, receiver) = mpsc::channel();
        self.keygen_rx = Some(receiver);
        std::thread::spawn(move || {
            let result = std::fs::create_dir_all(&dir)
                .map_err(|error| error.to_string())
                .and_then(|()| {
                    let output = std::process::Command::new(crate::net::ssh_keygen_exe())
                        .arg("-t")
                        .arg("ed25519")
                        .arg("-f")
                        .arg(&path)
                        .arg("-N")
                        .arg("")
                        .arg("-C")
                        .arg("cast-hyast")
                        .output()
                        .map_err(|error| format!("Не найден ssh-keygen: {error}"))?;
                    if !output.status.success() {
                        return Err("ssh-keygen завершился с ошибкой".to_string());
                    }
                    std::fs::read_to_string(&pub_path)
                        .map(|text| text.trim().to_string())
                        .map_err(|error| error.to_string())
                });
            let _ = sender.send((result, path));
        });
    }
}
