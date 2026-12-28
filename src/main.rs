use std::{sync::Arc, time::Duration};

use cpal::{
    traits::{DeviceTrait, HostTrait, StreamTrait},
    Stream,
};
use obws::{requests::sources::TakeScreenshot, Client};
use tokio::{sync::Mutex, time::Instant};

const THREASHOLD: f32 = 0.055;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let last_time_triggered: Arc<Mutex<Option<Instant>>> = Arc::new(Mutex::new(None));

    let _stream = audio(last_time_triggered.clone())?;

    tokio::spawn(async move {
        loop {
            let mut secs_mutex = last_time_triggered.lock().await;

            let Some(secs) = *secs_mutex else {
                std::thread::sleep(Duration::from_secs_f32(1.0));
                continue;
            };

            let secs = secs.elapsed().as_secs_f32();

            if secs > 3.0 {
                make_webcam_screenshot().await.unwrap();

                let client = Client::connect("localhost", 4455, None::<&str>)
                    .await
                    .unwrap();

                client
                    .scenes()
                    .set_current_program_scene("Fake Webcam scene")
                    .await
                    .unwrap();

                make_webcam_screenshot().await.unwrap();

                *secs_mutex = None;
            }
            std::thread::sleep(Duration::from_secs_f32(1.0));
        }
    });

    let native_options = eframe::NativeOptions {
        run_and_return: false,
        viewport: egui::ViewportBuilder::default()
            .with_inner_size([120.0, 40.0])
            .with_min_inner_size([120.0, 40.0]),
        ..Default::default()
    };

    eframe::run_native(
        "Fake Webcam",
        native_options,
        Box::new(|_| Ok(Box::new(EguiApp {}))),
    )
    .unwrap();

    Ok(())
}

struct EguiApp;
impl eframe::App for EguiApp {
    fn update(&mut self, ctx: &eframe::egui::Context, _frame: &mut eframe::Frame) {
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.label("running");
        });
    }
}

async fn make_webcam_screenshot() -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::connect("localhost", 4455, None::<&str>).await?;
    let screenshot_path = std::env::temp_dir().join("fake_webcam/webcam.png");

    let screenshot = client
        .sources()
        .take_screenshot(TakeScreenshot {
            source: "Webcam".into(),
            width: None,
            height: None,
            compression_quality: None,
            format: "png",
            //file_path: &screenshot_path,
        })
        .await?;

    let pos = screenshot.find("base64,").unwrap();
    let image = base64::Engine::decode(
        &base64::engine::general_purpose::STANDARD,
        &screenshot[pos + 7..],
    )?;

    tokio::fs::create_dir_all(screenshot_path.parent().unwrap()).await?;
    tokio::fs::write(screenshot_path, &image).await?;

    Ok(())
}

fn audio(
    last_time_triggered: Arc<Mutex<Option<Instant>>>,
) -> Result<Stream, Box<dyn std::error::Error>> {
    let host = cpal::default_host();
    let device = host.default_input_device().unwrap();
    println!("Input device: {}", device.name()?);

    let config = device.default_input_config().unwrap();
    println!("Default input config: {:?}", config);

    let stream = device.build_input_stream(
        &config.config(),
        move |data: &[f32], _| {
            let mut max_sample = 0.0;

            for sample in data {
                let sample = sample.abs();
                if sample > max_sample {
                    max_sample = sample
                }
            }

            if max_sample > THREASHOLD {
                //println!("TRIGGERED at {max_sample}");
                audio_triggered(last_time_triggered.clone()).unwrap();
            }
        },
        |_| {},
        None,
    )?;
    stream.play()?;
    Ok(stream)
}

#[tokio::main]
async fn audio_triggered(
    last_time_triggered: Arc<Mutex<Option<Instant>>>,
) -> Result<(), Box<dyn std::error::Error>> {
    let client = Client::connect("localhost", 4455, None::<&str>).await?;
    client
        .scenes()
        .set_current_program_scene("Webcam scene")
        .await?;

    let mut last_time_triggered = last_time_triggered.lock().await;
    *last_time_triggered = Some(Instant::now());

    Ok(())
}
