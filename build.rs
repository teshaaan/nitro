// Cargo runs this before building. It turns ui/app.slint into Rust code
// that src/bin/nitro-gui/main.rs pulls in with `slint::include_modules!()`.
fn main() {
    slint_build::compile("ui/app.slint").expect("ui/app.slint has an error");
}
