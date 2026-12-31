//! Both the app and standalone CLI embed the checked-in packs. The bundle
//! ships the same folders as readable examples. Local packs stay editable.
//!
//! Metadata (JSON manifests, palettes, guides) is cached per skin without
//! decoding any PNGs. Decoded artwork is cached for at most one active skin
//! at a time so inactive theme spritesheets are never pinned in RAM.
use super::{Design, Key, Manifest, Skin, Source};
use std::{
    hash::{DefaultHasher, Hash, Hasher},
    sync::{Arc, Mutex, OnceLock},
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

/// Access raw embedded bytes (manifest or PNG) with zero heap allocation or decoding.
pub(crate) fn preset_file(skin: Skin, name: &str) -> Option<&'static [u8]> {
    static_files(skin)
        .iter()
        .find(|(file, _)| *file == name)
        .map(|(_, bytes)| *bytes)
}

/// Lightweight parsed preset metadata (palette, guide, graph style, revision) with no decoded PNGs.
pub(crate) fn metadata(skin: Skin) -> &'static Design {
    static META: [OnceLock<Design>; Skin::ALL.len()] = [const { OnceLock::new() }; Skin::ALL.len()];
    META[skin as usize].get_or_init(|| {
        let json = preset_file(skin, "theme.json").expect("bundled theme.json");
        let manifest: Manifest = serde_json::from_slice(json).expect("validated bundled manifest");
        let mut design = manifest.resolve().expect("validated bundled design");
        // Match Source::resolve's exact file-order revision hash without decoding PNGs.
        let mut hash = DefaultHasher::new();
        let mut files: Vec<(&str, &[u8])> = vec![("theme.json", json)];
        for name in [manifest.header, manifest.mark, manifest.guide.portrait]
            .into_iter()
            .flatten()
        {
            if !files.iter().any(|(f, _)| *f == name) {
                let bytes = preset_file(skin, &name).expect("bundled asset");
                files.push((
                    static_files(skin)
                        .iter()
                        .find(|(f, _)| *f == name)
                        .unwrap()
                        .0,
                    bytes,
                ));
            }
        }
        files.hash(&mut hash);
        design.revision = hash.finish();
        design
    })
}

/// Decode a preset's full Source (including artwork), retaining only the single most recently used
/// preset so inactive theme spritesheets and banners do not accumulate in RAM.
pub(crate) fn preset(skin: Skin) -> Arc<Source> {
    static ACTIVE: Mutex<Option<(Skin, Arc<Source>)>> = Mutex::new(None);
    if let Ok(guard) = ACTIVE.lock()
        && let Some((cached_skin, source)) = guard.as_ref()
        && *cached_skin == skin
    {
        return Arc::clone(source);
    }
    let decoded = Arc::new(embedded(skin));
    if let Ok(mut guard) = ACTIVE.lock() {
        *guard = Some((skin, Arc::clone(&decoded)));
    }
    decoded
}

fn embedded(skin: Skin) -> Source {
    let json = preset_file(skin, "theme.json").expect("bundled theme.json");
    Source::resolve(json.to_vec(), Some(Key::Preset(skin)), |name| {
        preset_file(skin, name)
            .map(<[u8]>::to_vec)
            .ok_or_else(|| format!("Missing {} asset {name}", skin.key()))
    })
    .expect("validated bundled theme")
}
