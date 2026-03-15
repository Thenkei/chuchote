use anyhow::Result;
use crossbeam_channel::Sender;
use global_hotkey::{
    hotkey::{Code, HotKey, Modifiers},
    GlobalHotKeyEvent, GlobalHotKeyManager, HotKeyState,
};

use crate::AppEvent;

/// Registers Ctrl+Option+Space and returns the manager (must stay alive).
/// Hotkey events are forwarded as `AppEvent` on `event_tx`.
pub struct HotkeyListener {
    _manager: GlobalHotKeyManager,
    hotkey_id: u32,
    pub event_tx: Sender<AppEvent>,
}

impl HotkeyListener {
    pub fn new(event_tx: Sender<AppEvent>) -> Result<Self> {
        let manager = GlobalHotKeyManager::new()?;
        let hotkey = HotKey::new(Some(Modifiers::ALT | Modifiers::CONTROL), Code::Space);
        let hotkey_id = hotkey.id();
        manager.register(hotkey)?;

        Ok(Self {
            _manager: manager,
            hotkey_id,
            event_tx,
        })
    }

    /// Call this on each event-loop tick to forward pending hotkey events.
    pub fn poll(&self) {
        while let Ok(event) = GlobalHotKeyEvent::receiver().try_recv() {
            if event.id == self.hotkey_id {
                let app_event = match event.state {
                    HotKeyState::Pressed => AppEvent::StartRecording,
                    HotKeyState::Released => AppEvent::StopRecording,
                };
                let _ = self.event_tx.send(app_event);
            }
        }
    }
}
