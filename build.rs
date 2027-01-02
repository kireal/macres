use std::{env, path::PathBuf, process::Command};

fn main() {
    for path in [
        "assets/AppIcon.png",
        "native",
        "build.rs",
        "scripts/build-sampler.sh",
    ] {
        println!("cargo:rerun-if-changed={path}");
    }
    cc::Build::new()
        .file("native/mac.m")
        .file("native/updates.m")
        .file("native/surface.m")
        .flag("-fobjc-arc")
        .compile("macres");
    cc::Build::new().file("native/docker.c").compile("docker");
    println!("cargo:rustc-link-lib=curl");
    for fw in [
        "AppKit",
        "CoreGraphics",
        "ImageIO",
        "IOKit",
        "Foundation",
        "IOSurface",
        "QuartzCore",
    ] {
        println!("cargo:rustc-link-lib=framework={fw}");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sampler = Command::new("/bin/bash")
        .arg("scripts/build-sampler.sh")
        .arg(&out)
        .status()
        .expect("start native sampler build");
    assert!(sampler.success(), "native sampler build failed");
    // The window and viewer share one PNG, sized for the web manifest.
    let icon = Command::new("/usr/bin/sips")
        .args(["-z", "512", "512", "assets/AppIcon.png", "--out"])
        .arg(out.join("icon.png"))
        .status()
        .expect("start app icon conversion");
    assert!(icon.success(), "could not prepare the MacRes icon");
}
