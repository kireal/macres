//! A theme belongs to one MacRes window. Keep the active ID in its egui
//! context so painters can use the same immutable palette as native controls.
//! No global theme, frame recoloring or sampler state is involved.
use super::style::rgb;
use eframe::egui::{Color32, Context, Id};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Eq, Hash, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum Skin {
    #[default]
    Night,
    Expanse,
    Winamp,
    MacOS,
    Terminal,
}

/// Rendering policy for single and mirrored instrument histories.
/// Multiple readings on the same axis always use curves.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum GraphStyle {
    Curve,
    Levels,
    Blocks,
}

impl Skin {
    pub const ALL: [Self; 5] = [
        Self::Night,
        Self::Expanse,
        Self::Winamp,
        Self::MacOS,
        Self::Terminal,
    ];
    pub const USAGE: &str = "Choose a theme ID from macres theme list.";

    pub fn parse(value: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|id| value.eq_ignore_ascii_case(id.key()))
    }

    pub const fn key(self) -> &'static str {
        match self {
            Self::Night => "night",
            Self::Expanse => "expanse",
            Self::Winamp => "winamp",
            Self::MacOS => "macos",
            Self::Terminal => "terminal",
        }
    }

    pub const fn name(self) -> &'static str {
        match self {
            Self::Night => "Night Pixel",
            Self::Expanse => "Expanse",
            Self::Winamp => "Winamp Classic",
            Self::MacOS => "macOS",
            Self::Terminal => "Terminal",
        }
    }

    pub const fn palette(self) -> &'static Palette {
        match self {
            Self::Night => &NIGHT,
            Self::Expanse => &EXPANSE,
            Self::Winamp => &WINAMP,
            Self::MacOS => &MACOS,
            Self::Terminal => &TERMINAL,
        }
    }

    pub(super) const fn graph_style(self) -> GraphStyle {
        match self {
            Self::Night | Self::Expanse | Self::MacOS => GraphStyle::Curve,
            Self::Winamp => GraphStyle::Levels,
            Self::Terminal => GraphStyle::Blocks,
        }
    }

    pub fn install(self, ctx: &Context) {
        let id = Id::unique("macres-theme");
        let previous = ctx.data_mut(|d| {
            let before = d.get_temp::<Skin>(id);
            d.insert_temp(id, self);
            before
        });
        if previous.is_none_or(|old| (old == Skin::Terminal) != (self == Skin::Terminal)) {
            super::style::install_fonts(ctx, self);
        }
        super::style::apply_visuals(ctx, self.palette());
        super::menu::guide(self.guide().name());
        ctx.request_repaint();
    }
}

pub(super) fn palette(ctx: &Context) -> &'static Palette {
    ctx.data(|d| d.get_temp::<Skin>(Id::unique("macres-theme")))
        .unwrap_or_default()
        .palette()
}

// Store the meaning of a cached message or a frozen row, never the old RGB.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Tone {
    Neutral,
    Live,
    Info,
    Warning,
    Error,
}
impl Tone {
    pub fn color(self, pal: &Palette) -> Color32 {
        match self {
            Self::Neutral => pal.muted,
            Self::Live => pal.positive,
            Self::Info => pal.network,
            Self::Warning => pal.warning,
            Self::Error => pal.danger,
        }
    }
}

/// Surface, text and series roles are shared by every view, from the
/// dashboard to the history and fleet sheets. CPU and GPU also identify
/// the two primary groups of controls.
pub(crate) struct Palette {
    pub id: Skin,
    pub base: Color32,
    pub header: Color32,
    pub panel: Color32,
    pub raised: Color32,
    pub inset: Color32,
    pub edge: Color32,
    pub readout_edge: Color32,
    pub line: Color32,
    pub bright: Color32,
    pub text: Color32,
    pub muted: Color32,
    pub dim: Color32,
    pub accent: Color32,
    pub secondary: Color32,
    pub memory: Color32,
    pub warning: Color32,
    pub network: Color32,
    pub danger: Color32,
    pub upload: Color32,
    pub positive: Color32,
    pub grid_x: Color32,
    pub grid_y: Color32,
    pub axis: Color32,
    pub stripe: Color32,
    pub hover: Color32,
    pub selected: Color32,
    pub active_bg: Color32,
    pub active_edge: Color32,
    pub alt_bg: Color32,
    pub alt_edge: Color32,
    pub bubble_bg: Color32,
    pub bubble_edge: Color32,
    pub readout: Color32,
    pub selection: Color32,
}

impl Palette {
    /// ANSI load bands use absolute utilization, independent of auto-scaling.
    pub fn load_color(&self, percent: f32) -> Color32 {
        if percent <= 100. / 3. {
            self.accent
        } else if percent <= 200. / 3. {
            self.warning
        } else {
            self.danger
        }
    }
}

