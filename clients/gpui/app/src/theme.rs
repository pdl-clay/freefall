//! Freefall design tokens ported directly from
//! `origin/main:app/Sources/FreefallClient/UI/Theme.swift`.

use gpui::{Background, Hsla, linear_color_stop, linear_gradient, rgba};

#[derive(Copy, Clone, Debug, Eq, PartialEq, Default)]
pub enum Appearance {
    #[default]
    Dark,
    Light,
}

impl Appearance {
    pub fn toggle(self) -> Self {
        match self {
            Self::Light => Self::Dark,
            Self::Dark => Self::Light,
        }
    }

    pub fn is_dark(self) -> bool {
        matches!(self, Self::Dark)
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Light",
            Self::Dark => "Dark",
        }
    }
}

/// Convert a 24-bit RGB hex value plus float alpha (0.0..=1.0) into `Hsla`.
pub fn hex(rgb: u32, alpha: f32) -> Hsla {
    let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
    rgba((rgb << 8) | a).into()
}

/// Light/dark dynamic palette matching `Theme.Palette` in `Theme.swift`.
#[derive(Copy, Clone, Debug)]
pub struct Palette {
    pub canopy: Hsla,
    pub canopy_hi: Hsla,
    pub canopy_deep: Hsla,
    pub canopy_soft: Hsla,
    pub sky: Hsla,
    pub hold: Hsla,
    pub hold_deep: Hsla,
    pub cutaway: Hsla,
    pub landed: Hsla,
    pub ink: Hsla,
    pub ink2: Hsla,
    pub ink3: Hsla,
    pub hairline: Hsla,
    pub hairline_strong: Hsla,
    pub surface: Hsla,
    pub surface_sunken: Hsla,
    pub material_tint: Hsla,
    pub stratos: Hsla,
}

