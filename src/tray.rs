use tray_icon::menu::{Menu, MenuEvent, MenuItem, PredefinedMenuItem};
use tray_icon::{Icon, MouseButton, MouseButtonState, TrayIcon, TrayIconBuilder, TrayIconEvent};

#[derive(Clone, Copy, PartialEq)]
pub enum TrayAction {
    Toggle,
    Settings,
    Quit,
}

pub struct Tray {
    icon: TrayIcon,
}

impl Tray {
    pub fn new() -> Result<Self, String> {
        let menu = Menu::new();
        let toggle = MenuItem::with_id("cast_toggle", "Показать / Скрыть виджет", true, None);
        let settings = MenuItem::with_id("cast_settings", "Настройки", true, None);
        let quit = MenuItem::with_id("cast_quit", "Выход", true, None);
        let separator = PredefinedMenuItem::separator();
        menu.append(&toggle)
            .map_err(|e| format!("Не удалось создать меню трея: {e}"))?;
        menu.append(&settings)
            .map_err(|e| format!("Не удалось создать меню трея: {e}"))?;
        menu.append(&separator)
            .map_err(|e| format!("Не удалось создать меню трея: {e}"))?;
        menu.append(&quit)
            .map_err(|e| format!("Не удалось создать меню трея: {e}"))?;
        let icon = make_icon(0)?;
        let tray_icon = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("CastHyast — голосовой ввод")
            .with_icon(icon)
            .build()
            .map_err(|e| format!("Не удалось создать трей: {e}"))?;
        Ok(Self { icon: tray_icon })
    }

    pub fn set_category(&self, category: u8) {
        if let Ok(icon) = make_icon(category) {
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

fn make_icon(category: u8) -> Result<Icon, String> {
    let color: [u8; 3] = match category {
        1 => [96, 150, 255],
        2 => [244, 63, 94],
        _ => [158, 158, 158],
    };
    let mut image = image::RgbaImage::new(32, 32);
    for y in 0..32u32 {
        for x in 0..32u32 {
            let mut pixel = [0u8, 0, 0, 0];
            if inside_rounded(x as f32, y as f32) {
                pixel = [23, 23, 27, 255];
            }
            let dx = x as f32 - 15.5;
            let dy = y as f32 - 15.5;
            let distance = (dx * dx + dy * dy).sqrt();
            if distance <= 8.0 {
                pixel = [color[0], color[1], color[2], 255];
            } else if distance <= 10.5 {
                pixel = [color[0], color[1], color[2], 150];
            }
            image.put_pixel(x, y, image::Rgba(pixel));
        }
    }
    Icon::from_rgba(image.into_raw(), 32, 32)
        .map_err(|e| format!("Не удалось создать иконку трея: {e}"))
}

fn inside_rounded(x: f32, y: f32) -> bool {
    let radius = 7.0f32;
    let cx = x.clamp(radius + 1.0, 31.0 - radius - 1.0);
    let cy = y.clamp(radius + 1.0, 31.0 - radius - 1.0);
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= radius * radius && x >= 1.0 && x <= 30.0 && y >= 1.0 && y <= 30.0
}
