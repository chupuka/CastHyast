use global_hotkey::hotkey::{Code, HotKey, Modifiers};
use global_hotkey::{GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState};

pub struct Watcher {
    manager: GlobalHotKeyManager,
    current: HotKey,
}

pub fn parse(spec: &str) -> HotKey {
    match spec {
        "Alt+Space" => HotKey::new(Some(Modifiers::ALT), Code::Space),
        "Ctrl+Alt+V" => HotKey::new(Some(Modifiers::CONTROL | Modifiers::ALT), Code::KeyV),
        "Ctrl+Space" => HotKey::new(Some(Modifiers::CONTROL), Code::Space),
        _ => HotKey::new(Some(Modifiers::ALT), Code::KeyV),
    }
}

impl Watcher {
    pub fn new(spec: &str) -> Result<Self, String> {
        let manager =
            GlobalHotKeyManager::new().map_err(|e| format!("Горячая клавиша недоступна: {e}"))?;
        let current = parse(spec);
        manager
            .register(current)
            .map_err(|e| format!("Не удалось зарегистрировать {}: {e}", spec))?;
        Ok(Self { manager, current })
    }

    pub fn set(&mut self, spec: &str) -> Result<(), String> {
        let next = parse(spec);
        if next.id == self.current.id {
            return Ok(());
        }
        self.manager
            .unregister(self.current)
            .map_err(|e| format!("Не удалось сменить горячую клавишу: {e}"))?;
        match self.manager.register(next) {
            Ok(()) => {
                self.current = next;
                Ok(())
            }
            Err(error) => {
                let _ = self.manager.register(self.current);
                Err(format!("Не удалось зарегистрировать {spec}: {error}"))
            }
        }
    }

    pub fn poll(&self) -> Option<HotKeyState> {
        let mut state = None;
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.current.id {
                state = Some(event.state);
            }
        }
        state
    }
}
