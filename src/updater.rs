use crate::api::build_client;
use crate::config::AppConfig;
use crate::ui::CastApp;
use std::path::PathBuf;
use std::time::Instant;

pub(crate) enum UpdateEvent {
    CheckDone(Result<Option<(String, String, Option<String>, u64)>, String>),
    DownloadDone(Result<String, String>),
    DownloadProgress(f32),
}

impl CastApp {
    pub(crate) fn show_update_badge(&mut self, kind: u8, text: String) {
        self.update_badge_kind = kind;
        self.update_badge_text = text;
        self.update_badge_at = Some(Instant::now());
    }

    pub(crate) fn clear_update_badge(&mut self) {
        self.update_badge_kind = 0;
        self.update_badge_text.clear();
        self.update_badge_at = None;
    }

    pub(crate) fn spawn_update_check(&mut self) {
        if self.update_checking {
            return;
        }
        self.update_checking = true;
        self.clear_update_badge();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.update_rx = Some(receiver);
        let config = self.config.clone();
        self.runtime.spawn(async move {
            let result = fetch_latest_release(&config).await;
            let _ = sender.send(UpdateEvent::CheckDone(result)).await;
        });
    }

    pub(crate) fn start_download(&mut self) {
        if self.is_busy() {
            self.show_update_badge(2, "Обновление доступно после завершения записи".to_string());
            return;
        }
        if self.update_downloading {
            return;
        }
        let Some(url) = self.update_url.clone() else {
            return;
        };
        self.update_downloading = true;
        self.update_progress = 0.0;
        self.clear_update_badge();
        let (sender, receiver) = tokio::sync::mpsc::channel(8);
        self.update_rx = Some(receiver);
        let config = self.config.clone();
        let expected_sha = self.update_sha256.clone();
        let expected_size = self.update_size;
        let (progress_tx, mut progress_rx) = tokio::sync::mpsc::channel(16);
        let progress_sender = sender.clone();
        self.runtime.spawn(async move {
            while let Some(progress) = progress_rx.recv().await {
                if progress_sender
                    .send(UpdateEvent::DownloadProgress(progress))
                    .await
                    .is_err()
                {
                    break;
                }
            }
        });
        self.runtime.spawn(async move {
            let mapped = download_release(&config, &url, &progress_tx, expected_sha, expected_size)
                .await
                .map(|path| path.display().to_string());
            let _ = sender.send(UpdateEvent::DownloadDone(mapped)).await;
        });
    }

    pub(crate) fn poll_updates(&mut self, context: &egui::Context) {
        let Some(mut receiver) = self.update_rx.take() else {
            return;
        };
        while let Ok(event) = receiver.try_recv() {
            match event {
                UpdateEvent::CheckDone(Ok(Some((version, url, sha256, size)))) => {
                    self.update_checking = false;
                    self.update_version = Some(version.clone());
                    self.update_url = Some(url);
                    self.update_sha256 = sha256;
                    self.update_size = size;
                    self.clear_update_badge();
                }
                UpdateEvent::CheckDone(Ok(None)) => {
                    self.update_checking = false;
                    self.show_update_badge(1, "Актуально".to_string());
                }
                UpdateEvent::CheckDone(Err(error)) => {
                    self.update_checking = false;
                    let kind = update_error_kind(&error);
                    self.show_update_badge(kind, error);
                }
                UpdateEvent::DownloadProgress(progress) => {
                    self.update_progress = progress.clamp(0.0, 1.0);
                }
                UpdateEvent::DownloadDone(Ok(path)) => {
                    self.update_downloading = false;
                    self.update_progress = 0.0;
                    self.install_update(&path, context);
                }
                UpdateEvent::DownloadDone(Err(error)) => {
                    self.update_downloading = false;
                    let kind = update_error_kind(&error);
                    self.show_update_badge(kind, format!("Ошибка загрузки: {error}"));
                }
            }
        }
        self.update_rx = Some(receiver);
    }

