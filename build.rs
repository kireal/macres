use std::{env, fs, path::PathBuf, process::Command};

#[path = "assets/coast.rs"]
mod coast;
#[path = "assets/lookout.rs"]
mod lookout;
#[path = "assets/mascot.rs"]
mod mascot;
#[path = "assets/mica.rs"]
mod mica;
#[path = "assets/orbit.rs"]
mod orbit;
#[path = "assets/portrait.rs"]
mod portrait;
#[path = "assets/quill.rs"]
mod quill;
#[path = "assets/riff.rs"]
mod riff;
#[path = "assets/skyline.rs"]
mod skyline;
#[path = "assets/vega.rs"]
mod vega;

fn main() {
    for path in ["assets", "native", "build.rs", "scripts/build-sampler.sh"] {
        println!("cargo:rerun-if-changed={path}");
    }
    cc::Build::new()
        .file("native/mac.m")
        .flag("-fobjc-arc")
        .compile("macres");
    cc::Build::new().file("native/docker.c").compile("docker");
    println!("cargo:rustc-link-lib=curl");
    for fw in ["AppKit", "CoreGraphics", "IOKit", "Foundation"] {
        println!("cargo:rustc-link-lib=framework={fw}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sampler = Command::new("/bin/bash")
        .arg("scripts/build-sampler.sh")
        .arg(&out)
        .status()
        .expect("start native sampler build");
    assert!(sampler.success(), "native sampler build failed");
    fs::write(out.join("mascot.rgba"), mascot::logo(96)).unwrap();
    let skyline = skyline::render();
    let orbit = orbit::render();
    assert_eq!(orbit.len(), 1440 * 120 * 4);
    let coast = coast::render();
    let poses: Vec<u8> = (0..5).flat_map(lookout::render).collect();
    assert_eq!(poses.len(), 160 * 56 * 4 * 5);
    // Both the native app and the viewer use these original illustrations.
    let image = |name: &str, w, h, rgba: &[u8]| {
        let file = fs::File::create(out.join(name)).unwrap();
        let mut encoder = png::Encoder::new(file, w, h);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        encoder
            .write_header()
            .unwrap()
            .write_image_data(rgba)
            .unwrap();
    };
    // The window and viewer share one PNG, sized for the web manifest.
    let icon = Command::new("/usr/bin/sips")
        .args(["-z", "512", "512", "assets/AppIcon.png", "--out"])
        .arg(out.join("icon.png"))
        .status()
        .expect("start app icon conversion");
    assert!(icon.success(), "could not prepare the MacRes icon");
    image("skyline.png", 480, 40, &skyline);
    image("orbit.png", 1440, 120, &orbit);
    image("coast.png", 1440, 120, &coast);
    image("byte.png", 160, 56 * 5, &poses);
    fs::write(out.join("byte.rgba"), poses).unwrap();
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
