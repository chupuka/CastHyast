# AGENTS.md

Правила для ИИ-агентов в репозитории CastHyast.

## Жёсткие правила

- Не пиши комментарии в коде и скриптах (`//`, `/* ... */`, `#`, XML- и doc-комментарии). Самодокументируемые имена вместо пояснений.
- UI — только нативный `eframe`/`egui` на `glow` (OpenGL 3.3). Никаких Electron, WebView, Tauri или встроенных браузеров.
- Главное окно — компактная плашка `345×81` с плавным раскрытием и сохранением компактности. Никогда не включай `.with_transparent(true)` у окна (используются непрозрачная поверхность и DWM-эффекты Windows 11).
- Не ломай показ плашки из трея без кражи фокуса у активного окна: автовставка должна попадать в исходное окно пользователя.
- Сборка релиза: `cargo build --release` (CI использует `cargo build --release --locked`). Целевая платформа — Windows 11, бинарник `target/release/cast-hyast.exe`.

## Архитектура `src/`

| Модуль | Назначение |
| --- | --- |
| `main.rs` | Точка входа, `win32` FFI, DWM-окно, single-instance, цикл `eframe` |
| `config.rs` | `AppConfig`, темы, сериализация `config.json` |
| `session.rs` | Жизненный цикл сессии записи и распознавания |
| `api.rs`, `retry.rs` | HTTP-клиенты Whisper / LLM, нормализация URL, прокси, повторы запросов |
| `audio.rs`, `audio/buffer.rs`, `audio/wav.rs` | Захват микрофона (`cpal`), кольцевой/потоковый буфер, WAV |
| `asr/` | `tinyasr.rs` — локальный TinyASR (Batch/Stream); `lid.rs` — RU/EN LID; `pause.rs` — авто-стоп по паузе; `resample.rs` — ресемплинг; `postprocess.rs` — постобработка текста |
| `prosody/` | Просодия и пунктуация (`dsp.rs`, `formatter.rs`) |
| `hotkey.rs`, `hotkey_capture.rs` | Глобальный хоткей, режимы Toggle / Push-to-Talk, живой захват сочетания |
| `paste.rs` | Буфер обмена и вставка в активное окно |
| `mic_test.rs` | Проверка микрофона |
| `net.rs`, `net/keys.rs`, `net/runner.rs`, `net/tunnel.rs` | SSH-туннель на `ssh.exe`: подбор ключей, супервизор процесса, локальный форвард на `127.0.0.1` |
| `tray.rs` | Иконка и меню в системном трее |
| `updater.rs` | Проверка и установка обновлений из GitHub Releases |
| `perf.rs` | Профилирование, тайминги и фоновые оптимизации |
| `i18n.rs` | Строки локализации интерфейса |
| `ui/mod.rs`, `ui/state.rs`, `ui/widgets.rs`, `ui/input.rs`, `ui/icons.rs`, `ui/header.rs`, `ui/history.rs`, `ui/error_pill.rs` | Каркас плашки, состояние UI, базовые виджеты и панели |
| `ui/settings.rs`, `ui/settings_*.rs` | Вкладки настроек: Whisper, Local, LLM, System, Network, Updates, Extra |
| `ui/theme.rs`, `ui/backgrounds.rs`, `ui/gpu_bg.rs`, `ui/contour_cache.rs` | Палитры, GLSL-шейдеры «Дуга»/«Свечение», фон «Матрица», кэш контура |
| `ui/voice_dust.rs`, `ui/dust_reveal.rs`, `ui/stream_text.rs`, `ui/wave.rs` | Voice Dust, проявление слов, потоковый текст, волна голоса |
| `ui/spring.rs`, `ui/motion.rs`, `ui/anim.rs`, `ui/stage_fx.rs`, `ui/effects.rs` | Пружинная физика, перетаскивание и инерция, анимации и эффекты |

## Данные и сеть

- Конфиг лежит в `%APPDATA%\CastHyast\config.json`. Не коммить его, API-ключи и содержимое `target/`.
- SSH-ключ не копировать в конфиг — только путь к нему. Форвард туннеля — только на `127.0.0.1`.
- Релизы собираются в GitHub Actions (`.github/workflows/build.yml`) по тегам `v*` и публикуют ассет `cast-hyast.exe`.