    pub(crate) fn install_update(&mut self, downloaded: &str, context: &egui::Context) {
        if self.is_busy() {
            self.show_update_badge(2, "Обновление отложено до завершения записи".to_string());
            return;
        }
        self.config.save();
        let Ok(current) = std::env::current_exe() else {
            self.show_update_badge(3, "Не удалось найти исполняемый файл".to_string());
            return;
        };
        let old_path = std::path::PathBuf::from(format!("{}.old", current.display()));
        let _ = std::fs::remove_file(&old_path);
        if let Err(error) = std::fs::rename(&current, &old_path) {
            self.show_update_badge(2, format!("Не удалось заменить файл: {error}"));
            return;
        }
        if let Err(error) = std::fs::copy(downloaded, &current) {
            let _ = std::fs::rename(&old_path, &current);
            self.show_update_badge(2, format!("Не удалось установить обновление: {error}"));
            return;
        }
        let _ = std::fs::remove_file(downloaded);
        match std::process::Command::new(&current).spawn() {
            Ok(_) => {
                context.send_viewport_cmd(egui::ViewportCommand::Close);
                crate::net::global_tunnel().shutdown();
                std::process::exit(0);
            }
            Err(error) => {
                self.show_update_badge(2, format!("Не удалось запустить обновление: {error}"));
            }
        }
    }
}

pub(crate) fn update_error_kind(error: &str) -> u8 {
    let lowered = error.to_lowercase();
    if lowered.contains("404")
        || lowered.contains("не найден")
        || lowered.contains("нет файла")
        || lowered.contains("репозитор")
        || lowered.contains("not found")
    {
        3
    } else {
        2
    }
}

pub fn is_newer_version(remote: &str, current: &str) -> bool {
    let (remote_parts, remote_len) = parse_version(remote);
    let (current_parts, current_len) = parse_version(current);
    for index in 0..remote_len.max(current_len) {
        let remote_value = if index < remote_len {
            remote_parts[index]
        } else {
            0
        };
        let current_value = if index < current_len {
            current_parts[index]
        } else {
            0
        };
        if remote_value != current_value {
            return remote_value > current_value;
        }
    }
    false
}

fn parse_version(version: &str) -> ([u64; 8], usize) {
    let mut parts = [0u64; 8];
    let mut count = 0usize;
    for part in version
        .trim()
        .trim_start_matches('v')
        .split(['.', '-', '_'])
    {
        if count < 8 {
            parts[count] = part.parse::<u64>().unwrap_or(0);
            count += 1;
        }
    }
    (parts, count)
}

const SHA256_K: [u32; 64] = [
    0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
    0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
    0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
    0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
    0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
    0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
    0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
    0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
];

