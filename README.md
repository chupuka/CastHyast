<p align="center">
  <img src="assets/icon-64.png" width="64" height="64" alt="CastHyast">
</p>

<h1 align="center">CastHyast</h1>

<p align="center">
  Нативный виджет голосового ввода для Windows 11 на чистом Rust: нажал <code>Alt + V</code>, сказал — текст появился в активном окне.
</p>

<p align="center">
  Русский | <a href="README.en.md">English</a>
</p>

<p align="center">
  <a href="https://github.com/chupuka/CastHyast/releases/latest"><img src="https://img.shields.io/github/v/release/chupuka/CastHyast?style=flat&label=Release&color=18181b" alt="Release"></a>
  <img src="https://img.shields.io/badge/Windows%2011-18181b?style=flat" alt="Windows 11">
  <a href="LICENSE"><img src="https://img.shields.io/badge/License-MIT-18181b?style=flat" alt="License: MIT"></a>
</p>

<p align="center">
  <img src="docs/media/demo.gif" alt="CastHyast demo" width="586">
</p>

## Быстрый старт

Одна команда в PowerShell:

```powershell
irm https://raw.githubusercontent.com/chupuka/CastHyast/master/install.ps1 | iex
```

Скрипт скачает `cast-hyast.exe` в `%LOCALAPPDATA%\CastHyast` и добавит папку в пользовательский `PATH`. Или скачай бинарник вручную: [cast-hyast.exe](https://github.com/chupuka/CastHyast/releases/latest/download/cast-hyast.exe) · [GitHub Releases](https://github.com/chupuka/CastHyast/releases).

1. Нажми `Alt + V` в любом приложении.
2. Скажи фразу. Повторный `Alt + V` (или отпускание клавиши в режиме удерживания) завершает запись, `Esc` отменяет её.
3. Текст вставится в позицию курсора автоматически.

## Возможности

Один `.exe` на `eframe`/`egui` + `glow` (OpenGL 3.3). Без Electron, WebView и прав администратора.

| Функция | Суть |
| --- | --- |
| Локальный TinyASR | Модель `RU / EN` (~31,9 МБ) на CPU, режимы «Поток» и «Целиком», авто-стоп по паузе, словарь замен |
| Облачный Whisper / LLM | Whisper API через Groq и ИИ-редактура пунктуации без потери сленга и англицизмов |
| GPU-темы | «Матрица», «Дуга» и «Свечение» на GLSL-шейдерах; плашка `345×81` с пружинной физикой и реакцией на голос |
| Сеть / SSH-туннель | `HTTP` и `SOCKS5h` прокси, встроенный SSH-туннель на `ssh.exe` с автопереподключением |

<details>
<summary>Настройка Groq и Whisper</summary>

<p align="center">
  <img src="docs/media/settings_whisper.png" alt="Вкладка Whisper" width="530">
</p>

1. Создай бесплатный ключ на [console.groq.com](https://console.groq.com) (**API Keys → Create API Key**, формат `gsk_...`).
2. Открой **Whisper** в настройках CastHyast и вставь ключ. Базовый URL `https://api.groq.com/openai/v1` менять не нужно.
3. Модель по умолчанию — `whisper-large-v3-turbo`; также доступны `whisper-large-v3` и `whisper-base`.
4. На вкладке **Редактор LLM** укажи тот же ключ и модель: `llama-3.3-70b-versatile` (точнее), `llama-3.1-8b-instant` (быстрее) или `openai/gpt-oss-120b`.

Локальный TinyASR работает на CPU: модель скачивается при первом запуске, дальше распознавание идёт без облака.

</details>

<details>
<summary>Вкладки «Система» и «Сеть»</summary>

<p align="center">
  <img src="docs/media/settings_system.png" alt="Вкладка Система" width="530">
</p>

| Параметр | Описание |
| --- | --- |
| Тема | Чипсы «Матрица» / «Дуга» / «Свечение» с живым превью |
| Автовставка | Вставлять распознанный текст сразу в активное окно или только в буфер |
| В трей | Закрытие окна прячет плашку в трей; `×` в шапке выходит из приложения |
| Микрофон | Устройство по умолчанию или конкретный вход |
| Горячая клавиша | Захват любого сочетания (`Ctrl`/`Alt` + клавиша или `F1`–`F12`), `Esc` — отмена |
| Режим записи | «Клик» (Toggle) или «Удержание» (Push-to-Talk) |
| Сеть | «Выкл» — напрямую; «Прокси» — `HTTP` или `SOCKS5h` (например, `socks5h://127.0.0.1:10808`); «SSH» — хост, порт, путь к ключу и локальный форвард строго на `127.0.0.1` |
| Обновления | Проверка и установка новой версии из GitHub Releases в один клик |

Кнопка **Проверить** в сетевых настройках показывает внешний IP текущего соединения.

</details>

<details>
<summary>Виджет и темы</summary>

<p align="center">
  <img src="docs/media/widget_idle.png" alt="Плашка CastHyast в ожидании" width="530">
</p>

| Тема | Визуал |
| --- | --- |
| Матрица | Световой горизонт, матричная волна и ASCII-пыль речи (Voice Dust) в потоке |
| Дуга | GPU-шейдер «Багряная дуга с зерном» — рубиново-карминный веер с реакцией на голос |
| Свечение | GPU-шейдер «Нижнее свечение» в палитре Cobalt Crossing — кобальтовый свет снизу |

</details>

<details>
<summary>Сборка из исходников</summary>

Нужны Windows и Rust (stable):

```powershell
git clone https://github.com/chupuka/CastHyast.git
cd CastHyast
cargo build --release
```

Готовый бинарник: `target/release/cast-hyast.exe`. CI собирает тот же файл командой `cargo build --release --locked` и прикладывает его к релизам по тегам `v*`.

</details>

<details>
<summary>Структура src/</summary>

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

- `audio/`, `asr/`, `prosody/` — захват звука, TinyASR (LID, паузы, ресемплинг, постобработка) и просодия.
- `net/` — SSH-туннель (`keys`, `runner`, `tunnel`); `api.rs` — Whisper и LLM.
- `hotkey.rs`, `paste.rs`, `tray.rs`, `updater.rs` — интеграция с Windows и обновления.
- `ui/` — плашка, вкладки `settings_*.rs`, GLSL-фоны (`gpu_bg.rs`, `backgrounds.rs`), анимации и Voice Dust.

</details>

---

[Безопасность и приватность](SECURITY.md) · [Для ИИ-агентов](AGENTS.md) · [MIT License](LICENSE)