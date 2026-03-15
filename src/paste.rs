use anyhow::Result;
use arboard::Clipboard;
use enigo::{Enigo, Key, Keyboard, Settings};
use std::time::Duration;

pub fn paste_text(text: &str) -> Result<()> {
    // 1. Save previous clipboard contents so we can restore them after pasting.
    let mut clipboard = Clipboard::new()?;
    let previous = clipboard.get_text().ok();

    // 2. Put the transcription on the clipboard.
    clipboard.set_text(text)?;

    // 3. Give the OS a moment to propagate the clipboard write.
    std::thread::sleep(Duration::from_millis(50));

    // 4. Simulate ⌘V in the currently focused app.
    let mut enigo = Enigo::new(&Settings::default())?;
    enigo.key(Key::Meta, enigo::Direction::Press)?;
    enigo.key(Key::Unicode('v'), enigo::Direction::Click)?;
    enigo.key(Key::Meta, enigo::Direction::Release)?;

    // 5. Wait for the paste to land, then restore the previous clipboard.
    std::thread::sleep(Duration::from_millis(100));
    if let Some(prev) = previous {
        let _ = clipboard.set_text(prev);
    }

    Ok(())
}