fn sha256_hex(data: &[u8]) -> String {
    use std::fmt::Write;
    let mut padded = data.to_vec();
    let bit_len = (data.len() as u64).wrapping_mul(8);
    padded.push(0x80);
    while padded.len() % 64 != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());
    let mut state: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    for chunk in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for (i, word) in w.iter_mut().take(16).enumerate() {
            let j = i * 4;
            *word = u32::from_be_bytes([chunk[j], chunk[j + 1], chunk[j + 2], chunk[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = state;
        for i in 0..64 {
            let s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let t1 = hh
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(SHA256_K[i])
                .wrapping_add(w[i]);
            let s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let t2 = s0.wrapping_add(maj);
            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(t1);
            d = c;
            c = b;
            b = a;
            a = t1.wrapping_add(t2);
        }
        let lanes = [a, b, c, d, e, f, g, hh];
        for (dst, lane) in state.iter_mut().zip(lanes.iter()) {
            *dst = dst.wrapping_add(*lane);
        }
    }
    let mut out = String::with_capacity(64);
    for word in state {
        for byte in word.to_be_bytes() {
            let _ = write!(out, "{byte:02x}");
        }
    }
    out
}

pub async fn fetch_latest_release(
    config: &AppConfig,
) -> Result<Option<(String, String, Option<String>, u64)>, String> {
    let repo_owned = config.github_repo.trim().to_string();
    let repo = if repo_owned.is_empty() {
        "chupuka/CastHyast"
    } else {
        repo_owned.as_str()
    };
    let client = build_client(config)?;
    let url = format!("https://api.github.com/repos/{repo}/releases/latest");
    let response = client
        .get(&url)
        .header("User-Agent", "CastHyast")
        .send()
        .await
        .map_err(|e| format!("Запрос релиза не выполнен: {e}"))?;
    if !response.status().is_success() {
        return Err(format!("GitHub вернул ошибку {}", response.status()));
    }
    let value: serde_json::Value = response
        .json()
        .await
        .map_err(|e| format!("Некорректный ответ GitHub: {e}"))?;
    let tag = value
        .get("tag_name")
        .and_then(|i| i.as_str())
        .unwrap_or_default()
        .trim()
        .trim_start_matches('v')
        .to_string();
    if tag.is_empty() || !is_newer_version(&tag, env!("CARGO_PKG_VERSION")) {
        return Ok(None);
    }
    let mut found: Option<(String, Option<String>, u64)> = None;
    if let Some(assets) = value.get("assets").and_then(|i| i.as_array()) {
        for asset in assets {
            let name = asset
                .get("name")
                .and_then(|i| i.as_str())
                .unwrap_or_default();
            if name.to_ascii_lowercase().ends_with(".exe") {
                let download_url = asset
                    .get("browser_download_url")
                    .and_then(|i| i.as_str())
                    .map(|i| i.to_string());
                let sha = asset
                    .get("digest")
                    .and_then(|i| i.as_str())
                    .and_then(|digest| digest.strip_prefix("sha256:"))
                    .map(|hex| hex.trim().to_ascii_lowercase());
                let size = asset.get("size").and_then(|i| i.as_u64()).unwrap_or(0);
                if let Some(u) = download_url {
                    found = Some((u, sha, size));
                }
                break;
            }
        }
    }
    match found {
        Some((download_url, sha, size)) => Ok(Some((tag, download_url, sha, size))),
        None => Err("В релизе нет файла .exe".to_string()),
    }
}

pub async fn download_release(
    config: &AppConfig,
    url: &str,
    progress: &tokio::sync::mpsc::Sender<f32>,
    expected_sha256: Option<String>,
    expected_size: u64,
) -> Result<PathBuf, String> {
    let client = build_client(config)?;
    let mut response = client
        .get(url)
        .header("User-Agent", "CastHyast")
        .send()
        .await
        .map_err(|e| format!("Загрузка обновления не выполнена: {e}"))?;
    if !response.status().is_success() {
        return Err(format!(
            "Сервер вернул ошибку {} при загрузке",
            response.status()
        ));
    }
    let total = response.content_length().unwrap_or(expected_size);
    let mut bytes: Vec<u8> = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|e| format!("Не удалось скачать обновление: {e}"))?
    {
        bytes.extend_from_slice(&chunk);
        if total > 0 {
            let _ = progress.try_send(bytes.len() as f32 / total as f32);
        }
    }
    if expected_size > 0 && bytes.len() as u64 != expected_size {
        return Err(format!(
            "Размер обновления не совпадает: получено {} вместо {} байт",
            bytes.len(),
            expected_size
        ));
    }
    if let Some(expected) = expected_sha256.filter(|s| !s.trim().is_empty()) {
        let actual = sha256_hex(&bytes);
        if actual != expected.trim().to_ascii_lowercase() {
            return Err("Контрольная сумма SHA256 обновления не совпала".to_string());
        }
    }
    let _ = progress.try_send(1.0);
    let target = std::env::temp_dir().join("cast-hyast-update.exe");
    let write_target = target.clone();
    tokio::task::spawn_blocking(move || std::fs::write(&write_target, &bytes))
        .await
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?
        .map_err(|e| format!("Не удалось сохранить обновление: {e}"))?;
    Ok(target)
}