const NIGHT: Palette = Palette {
    id: Skin::Night,
    base: rgb(0x090e1a),
    header: rgb(0x0c1221),
    panel: rgb(0x111a2c),
    raised: rgb(0x19253b),
    inset: rgb(0x0c1424),
    edge: rgb(0x2c405b),
    readout_edge: rgb(0x415875),
    line: rgb(0x213049),
    bright: rgb(0xeff6ff),
    text: rgb(0xd5e1f2),
    muted: rgb(0x97aac4),
    dim: rgb(0x879cba),
    accent: rgb(0x59efb4),
    secondary: rgb(0xba98ff),
    memory: rgb(0x6aaaff),
    warning: rgb(0xffca66),
    network: rgb(0x50e1ee),
    danger: rgb(0xff8e74),
    upload: rgb(0xf48aba),
    positive: rgb(0x59efb4),
    grid_x: rgb(0x17243a),
    grid_y: rgb(0x1a2940),
    axis: rgb(0x526884),
    stripe: rgb(0x0e1728),
    hover: rgb(0x1b2b42),
    selected: rgb(0x1a3541),
    active_bg: rgb(0x163a3a),
    active_edge: rgb(0x317869),
    alt_bg: rgb(0x272342),
    alt_edge: rgb(0x63528e),
    bubble_bg: rgb(0x212442),
    bubble_edge: rgb(0x554f80),
    readout: rgb(0x17283e),
    selection: rgb(0x234f63),
};

const EXPANSE: Palette = Palette {
    id: Skin::Expanse,
    base: rgb(0x050c11),
    header: rgb(0x091219),
    panel: rgb(0x0d1a22),
    raised: rgb(0x152b37),
    inset: rgb(0x071219),
    edge: rgb(0x2b495a),
    readout_edge: rgb(0x4d7b8b),
    line: rgb(0x1c3440),
    bright: rgb(0xeaf8fe),
    text: rgb(0xcfe5ec),
    muted: rgb(0x91b1bf),
    dim: rgb(0x84a9b6),
    accent: rgb(0x62dfff),
    secondary: rgb(0xffa05a),
    memory: rgb(0x83aeff),
    warning: rgb(0xffcd69),
    network: rgb(0x52e6c3),
    danger: rgb(0xff8074),
    upload: rgb(0xd7abff),
    positive: rgb(0x65eace),
    grid_x: rgb(0x102732),
    grid_y: rgb(0x173441),
    axis: rgb(0x517c91),
    stripe: rgb(0x0a151d),
    hover: rgb(0x183340),
    selected: rgb(0x153d4c),
    active_bg: rgb(0x103643),
    active_edge: rgb(0x33869c),
    alt_bg: rgb(0x362721),
    alt_edge: rgb(0x935833),
    bubble_bg: rgb(0x192932),
    bubble_edge: rgb(0x455d68),
    readout: rgb(0x142d38),
    selection: rgb(0x245165),
};

const WINAMP: Palette = Palette {
    id: Skin::Winamp,
    base: rgb(0x191925),
    header: rgb(0x29293d),
    panel: rgb(0x252536),
    raised: rgb(0x39394f),
    inset: rgb(0x080b10),
    edge: rgb(0x56566e),
    readout_edge: rgb(0x86859b),
    line: rgb(0x3e3e53),
    bright: rgb(0xfff4ce),
    text: rgb(0xe6e5ee),
    muted: rgb(0xb8bacf),
    dim: rgb(0xa3a5bd),
    accent: rgb(0x71ff40),
    secondary: rgb(0x66f4de),
    memory: rgb(0x90bcff),
    warning: rgb(0xffd34f),
    network: rgb(0xc5f85d),
    danger: rgb(0xff935d),
    upload: rgb(0xff93c1),
    positive: rgb(0x71ff40),
    grid_x: rgb(0x16221f),
    grid_y: rgb(0x1e2c29),
    axis: rgb(0x4e645c),
    stripe: rgb(0x1c1c2c),
    hover: rgb(0x34354a),
    selected: rgb(0x303e33),
    active_bg: rgb(0x0c1b15),
    active_edge: rgb(0x67965a),
    alt_bg: rgb(0x0c1e24),
    alt_edge: rgb(0x52887f),
    bubble_bg: rgb(0x10141d),
    bubble_edge: rgb(0x494e5c),
    readout: rgb(0x111520),
    selection: rgb(0x3f574f),
};

