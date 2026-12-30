//! Supply the Night Pixel panorama to the Finder background renderer.
#[path = "../assets/skyline.rs"]
mod skyline;
use std::io::{self, Write};

fn main() -> io::Result<()> {
    io::stdout().lock().write_all(&skyline::render())
}
