use gpui::{Rgba, rgb, rgba};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AccentPreset {
    FluentCyan,
    Cobalt,
    Emerald,
    Amber,
    Rose,
    Violet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TransparencyLevel {
    Subtle,
    Balanced,
    Frosted,
}

impl TransparencyLevel {
    pub fn from_str(s: &str) -> Self {
        match s.to_ascii_lowercase().as_str() {
            "subtle" => Self::Subtle,
            "frosted" => Self::Frosted,
            _ => Self::Balanced,
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Subtle => "subtle",
            Self::Balanced => "balanced",
            Self::Frosted => "frosted",
        }
    }

    pub fn label(&self) -> &'static str {
        match self {
            Self::Subtle => "Subtle",
            Self::Balanced => "Balanced",
            Self::Frosted => "Frosted",
        }
    }

    pub fn blur_radius(&self) -> i64 {
        match self {
            Self::Subtle => 24,
            Self::Balanced => 40,
            Self::Frosted => 64,
        }
    }

    /// Alpha multiplier applied to single-layer Mica surfaces (never double-stacked).
    fn alpha_scale(&self) -> f32 {
        match self {
            Self::Subtle => 0.92,
            Self::Balanced => 0.84,
            Self::Frosted => 0.72,
        }
    }
}

impl AccentPreset {
    pub const ALL: [AccentPreset; 6] = [
        Self::FluentCyan,
        Self::Cobalt,
        Self::Emerald,
        Self::Amber,
        Self::Rose,
        Self::Violet,
    ];

    pub fn from_name(s: &str) -> Self {
        Self::ALL
            .into_iter()
            .find(|p| p.name().eq_ignore_ascii_case(s))
            .unwrap_or(Self::FluentCyan)
    }

    pub fn name(&self) -> &'static str {
        match self {
            Self::FluentCyan => "Fluent Cyan",
            Self::Cobalt => "Cobalt",
            Self::Emerald => "Emerald",
            Self::Amber => "Amber",
            Self::Rose => "Rose",
            Self::Violet => "Violet",
        }
    }

    pub fn color(&self) -> Rgba {
        match self {
            Self::FluentCyan => rgb(0x60cdff),
            Self::Cobalt => rgb(0x6ea8fe),
            Self::Emerald => rgb(0x5eead4),
            Self::Amber => rgb(0xfbbf24),
            Self::Rose => rgb(0xfb7185),
            Self::Violet => rgb(0xc084fc),
        }
    }

    pub fn hover(&self) -> Rgba {
        match self {
            Self::FluentCyan => rgb(0x7ad6ff),
            Self::Cobalt => rgb(0x8bb9fe),
            Self::Emerald => rgb(0x7af0de),
            Self::Amber => rgb(0xfcd34d),
            Self::Rose => rgb(0xfda4af),
            Self::Violet => rgb(0xd8b4fe),
        }
    }

    pub fn soft(&self) -> Rgba {
        let c = self.color();
        Rgba {
            r: c.r,
            g: c.g,
            b: c.b,
            a: 0.16,
        }
    }

    pub fn border_tint(&self) -> Rgba {
        let c = self.color();
        Rgba {
            r: c.r,
            g: c.g,
            b: c.b,
            a: 0.24,
        }
    }

    pub fn on_accent(&self) -> Rgba {
        rgb(0x001824)
    }

    /// Deep Mica base RGB tinted cleanly toward the chosen accent (Windows 11 Dark Cyan by default).
    fn mica_base_rgb(&self) -> (f32, f32, f32) {
        match self {
            Self::FluentCyan => (0.047, 0.106, 0.145), // #0c1b25 deep dark cyan
            Self::Cobalt => (0.055, 0.090, 0.155),
            Self::Emerald => (0.045, 0.120, 0.115),
            Self::Amber => (0.125, 0.098, 0.055),
            Self::Rose => (0.135, 0.065, 0.088),
            Self::Violet => (0.095, 0.068, 0.145),
        }
    }
}

/// Dynamic Windows 11 Dark Cyan / Mica palette.
/// Every top-level region renders exactly ONE translucent fill over `transparent_black()`
/// so macOS vibrancy shines evenly through sidebar, main canvas, and status bar.
#[derive(Debug, Clone, Copy)]
pub struct Theme {
    pub accent: AccentPreset,
    pub transparency: TransparencyLevel,
}