const MACOS: Palette = Palette {
    id: Skin::MacOS,
    base: rgb(0xeff1f5),
    header: rgb(0xf7f8fb),
    panel: rgb(0xffffff),
    raised: rgb(0xf0f2f6),
    inset: rgb(0xf7f8fb),
    edge: rgb(0xd5d9e1),
    readout_edge: rgb(0xa4afbf),
    line: rgb(0xe5e9ef),
    bright: rgb(0x191c25),
    text: rgb(0x292e39),
    muted: rgb(0x515b6c),
    dim: rgb(0x626c7c),
    accent: rgb(0x005cc5),
    secondary: rgb(0x7741b9),
    memory: rgb(0x08774d),
    warning: rgb(0x985300),
    network: rgb(0x007386),
    danger: rgb(0xbd392d),
    upload: rgb(0xb02d68),
    positive: rgb(0x0b784a),
    grid_x: rgb(0xeef1f5),
    grid_y: rgb(0xe4e8ed),
    axis: rgb(0xadb7c5),
    stripe: rgb(0xf6f7fa),
    hover: rgb(0xeef3fb),
    selected: rgb(0xdfeeff),
    active_bg: rgb(0xe5f0ff),
    active_edge: rgb(0xa0c7f9),
    alt_bg: rgb(0xf0e9fd),
    alt_edge: rgb(0xccb9e9),
    bubble_bg: rgb(0xf5f2fc),
    bubble_edge: rgb(0xdcd6ed),
    readout: rgb(0xf0f4fb),
    selection: rgb(0xc3ddff),
};

const TERMINAL: Palette = Palette {
    id: Skin::Terminal,
    base: rgb(0x101218),
    header: rgb(0x161922),
    panel: rgb(0x13161e),
    raised: rgb(0x1d222e),
    inset: rgb(0x101218),
    edge: rgb(0x3b4355),
    readout_edge: rgb(0x535e75),
    line: rgb(0x292f3d),
    bright: rgb(0xf1f3ff),
    text: rgb(0xdbe2f1),
    muted: rgb(0xa8b3ca),
    dim: rgb(0x99a5bd),
    accent: rgb(0x83e5b2),
    secondary: rgb(0xc5a2ff),
    memory: rgb(0x7dbaff),
    warning: rgb(0xffcf82),
    network: rgb(0x55dbeb),
    danger: rgb(0xff907f),
    upload: rgb(0xfa92c2),
    positive: rgb(0x83e5b2),
    grid_x: rgb(0x191d28),
    grid_y: rgb(0x222836),
    axis: rgb(0x626d83),
    stripe: rgb(0x151922),
    hover: rgb(0x212635),
    selected: rgb(0x243145),
    active_bg: rgb(0x17302d),
    active_edge: rgb(0x3b8369),
    alt_bg: rgb(0x292239),
    alt_edge: rgb(0x785aa6),
    bubble_bg: rgb(0x151b26),
    bubble_edge: rgb(0x343e51),
    readout: rgb(0x1b2431),
    selection: rgb(0x3b4967),
};

#[cfg(test)]
mod tests {
    use super::*;

    // Relative luminance in linear sRGB. Include the offset for contrast.
    fn light(c: Color32) -> f32 {
        let linear = |channel: u8| {
            let v = channel as f32 / 255.;
            if v <= 0.04045 {
                v / 12.92
            } else {
                ((v + 0.055) / 1.055).powf(2.4)
            }
        };
        0.05 + 0.2126 * linear(c.r()) + 0.7152 * linear(c.g()) + 0.0722 * linear(c.b())
    }

    #[test]
    fn text_and_measurements_remain_legible_including_selected_rows() {
        for skin in Skin::ALL {
            let pal = skin.palette();
            let check = |text, surface| {
                let ratio = light(text) / light(surface);
                assert!(
                    ratio.max(1. / ratio) >= 4.5,
                    "{skin:?} {text:?} on {surface:?}"
                );
            };
            for surface in [
                pal.base,
                pal.panel,
                pal.inset,
                pal.stripe,
                pal.raised,
                pal.selected,
                pal.hover,
            ] {
                for color in [
                    pal.bright,
                    pal.text,
                    pal.muted,
                    pal.dim,
                    pal.accent,
                    pal.secondary,
                    pal.memory,
                    pal.warning,
                    pal.network,
                    pal.danger,
                    pal.upload,
                    pal.positive,
                ] {
                    check(color, surface);
                }
            }
            check(pal.accent, pal.active_bg);
            check(pal.secondary, pal.alt_bg);
            check(pal.text, pal.bubble_bg);
        }
    }

    #[test]
    fn stable_ids_are_shared_by_launch_preferences_and_control() {
        for skin in Skin::ALL {
            let key = skin.key();
            assert_eq!(Skin::parse(key), Some(skin));
            assert_eq!(serde_json::to_value(skin).unwrap(), key);
            let args = ["--theme", key, "--snapshot", "example.png", "--still"];
            let launch = crate::Launch::read(args.into_iter().map(Into::into)).unwrap();
            assert_eq!(launch.theme, Some(skin));
            assert!(launch.snapshot.is_some() && launch.still);
        }
        assert!(crate::Launch::read(["--theme"].into_iter().map(Into::into)).is_err());
        assert!(crate::Launch::read(["--theme", "bad"].into_iter().map(Into::into)).is_err());
    }
}
