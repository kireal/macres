//! Optional source for the original drawings. Render to a fresh directory
//! and compare with themes/ when intentionally revising the bundled art.
use std::{env, fs, path::PathBuf};
#[path = "../assets/coast.rs"]
mod coast;
#[path = "../assets/lookout.rs"]
mod lookout;
#[path = "../assets/mascot.rs"]
mod mascot;
#[path = "../assets/mica.rs"]
mod mica;
#[path = "../assets/orbit.rs"]
mod orbit;
#[path = "../assets/portrait.rs"]
mod portrait;
#[path = "../assets/quill.rs"]
mod quill;
#[path = "../assets/riff.rs"]
mod riff;
#[path = "../assets/skyline.rs"]
mod skyline;
#[path = "../assets/vega.rs"]
mod vega;

fn main() {
    let out = PathBuf::from(env::args_os().nth(1).expect("supply a new output folder"));
    fs::create_dir(&out).expect("choose a fresh output folder");
    let skyline = skyline::render();
    let orbit = orbit::render();
    assert_eq!(orbit.len(), 1440 * 120 * 4);
    let coast = coast::render();
    let poses: Vec<u8> = (0..5).flat_map(lookout::render).collect();
    assert_eq!(poses.len(), 160 * 56 * 4 * 5);
    // Both the native app and the viewer use these original illustrations.
    let image = |name: &str, w, h, rgba: &[u8]| {
        let folder = match name {
            "byte.png" | "mark.png" | "skyline.png" => "night",
            "orbit.png" | "vega.png" => "expanse",
            "coast.png" | "mica.png" => "macos",
            "riff.png" => "winamp",
            "quill.png" => "studio",
            _ => unreachable!(),
        };
        let dir = out.join(folder);
        fs::create_dir_all(&dir).unwrap();
        let file = fs::File::create(dir.join(name)).unwrap();
        let mut encoder = png::Encoder::new(file, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(rgba)
            .unwrap();
    };
    image("skyline.png", 480, 40, &skyline);
    image("orbit.png", 1440, 120, &orbit);
    image("coast.png", 1440, 120, &coast);
    image("byte.png", 160, 56 * 5, &poses);
    image("mark.png", 96, 96, &mascot::logo(96));
    image(
        "vega.png",
        480,
        168 * 5,
        &portrait::strip(3, |c, pose| {
            c.window(&orbit, 480);
            vega::draw(c, pose);
        }),
    );
    image("riff.png", 160, 56 * 5, &portrait::strip(1, riff::draw));
    image("quill.png", 480, 168 * 5, &portrait::strip(3, quill::draw));
    image(
        "mica.png",
        480,
        168 * 5,
        &portrait::strip(3, |c, pose| {
            c.window(&coast, 605);
            mica::draw(c, pose);
        }),
    );
}
