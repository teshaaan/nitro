// Draws the window into a PNG file instead of showing it, with real readings.
// This is only for checking the design; the app doesn't need it.
//
//   NITRO_SCREENSHOT=home.png NITRO_SCREENSHOT_PAGE=2 cargo run --bin nitro-gui
//
// Pages: 0 Home, 1 Modes & Fans, 2 Battery, 3 Monitoring.

use std::rc::Rc;
use std::thread::sleep;
use std::time::Duration;

use nitro::Sampler;
use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, PlatformError};

use crate::{view, App};

const WIDTH: u32 = 1400;
const HEIGHT: u32 = 840;

// A "platform" that has one invisible window and nothing else.
struct Offscreen {
    window: Rc<MinimalSoftwareWindow>,
}

impl Platform for Offscreen {
    fn create_window_adapter(&self) -> Result<Rc<dyn WindowAdapter>, PlatformError> {
        Ok(self.window.clone())
    }
}

pub fn save(path: &str) {
    let window = MinimalSoftwareWindow::new(RepaintBufferType::NewBuffer);
    slint::platform::set_platform(Box::new(Offscreen { window: window.clone() }))
        .expect("could not set up offscreen drawing");

    let app = App::new().expect("could not create the window");
    let page = std::env::var("NITRO_SCREENSHOT_PAGE").ok().and_then(|p| p.parse().ok());
    app.set_page(page.unwrap_or(0));

    // A few real readings, so the charts have something in them.
    let mut sampler = Sampler::default();
    let mut history = view::History::default();
    // A few readings fill in the numbers; NITRO_SCREENSHOT_SAMPLES=60 fills
    // the charts too (for the README pictures).
    let samples: usize = std::env::var("NITRO_SCREENSHOT_SAMPLES").ok().and_then(|n| n.parse().ok()).unwrap_or(8);
    for _ in 0..samples {
        let status = sampler.sample();
        let charts = history.push(&status);
        view::apply(&app, &status, &charts);
        sleep(Duration::from_millis(250));
    }

    window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    app.show().expect("could not show the window");
    // Let animations (like the bars filling up) finish before drawing.
    sleep(Duration::from_millis(500));
    slint::platform::update_timers_and_animations();

    let mut pixels = vec![PremultipliedRgbaColor::default(); (WIDTH * HEIGHT) as usize];
    window.draw_if_needed(|renderer| {
        renderer.render(&mut pixels, WIDTH as usize);
    });

    let bytes: Vec<u8> = pixels
        .iter()
        .flat_map(|p| [p.red, p.green, p.blue, p.alpha])
        .collect();
    let file = std::fs::File::create(path).expect("could not create the PNG file");
    let mut encoder = png::Encoder::new(std::io::BufWriter::new(file), WIDTH, HEIGHT);
    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut w| w.write_image_data(&bytes))
        .expect("could not write the PNG file");
    println!("Saved {path}");
}
