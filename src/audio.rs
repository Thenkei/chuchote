use anyhow::{anyhow, Result};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{SampleRate, StreamConfig};
use crossbeam_channel::{bounded, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub enum AudioCmd {
    Start,
    Stop,
}

pub struct AudioCapture {
    cmd_tx: Sender<AudioCmd>,
    samples_rx: Receiver<Vec<f32>>,
}

impl AudioCapture {
    pub fn spawn() -> Result<Self> {
        let (cmd_tx, cmd_rx) = bounded::<AudioCmd>(4);
        let (samples_tx, samples_rx) = bounded::<Vec<f32>>(4);

        std::thread::Builder::new()
            .name("audio".into())
            .spawn(move || {
                if let Err(e) = audio_thread(cmd_rx, samples_tx) {
                    eprintln!("[audio] thread error: {e}");
                }
            })?;

        Ok(Self { cmd_tx, samples_rx })
    }

    pub fn start(&self) -> Result<()> {
        self.cmd_tx.send(AudioCmd::Start)?;
        Ok(())
    }

    pub fn stop(&self) -> Result<Vec<f32>> {
        self.cmd_tx.send(AudioCmd::Stop)?;
        let samples = self.samples_rx.recv()?;
        Ok(samples)
    }
}

fn audio_thread(cmd_rx: Receiver<AudioCmd>, samples_tx: Sender<Vec<f32>>) -> Result<()> {
    let host = cpal::default_host();
    let device = host
        .default_input_device()
        .ok_or_else(|| anyhow!("no input device"))?;

    let config = StreamConfig {
        channels: 1,
        sample_rate: SampleRate(16_000),
        buffer_size: cpal::BufferSize::Default,
    };

    loop {
        match cmd_rx.recv()? {
            AudioCmd::Start => {
                let buffer: Arc<Mutex<Vec<f32>>> = Arc::new(Mutex::new(Vec::new()));
                let buf_write = Arc::clone(&buffer);

                let stream = device.build_input_stream(
                    &config,
                    move |data: &[f32], _| {
                        if let Ok(mut b) = buf_write.lock() {
                            b.extend_from_slice(data);
                        }
                    },
                    |err| eprintln!("[audio] stream error: {err}"),
                    None,
                )?;
                stream.play()?;

                // Wait for stop command
                match cmd_rx.recv()? {
                    AudioCmd::Stop => {
                        drop(stream);
                        let samples = buffer.lock().unwrap().clone();
                        samples_tx.send(samples)?;
                    }
                    AudioCmd::Start => {
                        // Ignore nested start
                    }
                }
            }
            AudioCmd::Stop => {
                // Not recording, ignore
            }
        }
    }
}