impl Theme {
    pub const RADIUS_CARD: f32 = 10.0;
    pub const RADIUS_CONTROL: f32 = 6.0;
    pub const MONO_FONT: &'static str = "JetBrainsMono Nerd Font";

    pub fn new(accent: AccentPreset, transparency: TransparencyLevel) -> Self {
        Self {
            accent,
            transparency,
        }
    }

    pub fn bg_chrome(&self) -> Rgba {
        let (r, g, b) = self.accent.mica_base_rgb();
        Rgba {
            r: r * 0.78,
            g: g * 0.78,
            b: b * 0.78,
            a: (self.transparency.alpha_scale() + 0.07).min(0.92),
        }
    }

    pub fn bg_canvas(&self) -> Rgba {
        let (r, g, b) = self.accent.mica_base_rgb();
        Rgba {
            r: (r * 1.12).min(1.0),
            g: (g * 1.12).min(1.0),
            b: (b * 1.12).min(1.0),
            a: self.transparency.alpha_scale(),
        }
    }

    pub fn bg_statusbar(&self) -> Rgba {
        let (r, g, b) = self.accent.mica_base_rgb();
        Rgba {
            r: r * 0.65,
            g: g * 0.65,
            b: b * 0.65,
            a: (self.transparency.alpha_scale() + 0.10).min(0.92),
        }
    }

    pub fn bg_card(&self) -> Rgba {
        let (r, g, b) = self.accent.mica_base_rgb();
        Rgba {
            r: (r + 0.065).min(1.0),
            g: (g + 0.075).min(1.0),
            b: (b + 0.085).min(1.0),
            a: 0.76,
        }
    }

    pub fn bg_card_hover(&self) -> Rgba {
        let (r, g, b) = self.accent.mica_base_rgb();
        Rgba {
            r: (r + 0.10).min(1.0),
            g: (g + 0.115).min(1.0),
            b: (b + 0.13).min(1.0),
            a: 0.86,
        }
    }

    pub fn bg_control(&self) -> Rgba {
        rgba(0xffffff14)
    }

    pub fn bg_control_hover(&self) -> Rgba {
        rgba(0xffffff22)
    }

    pub fn bg_input(&self) -> Rgba {
        rgba(0x00000038)
    }

    pub fn bg_nav_active(&self) -> Rgba {
        rgba(0xffffff15)
    }

    pub fn bg_nav_hover(&self) -> Rgba {
        rgba(0xffffff0c)
    }

    pub fn bg_modal_backdrop(&self) -> Rgba {
        rgba(0x00000099)
    }

    pub fn bg_modal(&self) -> Rgba {
        let (r, g, b) = self.accent.mica_base_rgb();
        Rgba {
            r: (r + 0.04).min(1.0),
            g: (g + 0.05).min(1.0),
            b: (b + 0.06).min(1.0),
            a: 0.96,
        }
    }

    pub fn border_subtle(&self) -> Rgba {
        rgba(0xffffff12)
    }

    pub fn border_card(&self) -> Rgba {
        rgba(0xffffff1a)
    }

    pub fn border_card_hover(&self) -> Rgba {
        self.accent.border_tint()
    }

    pub fn border_control(&self) -> Rgba {
        rgba(0xffffff24)
    }

    pub fn text_primary() -> Rgba {
        rgb(0xf4f9fc)
    }

    pub fn text_secondary() -> Rgba {
        rgb(0xc8dae6)
    }

    pub fn text_muted() -> Rgba {
        rgb(0x8aa3b4)
    }

    pub fn status_ok() -> Rgba {
        rgb(0x6ccb5f)
    }

    pub fn status_ok_bg() -> Rgba {
        rgba(0x6ccb5f24)
    }

    pub fn status_warn() -> Rgba {
        rgb(0xfce100)
    }

    pub fn status_warn_bg() -> Rgba {
        rgba(0xfce10022)
    }

    pub fn status_err() -> Rgba {
        rgb(0xff8e9e)
    }

    pub fn status_err_bg() -> Rgba {
        rgba(0xff8e9e24)
    }
}
