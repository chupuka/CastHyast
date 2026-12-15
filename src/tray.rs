use crate::ui::{CastApp, Status};
use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

pub enum TrayAction {
    Toggle,
    Settings,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
    base: image::RgbaImage,
}

impl Tray {
    pub fn new() -> Result<Self, String> {
        let menu = Menu::new();
        let err = |e: tray_icon::menu::Error| format!("Не удалось создать меню трея: {e}");
        for (id, label) in [
            ("cast_toggle", "Показать / Скрыть виджет"),
            ("cast_settings", "Настройки"),
        ] {
            menu.append(&MenuItem::with_id(id, label, true, None))
                .map_err(err)?;
        }
        menu.append(&PredefinedMenuItem::separator()).map_err(err)?;
        menu.append(&MenuItem::with_id("cast_quit", "Выход", true, None))
            .map_err(err)?;
        let base = image::load_from_memory(BASE_PNG)
            .map_err(|e| format!("Не удалось прочитать базовую иконку: {e}"))?
            .to_rgba8();
        let base = image::imageops::resize(&base, 32, 32, image::imageops::FilterType::Triangle);
        let icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("CastHyast — голосовой ввод")
            .with_icon(make_icon(&base, 0)?)
            .build()
            .map_err(|e| format!("Не удалось создать трей: {e}"))?;
        Ok(Self { icon, base })
    }
    pub fn set_category(&self, category: u8) {
        if let Ok(icon) = make_icon(&self.base, category) {
            let _ = self.icon.set_icon(Some(icon));
        }
    }
    pub fn poll(&self) -> Option<TrayAction> {
        let mut action = None;
        while let Ok(event) = MenuEvent::receiver().try_recv() {
            if event.id == "cast_toggle" {
                action = Some(TrayAction::Toggle);
            } else if event.id == "cast_settings" {
                action = Some(TrayAction::Settings);
            } else if event.id == "cast_quit" {
                action = Some(TrayAction::Quit);
            }
        }
        while let Ok(event) = TrayIconEvent::receiver().try_recv() {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                action = Some(TrayAction::Toggle);
            }
        }
        action
    }
}

const BASE_PNG: &[u8] = include_bytes!("../assets/icon.png");

fn make_icon(base: &image::RgbaImage, category: u8) -> Result<Icon, String> {
    let mut img = base.clone();
    let color: [u8; 3] = match category {
        1 => [96, 150, 255],
        2 => [244, 63, 94],
        _ => [158, 158, 158],
    };
    for y in 0..32u32 {
        for x in 0..32u32 {
            let dx = x as f32 - 24.0;
            let dy = y as f32 - 24.0;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 5.5 {
                img.put_pixel(x, y, image::Rgba([color[0], color[1], color[2], 255]));
            } else if distance <= 7.0 {
                img.put_pixel(x, y, image::Rgba([255, 255, 255, 220]));
            }
        }
    }
    Icon::from_rgba(img.into_raw(), 32, 32)
        .map_err(|e| format!("Не удалось создать иконку трея: {e}"))
}

impl CastApp {
    pub(crate) fn poll_tray(&mut self, context: &egui::Context) {
        match self.tray.as_ref().and_then(|tray| tray.poll()) {
            Some(TrayAction::Toggle) => {
                if self.hidden {
                    self.show_window(context);
                } else {
                    self.hide_window(context);
                }
            }
            Some(TrayAction::Settings) => {
                self.show_window(context);
                if !self.show_settings {
                    self.capture_expand_anchor(context);
                }
                self.show_settings = true;
                self.refresh_mics();
            }
            Some(TrayAction::Quit) => {
                self.request_exit(context);
            }
            None => {}
        }
    }

    pub(crate) fn update_tray_icon(&mut self) {
        let category = match &self.status {
            Status::Recording | Status::Error(_) => 2u8,
            Status::Busy(_) => 1u8,
            _ => 0u8,
        };
        if category != self.tray_category {
            self.tray_category = category;
            if let Some(tray) = &self.tray {
                tray.set_category(category);
            }
        }
    }
}
