<p align="center">
  <img src="assets/icon-64.png" width="64" height="64" alt="CastHyast">
</p>

<h1 align="center">CastHyast</h1>

<p align="center">
  Native Windows 11 voice dictation widget in pure Rust: press <code>Alt + V</code>, speak, and the text lands in your active window.
</p>

<p align="center">
  <a href="README.md">Русский</a> | English
</p>

<p align="center">
  <a href="https://github.com/chupuka/CastHyast/releases/latest"><img src="https://img.shields.io/github/v/release/chupuka/CastHyast?style=flat&label=Release&color=18181b" alt="Release"></a>
  <img src="https://img.shields.io/badge/Windows%2011-18181b?style=flat" alt="Windows 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-18181b?style=flat" alt="License: MIT"></a>
</p>

<p align="center">
  <img src="docs/media/demo.gif" alt="CastHyast demo" width="586">
</p>

## Quick Start

One command in PowerShell:

```powershell
irm https://raw.githubusercontent.com/chupuka/CastHyast/master/install.ps1 | iex
```

The script downloads `cast-hyast.exe` to `%LOCALAPPDATA%\CastHyast` and adds the folder to your user `PATH`. Or download the binary manually: [cast-hyast.exe](https://github.com/chupuka/CastHyast/releases/latest/download/cast-hyast.exe) · [GitHub Releases](https://github.com/chupuka/CastHyast/releases).

1. Press `Alt + V` in any app.
2. Speak. Press `Alt + V` again (or release the key in hold mode) to finish, `Esc` to cancel.
3. The text pastes at your cursor automatically.

## Features

Single `.exe` built on `eframe`/`egui` + `glow` (OpenGL 3.3). No Electron, no WebView, no admin rights required.

| Feature | What it does |
| --- | --- |
| Local TinyASR | `RU / EN` model (~31.9 MB) on CPU, Stream and Batch modes, silence auto-stop, word replacements |
| Cloud Whisper / LLM | Whisper API via Groq plus optional LLM cleanup that keeps slang and tech terms intact |
| GPU themes | Matrix, Arc, and Glow GLSL themes; `345×81` spring-animated pill reacting to your voice |
| Network / SSH tunnel | `HTTP` and `SOCKS5h` proxies plus a built-in `ssh.exe` tunnel with auto-reconnect |

<details>
<summary>Setting up Groq and Whisper</summary>

<p align="center">
  <img src="docs/media/settings_whisper.png" alt="Whisper settings tab" width="530">
</p>

1. Create a free key at [console.groq.com](https://console.groq.com) (**API Keys → Create API Key**, `gsk_...` format).
2. Open **Whisper** in CastHyast settings and paste the key. Leave the base URL at `https://api.groq.com/openai/v1`.
3. Default model: `whisper-large-v3-turbo`; `whisper-large-v3` and `whisper-base` are also available.
4. On the **LLM Editor** tab, use the same key with `llama-3.3-70b-versatile` (more accurate), `llama-3.1-8b-instant` (faster), or `openai/gpt-oss-120b`.

No key or network? Local TinyASR works offline after its model is downloaded on first use.

</details>

<details>
<summary>System and Network tabs</summary>

<p align="center">
  <img src="docs/media/settings_system.png" alt="System settings tab" width="530">
</p>

| Setting | Description |
| --- | --- |
| Theme | Matrix / Arc / Glow chips with live previews |
| Auto-paste | Paste recognized text straight into the active window or copy only |
| Tray | Closing the window hides it to the tray; `×` in the header quits the app |
| Microphone | Default input device or a specific microphone |
| Hotkey | Capture any combo (`Ctrl`/`Alt` + key or `F1`–`F12`), `Esc` cancels |
| Recording mode | Click (Toggle) or Hold (Push-to-Talk) |
| Network | Direct, `HTTP`/`SOCKS5h` proxy (e.g. `socks5h://127.0.0.1:10808`), or SSH (host, port, key path, local forward bound strictly to `127.0.0.1`) |
| Updates | One-click check and install from GitHub Releases |

The **Check** button in network settings reports your connection's external IP.

</details>

<details>
<summary>Widget and themes</summary>

<p align="center">
  <img src="docs/media/widget_idle.png" alt="CastHyast idle pill" width="530">
</p>

| Theme | Look |
| --- | --- |
| Matrix | Light horizon, matrix wave, and streaming ASCII Voice Dust |
| Arc | Crimson Arc GPU shader — ruby-carmine fan with grain reacting to speech |
| Glow | Lower Glow GPU shader in Cobalt Crossing — cobalt light expanding from the bottom |

</details>

<details>
<summary>Build from source</summary>

Requires Windows and Rust (stable):

```powershell
git clone https://github.com/chupuka/CastHyast.git
cd CastHyast
cargo build --release
```

Output binary: `target/release/cast-hyast.exe`. CI builds it with `cargo build --release --locked` and attaches it to releases tagged `v*`.

</details>

<details>
<summary>src/ layout</summary>

```text
src/
├── main.rs
├── config.rs
├── session.rs
├── api.rs
├── retry.rs
├── audio.rs
├── audio/
├── asr/
├── prosody/
├── hotkey.rs
├── hotkey_capture.rs
├── paste.rs
├── mic_test.rs
├── net.rs
├── net/
├── tray.rs
├── updater.rs
├── perf.rs
├── i18n.rs
└── ui/
```

- `audio/`, `asr/`, `prosody/` — audio capture, TinyASR (LID, pause, resampling, postprocessing), and prosody.
- `net/` — SSH tunnel (`keys`, `runner`, `tunnel`); `api.rs` — Whisper and LLM clients.
- `hotkey.rs`, `paste.rs`, `tray.rs`, `updater.rs` — Windows integration and self-updates.
- `ui/` — pill widget, `settings_*.rs` tabs, GLSL backgrounds (`gpu_bg.rs`, `backgrounds.rs`), animations, and Voice Dust.

</details>

---

[Security & Privacy](SECURITY.md) · [Agent rules](AGENTS.md) · [MIT License](LICENSE)