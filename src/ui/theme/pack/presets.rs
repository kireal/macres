//! The signed app and CLI read the same packs shipped under Resources/themes.
//! Cache only these immutable templates. User copies always load afresh.
use super::{Key, Skin, Source};
use std::{path::PathBuf, sync::OnceLock};

fn directory() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let bin = exe.parent()?;
    if bin.ends_with("Contents/MacOS") {
        return Some(bin.parent()?.join("Resources/themes"));
    }
    #[cfg(any(test, debug_assertions))]
    return Some(PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("themes"));
    #[cfg(not(any(test, debug_assertions)))]
    None
}

pub(crate) fn preset(skin: Skin) -> &'static Source {
    static PACKS: [OnceLock<Source>; Skin::ALL.len()] =
        [const { OnceLock::new() }; Skin::ALL.len()];
    PACKS[skin as usize].get_or_init(|| {
        if let Some(dir) = directory()
            && let Ok(source) = Source::open_path(&dir.join(skin.key()), Some(skin.into()))
            && compatible(&source, skin)
        {
            return source;
        }
        // A standalone executable copied out of its bundle, or an incomplete
        // installation, can still recover using the exact same source files.
        fallback(skin)
    })
}

fn compatible(source: &Source, skin: Skin) -> bool {
    let theme = &source.design;
    theme.portrait.as_ref().is_some_and(|image| {
        image.resolution()
            == match skin {
                Skin::Night | Skin::Winamp => [160, 280],
                _ => [480, 840],
            }
    }) && (skin != Skin::Night || theme.mark.is_some())
        && (matches!(skin, Skin::Studio | Skin::Winamp) || theme.banner.is_some())
}

fn fallback(skin: Skin) -> Source {
    macro_rules! files {
        ($id:literal, $($name:literal),+) => {{
            const DIR: &str = $id;
            let json = include_bytes!(concat!("../../../../themes/",$id,"/theme.json"));
            Source::resolve(json.to_vec(), Some(Key::Preset(skin)), |name| match name {
                $( $name => Ok(include_bytes!(concat!("../../../../themes/",$id,"/",$name)).to_vec()), )+
                _ => Err(format!("Missing {DIR} asset {name}")),
            }).expect("validated bundled theme")
        }}
    }
    match skin {
        Skin::Night => files!("night", "byte.png", "skyline.png", "mark.png"),
        Skin::Expanse => files!("expanse", "vega.png", "orbit.png"),
        Skin::Winamp => files!("winamp", "riff.png"),
        Skin::MacOS => files!("macos", "mica.png", "coast.png"),
        Skin::Studio => files!("studio", "quill.png"),
    }
}
