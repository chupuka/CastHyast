use enigo::{Direction, Enigo, Key, Keyboard, Settings};
use std::time::Duration;

pub fn copy(text: &str) -> Result<(), String> {
    let mut clipboard =
        arboard::Clipboard::new().map_err(|e| format!("Буфер обмена недоступен: {e}"))?;
    clipboard
        .set_text(text.to_string())
        .map_err(|e| format!("Не удалось скопировать текст: {e}"))
}

pub fn paste_only() -> Result<(), String> {
    std::thread::sleep(Duration::from_millis(70));
    let mut enigo =
        Enigo::new(&Settings::default()).map_err(|e| format!("Вставка недоступна: {e}"))?;
    enigo
        .key(Key::Control, Direction::Press)
        .map_err(|e| format!("Вставка не удалась: {e}"))?;
    let result = enigo.key(Key::V, Direction::Click);
    enigo
        .key(Key::Control, Direction::Release)
        .map_err(|e| format!("Вставка не удалась: {e}"))?;
    result.map_err(|e| format!("Вставка не удалась: {e}"))
}

pub fn copy_and_paste(text: &str, auto_insert: bool) -> Result<(), String> {
    copy(text)?;
    if !auto_insert {
        return Ok(());
    }
    paste_only()
}
