use anyhow::Result;
use crossbeam_channel::bounded;
use tao::event_loop::{ControlFlow, EventLoop};
use tray_icon::TrayIconBuilder;

mod audio;
mod hotkey;
mod paste;
mod transcriber;

pub enum AppEvent {
    /// Hotkey pressed — begin recording.
    StartRecording,
    /// Hotkey released — stop recording.
    StopRecording,
}

fn main() -> Result<()> {
    let model_path = "models/ggml-base.en.bin";

    // Channels for hotkey → main.
    let (event_tx, event_rx) = bounded::<AppEvent>(8);

    // Audio capture (runs on its own thread).
    let audio = audio::AudioCapture::spawn()?;

    // Transcriber — wrapped in Arc so transcription threads can share it.
    let transcriber = std::sync::Arc::new(transcriber::Transcriber::new(model_path)?);

    // Hotkey listener — must live on main thread on macOS.
    let hotkey = hotkey::HotkeyListener::new(event_tx)?;

    // Build system tray menu.
    let quit_item = muda::MenuItem::new("Quit chuchote", true, None);
    let menu = muda::Menu::new();
    menu.append(&quit_item)?;

    // Icon rendered at build time from assets/icon.svg (88×88 @2x for Retina).
    let icon_png = include_bytes!(concat!(env!("OUT_DIR"), "/icon.png"));
    let icon_img = image::load_from_memory(icon_png)?.into_rgba8();
    let (iw, ih) = icon_img.dimensions();
    let tray_icon = tray_icon::Icon::from_rgba(icon_img.into_raw(), iw, ih)?;

    // EventLoop must be created on the main thread (macOS requirement).
    let event_loop = EventLoop::new();

    // TrayIcon must be created after the EventLoop on macOS.
    let _tray = TrayIconBuilder::new()
        .with_menu(Box::new(menu))
        .with_tooltip("chuchote — hold Ctrl+Option+Space to dictate")
        .with_icon(tray_icon)
        .build()?;

    let mut recording = false;

    event_loop.run(move |_event, _, control_flow| {
        *control_flow = ControlFlow::Poll;

        // Forward hotkey press/release to app event channel.
        hotkey.poll();

        // Handle menu clicks.
        if let Ok(menu_event) = muda::MenuEvent::receiver().try_recv() {
            if menu_event.id == quit_item.id() {
                *control_flow = ControlFlow::Exit;
                return;
            }
        }

        // Drive recording state machine.
        while let Ok(app_event) = event_rx.try_recv() {
            match app_event {
                AppEvent::StartRecording if !recording => {
                    if let Err(e) = audio.start() {
                        eprintln!("[main] start recording: {e}");
                    } else {
                        eprintln!("[main] recording started");
                        recording = true;
                    }
                }
                AppEvent::StopRecording if recording => {
                    recording = false;
                    eprintln!("[main] recording stopped, transcribing…");
                    let transcriber = std::sync::Arc::clone(&transcriber);
                    match audio.stop() {
                        Ok(samples) => {
                            eprintln!("[main] captured {} samples ({:.1}s)", samples.len(), samples.len() as f32 / 16_000.0);
                            std::thread::spawn(move || {
                                match transcriber.transcribe(&samples) {
                                    Ok(text) if !text.is_empty() => {
                                        eprintln!("[main] transcribed: {text:?}");
                                        if let Err(e) = paste::paste_text(&text) {
                                            eprintln!("[main] paste error: {e}");
                                        }
                                    }
                                    Ok(_) => eprintln!("[main] transcription returned empty"),
                                    Err(e) => eprintln!("[main] transcription: {e}"),
                                }
                            });
                        }
                        Err(e) => eprintln!("[main] stop recording: {e}"),
                    }
                }
                _ => {}
            }
        }
    });
}
