use crate::hotkey::Watcher;
use global_hotkey::hotkey::{Code, HotKey, Modifiers};

pub fn parse_checked(spec: &str) -> Result<HotKey, String> {
    let parts: Vec<&str> = spec
        .split('+')
        .map(|p| p.trim())
        .filter(|p| !p.is_empty())
        .collect();
    if parts.is_empty() {
        return Err("Пустое сочетание клавиш".to_string());
    }
    let key_name = parts[parts.len() - 1];
    let Some(code) = code_from_name(key_name) else {
        return Err(format!("Неизвестная клавиша «{key_name}»"));
    };
    if code == Code::Escape {
        return Err("Escape зарезервирована для отмены".to_string());
    }
    let mut modifiers = Modifiers::empty();
    for token in &parts[..parts.len() - 1] {
        match token.to_ascii_lowercase().as_str() {
            "ctrl" | "control" => modifiers |= Modifiers::CONTROL,
            "alt" => modifiers |= Modifiers::ALT,
            "shift" => modifiers |= Modifiers::SHIFT,
            "win" | "super" | "meta" | "cmd" => modifiers |= Modifiers::META,
            other => return Err(format!("Неизвестный модификатор «{other}»")),
        }
    }
    let has_ctrl_alt_win =
        modifiers.intersects(Modifiers::CONTROL | Modifiers::ALT | Modifiers::META);
    if !is_function_key(code) && !has_ctrl_alt_win {
        return Err("Добавьте Ctrl, Alt или Win (либо выберите F1–F12)".to_string());
    }
    let mods = if modifiers.is_empty() {
        None
    } else {
        Some(modifiers)
    };
    Ok(HotKey::new(mods, code))
}

fn is_function_key(code: Code) -> bool {
    matches!(
        code,
        Code::F1
            | Code::F2
            | Code::F3
            | Code::F4
            | Code::F5
            | Code::F6
            | Code::F7
            | Code::F8
            | Code::F9
            | Code::F10
            | Code::F11
            | Code::F12
    )
}

fn code_from_name(name: &str) -> Option<Code> {
    Some(match name {
        "A" => Code::KeyA,
        "B" => Code::KeyB,
        "C" => Code::KeyC,
        "D" => Code::KeyD,
        "E" => Code::KeyE,
        "F" => Code::KeyF,
        "G" => Code::KeyG,
        "H" => Code::KeyH,
        "I" => Code::KeyI,
        "J" => Code::KeyJ,
        "K" => Code::KeyK,
        "L" => Code::KeyL,
        "M" => Code::KeyM,
        "N" => Code::KeyN,
        "O" => Code::KeyO,
        "P" => Code::KeyP,
        "Q" => Code::KeyQ,
        "R" => Code::KeyR,
        "S" => Code::KeyS,
        "T" => Code::KeyT,
        "U" => Code::KeyU,
        "V" => Code::KeyV,
        "W" => Code::KeyW,
        "X" => Code::KeyX,
        "Y" => Code::KeyY,
        "Z" => Code::KeyZ,
        "0" => Code::Digit0,
        "1" => Code::Digit1,
        "2" => Code::Digit2,
        "3" => Code::Digit3,
        "4" => Code::Digit4,
        "5" => Code::Digit5,
        "6" => Code::Digit6,
        "7" => Code::Digit7,
        "8" => Code::Digit8,
        "9" => Code::Digit9,
        "F1" => Code::F1,
        "F2" => Code::F2,
        "F3" => Code::F3,
        "F4" => Code::F4,
        "F5" => Code::F5,
        "F6" => Code::F6,
        "F7" => Code::F7,
        "F8" => Code::F8,
        "F9" => Code::F9,
        "F10" => Code::F10,
        "F11" => Code::F11,
        "F12" => Code::F12,
        "Space" => Code::Space,
        "Tab" => Code::Tab,
        "Enter" => Code::Enter,
        "Escape" => Code::Escape,
        "Backspace" => Code::Backspace,
        "Insert" => Code::Insert,
        "Delete" => Code::Delete,
        "Home" => Code::Home,
        "End" => Code::End,
        "PageUp" => Code::PageUp,
        "PageDown" => Code::PageDown,
        "ArrowUp" | "Up" => Code::ArrowUp,
        "ArrowDown" | "Down" => Code::ArrowDown,
        "ArrowLeft" | "Left" => Code::ArrowLeft,
        "ArrowRight" | "Right" => Code::ArrowRight,
        "Minus" => Code::Minus,
        "Equal" => Code::Equal,
        "BracketLeft" => Code::BracketLeft,
        "BracketRight" => Code::BracketRight,
        "Backslash" => Code::Backslash,
        "Semicolon" => Code::Semicolon,
        "Quote" => Code::Quote,
        "Comma" => Code::Comma,
        "Period" => Code::Period,
        "Slash" => Code::Slash,
        "Backquote" => Code::Backquote,
        "CapsLock" => Code::CapsLock,
        _ => return None,
    })
}

