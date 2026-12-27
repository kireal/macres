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
    fs::write(out.join("byte.rgba"), poses).unwrap();
}
