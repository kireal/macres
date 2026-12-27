use std::{env, fs, path::PathBuf, process::Command};

#[path = "assets/lookout.rs"]
mod lookout;
#[path = "assets/mascot.rs"]
mod mascot;
#[path = "assets/skyline.rs"]
mod skyline;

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
    fs::write(out.join("skyline.rgba"), skyline::render()).unwrap();
    let poses: Vec<u8> = (0..5).flat_map(lookout::render).collect();
    assert_eq!(poses.len(), 160 * 56 * 4 * 5);
    // Reuse the native pixel art. No external requests or image work at runtime.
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
    image("icon.png", 512, 512, &mascot::logo(512));
    image("skyline.png", 480, 40, &skyline::render());
    image("byte.png", 160, 56 * 5, &poses);
    fs::write(out.join("byte.rgba"), poses).unwrap();
}
