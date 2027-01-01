//! Both the app and standalone CLI embed the checked-in packs. The bundle
//! ships the same folders as readable examples. Local packs stay editable.
use super::{Design, Key, Manifest, Skin, Source};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::OnceLock,
};

fn static_files(skin: Skin) -> &'static [(&'static str, &'static [u8])] {
    macro_rules! bundle {
        ($id:literal, $($name:literal),+) => {
            &[
                ("theme.json", include_bytes!(concat!("../../../../themes/", $id, "/theme.json"))),
                $( ($name, include_bytes!(concat!("../../../../themes/", $id, "/", $name))), )+
            ]
        }
    }
    match skin {
        Skin::Night => bundle!("night", "byte.png", "skyline.png", "mark.png"),
        Skin::Expanse => bundle!("expanse", "vega.png", "orbit.png"),
        Skin::Winamp => bundle!("winamp", "riff.png"),
        Skin::MacOS => bundle!("macos", "mica.png", "coast.png"),
        Skin::Studio => bundle!("studio", "quill.png"),
    }
}

/// The embedded bytes of a manifest or PNG.
pub(crate) fn preset_file(skin: Skin, name: &str) -> Option<&'static [u8]> {
    static_files(skin)
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, bytes)| *bytes)
}

/// Name, palette, guide and graph style, without decoding any PNG.
pub(crate) fn metadata(skin: Skin) -> &'static Design {
    static META: [OnceLock<Design>; Skin::ALL.len()] = [const { OnceLock::new() }; Skin::ALL.len()];
    META[skin as usize].get_or_init(|| {
        let json = preset_file(skin, "theme.json").expect("bundled theme.json");
        let manifest: Manifest = serde_json::from_slice(json).expect("validated bundled manifest");
        let mut design = manifest.resolve().expect("validated bundled design");
        // The same revision as Source::resolve, which also decodes the files.
        let mut files = vec![("theme.json", json)];
        let names = [manifest.header, manifest.mark, manifest.guide.portrait];
        for name in names.iter().flatten() {
            if !files.iter().any(|(file, _)| file == name) {
                files.push((name, preset_file(skin, name).expect("bundled asset")));
            }
        }
        let mut hash = DefaultHasher::new();
        files.hash(&mut hash);
        design.revision = hash.finish();
        design
    })
}

/// A preset with its decoded artwork. Prefer metadata or preset_file when the
/// drawings aren't needed.
pub(crate) fn preset(skin: Skin) -> &'static Source {
    static PACKS: [OnceLock<Source>; Skin::ALL.len()] =
        [const { OnceLock::new() }; Skin::ALL.len()];
    PACKS[skin as usize].get_or_init(|| {
        let json = preset_file(skin, "theme.json").expect("bundled theme.json");
        Source::resolve(json.to_vec(), Some(Key::Preset(skin)), |name| {
            preset_file(skin, name)
                .map(<[u8]>::to_vec)
                .ok_or_else(|| format!("Missing {} asset {name}", skin.key()))
        })
        .expect("validated bundled theme")
    })
}