impl Palette {
    pub fn for_appearance(appearance: Appearance) -> Self {
        if appearance.is_dark() {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn light() -> Self {
        Self {
            canopy: hex(0xFF6233, 1.0),
            canopy_hi: hex(0xFF8F61, 1.0),
            canopy_deep: hex(0xE34A1C, 1.0),
            canopy_soft: hex(0xFF6233, 0.12),
            sky: hex(0x5E9BFF, 1.0),
            hold: hex(0xF2A600, 1.0),
            hold_deep: hex(0xD48A00, 1.0),
            cutaway: hex(0xE3365A, 1.0),
            landed: hex(0x1FA971, 1.0),
            ink: hex(0x15171C, 1.0),
            ink2: hex(0x5A606C, 1.0),
            ink3: hex(0x8C919C, 1.0),
            hairline: hex(0x15171C, 0.10),
            hairline_strong: hex(0x15171C, 0.16),
            surface: hex(0xFFFFFF, 1.0),
            surface_sunken: hex(0xF2F3F5, 1.0),
            material_tint: hex(0xFFFFFF, 0.72),
            stratos: hex(0x0E1222, 1.0),
        }
    }

    pub fn dark() -> Self {
        Self {
            canopy: hex(0xFF7246, 1.0),
            canopy_hi: hex(0xFF9C73, 1.0),
            canopy_deep: hex(0xF0582B, 1.0),
            canopy_soft: hex(0xFF7246, 0.16),
            sky: hex(0x7EAFFF, 1.0),
            hold: hex(0xFFBB2E, 1.0),
            hold_deep: hex(0xE8A010, 1.0),
            cutaway: hex(0xFF5577, 1.0),
            landed: hex(0x38C98B, 1.0),
            ink: hex(0xF3F4F7, 1.0),
            ink2: hex(0xA4A9B5, 1.0),
            ink3: hex(0x6D7380, 1.0),
            hairline: hex(0xFFFFFF, 0.09),
            hairline_strong: hex(0xFFFFFF, 0.16),
            surface: hex(0x1D1F26, 1.0),
            surface_sunken: hex(0x15171C, 1.0),
            material_tint: hex(0x1E2028, 0.78),
            stratos: hex(0x0E1222, 1.0),
        }
    }

    /// Three-stop gradient colours matching `Theme.Gradient.colors(for:)`.
    pub fn state_gradient_colors(&self, state: BuddyState) -> [Hsla; 3] {
        match state {
            BuddyState::Waiting | BuddyState::Paused => {
                [self.hold.opacity(0.85), self.hold, self.hold_deep]
            }
            BuddyState::Error => [self.cutaway.opacity(0.85), self.cutaway, self.cutaway],
            _ => [self.canopy_hi, self.canopy, self.canopy_deep],
        }
    }

    /// GPUI two-stop linear gradient approximating `Theme.Gradient.body(for:)`.
    /// (GPUI 0.3.0 `linear_gradient` accepts two color stops; angle 135° matches
    /// SwiftUI `.topLeading -> .bottomTrailing`.)
    pub fn state_gradient(&self, state: BuddyState) -> Background {
        let [from, _mid, to] = self.state_gradient_colors(state);
        linear_gradient(135.0, linear_color_stop(from, 0.0), linear_color_stop(to, 1.0))
    }

    /// Altitude onboarding gradient: high (cool) to horizon (warm).
    pub fn altitude_gradient() -> Background {
        linear_gradient(
            180.0,
            linear_color_stop(hex(0x8DB3EC, 1.0), 0.0),
            linear_color_stop(hex(0xF4A27C, 1.0), 1.0),
        )
    }

    /// Status dot colour matching `BuddyState.dot`.
    pub fn state_dot(&self, state: BuddyState) -> Hsla {
        match state {
            BuddyState::Waiting | BuddyState::Paused => self.hold,
            BuddyState::Error => self.cutaway,
            BuddyState::Done => self.landed,
            _ => self.canopy,
        }
    }

    /// Soft drop glow colour matching `BuddyView.glow`.
    pub fn state_glow(&self, state: BuddyState) -> Hsla {
        match state {
            BuddyState::Waiting | BuddyState::Paused => self.hold.opacity(0.45),
            BuddyState::Error => self.cutaway.opacity(0.40),
            BuddyState::Working => self.canopy.opacity(0.55),
            _ => self.canopy.opacity(0.40),
        }
    }
}

/// What the Drop shows. One mapping from protocol labels, in one place.
#[derive(Copy, Clone, Debug, Eq, PartialEq, Default)]
pub enum BuddyState {
    #[default]
    Idle,
    Listening,
    Thinking,
    Working,
    Waiting,
    Paused,
    Error,
    Done,
}

impl BuddyState {
    pub const ALL: [Self; 8] = [
        Self::Idle,
        Self::Listening,
        Self::Thinking,
        Self::Working,
        Self::Waiting,
        Self::Paused,
        Self::Error,
        Self::Done,
    ];

    pub fn from_label(label: &str) -> Self {
        match label {
            "Listening" => Self::Listening,
            "Thinking" => Self::Thinking,
            "Working" => Self::Working,
            "Paused" => Self::Paused,
            "Waiting for you" => Self::Waiting,
            "Error" => Self::Error,
            "Done" => Self::Done,
            _ => Self::Idle,
        }
    }

    pub fn word(self) -> &'static str {
        match self {
            Self::Idle => "",
            Self::Listening => "Listening",
            Self::Thinking => "Thinking",
            Self::Working => "Working",
            Self::Waiting => "Waiting for you",
            Self::Paused => "Paused",
            Self::Error => "Error",
            Self::Done => "Done",
        }
    }

    pub fn uses_canopy(self) -> bool {
        !matches!(self, Self::Waiting | Self::Paused | Self::Error)
    }

    pub fn next(self) -> Self {
        let idx = Self::ALL.iter().position(|s| *s == self).unwrap_or(0);
        Self::ALL[(idx + 1) % Self::ALL.len()]
    }
}

/// Typography sizes (pt/px) matching `Theme.Typography`.
pub mod typography {
    pub const DISPLAY: f32 = 26.0;
    pub const TITLE: f32 = 15.0;
    pub const HEADLINE: f32 = 13.0;
    pub const BODY: f32 = 13.0;
    pub const BUBBLE: f32 = 13.5;
    pub const LABEL: f32 = 12.0;
    pub const CALLOUT: f32 = 12.0;
    pub const CAPTION: f32 = 11.0;
    pub const MONO: f32 = 11.0;
}

/// Corner radii matching `Theme.Radius`.
pub mod radius {
    pub const BUBBLE: f32 = 14.0;
    pub const POPOVER: f32 = 14.0;
    pub const WINDOW: f32 = 12.0;
    pub const CARD: f32 = 10.0;
    pub const FIELD: f32 = 8.0;
    pub const BUTTON: f32 = 7.0;
    pub const SEGMENT: f32 = 7.0;
    pub const KEYCAP: f32 = 8.0;
}

/// Spacing scale matching `Theme.Space`.
pub mod space {
    pub const S4: f32 = 4.0;
    pub const S6: f32 = 6.0;
    pub const S8: f32 = 8.0;
    pub const S12: f32 = 12.0;
    pub const S16: f32 = 16.0;
    pub const S20: f32 = 20.0;
    pub const S24: f32 = 24.0;
    pub const S32: f32 = 32.0;
    pub const POPOVER_PADDING: f32 = 14.0;
}

/// Animation timing constants matching `Theme.Duration`.
pub mod duration {
    pub const MICRO_SECS: f32 = 0.12;
    pub const FAST_SECS: f32 = 0.18;
    pub const BASE_SECS: f32 = 0.24;
    pub const SLOW_SECS: f32 = 0.40;
}

/// Spring timing specs `(response, damping_fraction)` matching `Theme.Motion`.
pub mod motion {
    pub const SNAPPY: (f32, f32) = (0.28, 0.82);
    pub const BUDDY: (f32, f32) = (0.42, 0.72);
    pub const SOFT: (f32, f32) = (0.55, 0.90);
    pub const POP: (f32, f32) = (0.32, 0.60);
    pub const REDUCED_EASE_OUT_SECS: f32 = 0.20;
}

/// Companion geometry & flight timing matching `Theme.Buddy`.
pub mod buddy {
    pub const SIZE: f32 = 28.0;
    pub const TIP_X: f32 = 3.0;
    pub const TIP_Y: f32 = 3.0;
    pub const TIP_TO_CENTER_X: f32 = 13.0;
    pub const TIP_TO_CENTER_Y: f32 = 13.0;
    pub const REST_OFFSET_X: f32 = 24.0;
    pub const REST_OFFSET_Y: f32 = 20.0;
    pub const BREATH_PERIOD_SECS: f32 = 3.6;
    pub const TRAIL_SAMPLES: usize = 12;
    pub const TRAIL_STEP_SECS: f32 = 0.022;
    pub const MAX_TILT_DEG: f32 = 40.0;
    pub const PILL_GAP: f32 = 22.0;

    /// Type-on speech bubble character reveal cadence.
    pub const BUBBLE_REVEAL_PER_CHAR_SECS: f32 = 0.022;
    pub const BUBBLE_REVEAL_CAP_SECS: f32 = 0.900;
    pub const BUBBLE_FADE_OUT_SECS: f32 = 0.350;
}