fn name_from_egui_key(key: egui::Key) -> Option<&'static str> {
    use egui::Key;
    Some(match key {
        Key::A => "A",
        Key::B => "B",
        Key::C => "C",
        Key::D => "D",
        Key::E => "E",
        Key::F => "F",
        Key::G => "G",
        Key::H => "H",
        Key::I => "I",
        Key::J => "J",
        Key::K => "K",
        Key::L => "L",
        Key::M => "M",
        Key::N => "N",
        Key::O => "O",
        Key::P => "P",
        Key::Q => "Q",
        Key::R => "R",
        Key::S => "S",
        Key::T => "T",
        Key::U => "U",
        Key::V => "V",
        Key::W => "W",
        Key::X => "X",
        Key::Y => "Y",
        Key::Z => "Z",
        Key::Num0 => "0",
        Key::Num1 => "1",
        Key::Num2 => "2",
        Key::Num3 => "3",
        Key::Num4 => "4",
        Key::Num5 => "5",
        Key::Num6 => "6",
        Key::Num7 => "7",
        Key::Num8 => "8",
        Key::Num9 => "9",
        Key::F1 => "F1",
        Key::F2 => "F2",
        Key::F3 => "F3",
        Key::F4 => "F4",
        Key::F5 => "F5",
        Key::F6 => "F6",
        Key::F7 => "F7",
        Key::F8 => "F8",
        Key::F9 => "F9",
        Key::F10 => "F10",
        Key::F11 => "F11",
        Key::F12 => "F12",
        Key::Space => "Space",
        Key::Tab => "Tab",
        Key::Enter => "Enter",
        Key::Backspace => "Backspace",
        Key::Insert => "Insert",
        Key::Delete => "Delete",
        Key::Home => "Home",
        Key::End => "End",
        Key::PageUp => "PageUp",
        Key::PageDown => "PageDown",
        Key::ArrowUp => "ArrowUp",
        Key::ArrowDown => "ArrowDown",
        Key::ArrowLeft => "ArrowLeft",
        Key::ArrowRight => "ArrowRight",
        Key::Minus => "Minus",
        Key::Equals => "Equal",
        Key::OpenBracket => "BracketLeft",
        Key::CloseBracket => "BracketRight",
        Key::Backslash => "Backslash",
        Key::Semicolon => "Semicolon",
        Key::Quote => "Quote",
        Key::Comma => "Comma",
        Key::Period => "Period",
        Key::Slash => "Slash",
        Key::Backtick => "Backquote",
        _ => return None,
    })
}

fn spec_from_event(key: egui::Key, modifiers: egui::Modifiers) -> Option<String> {
    let name = name_from_egui_key(key)?;
    let mut out = String::new();
    if modifiers.ctrl {
        out.push_str("Ctrl+");
    }
    if modifiers.alt {
        out.push_str("Alt+");
    }
    if modifiers.shift {
        out.push_str("Shift+");
    }
    out.push_str(name);
    Some(out)
}

impl crate::ui::CastApp {
    pub(crate) fn set_hotkey_capturing(&mut self, on: bool, context: &egui::Context) {
        if self.hotkey_capturing == on {
            return;
        }
        self.hotkey_capturing = on;
        if on {
            if let Some(id) = context.memory(|m| m.focused()) {
                context.memory_mut(|m| m.surrender_focus(id));
            }
            if let Some(watcher) = &self.watcher {
                watcher.pause_registration();
            }
            self.hotkey_error.clear();
        } else if let Some(watcher) = &self.watcher {
            watcher.resume_registration();
        }
        context.request_repaint();
    }

    pub(crate) fn capture_hotkey_events(&mut self, ui: &mut egui::Ui, changed: &mut bool) {
        if !self.hotkey_capturing {
            return;
        }
        crate::perf::request_anim(ui.ctx());
        let events: Vec<egui::Event> = ui.ctx().input(|input| input.events.clone());
        let mut captured: Option<String> = None;
        for event in &events {
            if let egui::Event::Key {
                key,
                pressed: true,
                repeat: false,
                modifiers,
                ..
            } = event
            {
                if *key != egui::Key::Escape {
                    if let Some(spec) = spec_from_event(*key, *modifiers) {
                        captured = Some(spec);
                    }
                }
            }
        }
        if events
            .iter()
            .any(|e| matches!(e, egui::Event::Key { .. } | egui::Event::Text(_)))
        {
            ui.ctx().input_mut(|input| {
                input.events.retain(|event| {
                    !matches!(event, egui::Event::Key { .. } | egui::Event::Text(_))
                });
            });
        }
        if let Some(spec) = captured {
            self.apply_new_hotkey(&spec, ui.ctx(), changed);
        }
    }

    pub(crate) fn apply_new_hotkey(
        &mut self,
        spec: &str,
        context: &egui::Context,
        changed: &mut bool,
    ) {
        if let Some(watcher) = self.watcher.as_mut() {
            match watcher.set(spec) {
                Ok(()) => {
                    self.config.hotkey = spec.to_string();
                    self.hotkey_error.clear();
                    *changed = true;
                    self.set_hotkey_capturing(false, context);
                }
                Err(error) => {
                    self.hotkey_error = error;
                }
            }
            return;
        }
        match Watcher::new(spec) {
            Ok(watcher) => {
                self.watcher = Some(watcher);
                self.config.hotkey = spec.to_string();
                self.hotkey_error.clear();
                self.hotkey_capturing = false;
                *changed = true;
                context.request_repaint();
            }
            Err(error) => {
                self.hotkey_error = error;
            }
        }
    }
}
