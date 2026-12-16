// Draws the window into a PNG file instead of showing it. This is only for
// checking the design (for example from a script); the app doesn't need it.

use std::rc::Rc;

use slint::platform::software_renderer::{
    MinimalSoftwareWindow, PremultipliedRgbaColor, RepaintBufferType,
};
use slint::platform::{Platform, WindowAdapter};
use slint::{ComponentHandle, PhysicalSize, PlatformError};

use crate::App;

const WIDTH: u32 = 1120;
const HEIGHT: u32 = 720;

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
    // `NITRO_SCREENSHOT_STATE=custom` shows the window with Custom fans picked.
    if std::env::var("NITRO_SCREENSHOT_STATE").as_deref() == Ok("custom") {
        app.set_fan_mode(crate::FanMode::Custom);
        app.set_mode(crate::PerfMode::Performance);
        app.set_cpu_fan(70.0);
        app.set_gpu_fan(45.0);
        app.set_cpu_temp(71.0);
        app.set_gpu_temp(64.0);
        app.set_cpu_rpm(5530);
        app.set_gpu_rpm(3330);
    }
    window.set_size(PhysicalSize::new(WIDTH, HEIGHT));
    app.show().expect("could not show the window");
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
