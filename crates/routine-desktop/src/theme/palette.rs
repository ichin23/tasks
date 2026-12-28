use chrono::{Datelike, NaiveDate};
use iced::{Color, Font, font};

/// Embedded fonts (Plus Jakarta Sans 400/500/600/700 + JetBrains Mono 400/600).
pub const FONT_SANS_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/PlusJakartaSans-Regular.ttf");
pub const FONT_SANS_MEDIUM: &[u8] =
    include_bytes!("../../assets/fonts/PlusJakartaSans-Medium.ttf");
pub const FONT_SANS_SEMIBOLD: &[u8] =
    include_bytes!("../../assets/fonts/PlusJakartaSans-SemiBold.ttf");
pub const FONT_SANS_BOLD: &[u8] = include_bytes!("../../assets/fonts/PlusJakartaSans-Bold.ttf");
pub const FONT_MONO_REGULAR: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-Regular.ttf");
pub const FONT_MONO_SEMIBOLD: &[u8] =
    include_bytes!("../../assets/fonts/JetBrainsMono-SemiBold.ttf");

/// Exact M3 Expressive 10-step corner radius scale (dp/px).
pub struct Radius;

#[allow(dead_code)]
impl Radius {
    pub const NONE: f32 = 0.0;
    pub const XS: f32 = 4.0;
    pub const SM: f32 = 8.0;
    pub const MD: f32 = 12.0;
    pub const LG: f32 = 16.0;
    /// Added in M3 Expressive (`CornerLargeIncreased`)
    pub const LG_INCREASED: f32 = 20.0;
    pub const XL: f32 = 28.0;
    /// Added in M3 Expressive (`CornerExtraLargeIncreased`)
    pub const XL_INCREASED: f32 = 32.0;
    /// Added in M3 Expressive (`CornerExtraExtraLarge`)
    pub const XXL: f32 = 48.0;
    pub const FULL: f32 = 999.0;

    /// Strict M3 optical roundness for nested containers: `inner = outer - padding`.
    pub fn optical_inner(outer: f32, padding: f32) -> f32 {
        (outer - padding).max(Self::SM)
    }
}

/// Exact M3 Expressive typography scale using embedded Plus Jakarta Sans + JetBrains Mono.
pub struct TypeScale;

#[allow(dead_code)]
impl TypeScale {
    pub const DISPLAY_SMALL: f32 = 36.0;
    pub const HEADLINE_LARGE: f32 = 32.0;
    pub const HEADLINE_MEDIUM: f32 = 28.0;
    pub const HEADLINE_SMALL: f32 = 24.0;
    pub const TITLE_LARGE: f32 = 22.0;
    pub const TITLE_MEDIUM: f32 = 16.0;
    pub const TITLE_SMALL: f32 = 14.0;
    pub const BODY_LARGE: f32 = 16.0;
    pub const BODY_MEDIUM: f32 = 14.0;
    pub const BODY_SMALL: f32 = 12.5;
    pub const LABEL_LARGE: f32 = 14.0;
    pub const LABEL_MEDIUM: f32 = 12.0;
    pub const LABEL_SMALL: f32 = 11.0;

    pub fn sans_regular() -> Font {
        Font {
            family: font::Family::Name("Plus Jakarta Sans"),
            weight: font::Weight::Normal,
            ..Font::DEFAULT
        }
    }

    pub fn sans_medium() -> Font {
        Font {
            family: font::Family::Name("Plus Jakarta Sans"),
            weight: font::Weight::Medium,
            ..Font::DEFAULT
        }
    }

    pub fn sans_semibold() -> Font {
        Font {
            family: font::Family::Name("Plus Jakarta Sans"),
            weight: font::Weight::Semibold,
            ..Font::DEFAULT
        }
    }

    pub fn sans_bold() -> Font {
        Font {
            family: font::Family::Name("Plus Jakarta Sans"),
            weight: font::Weight::Bold,
            ..Font::DEFAULT
        }
    }

    pub fn mono_regular() -> Font {
        Font {
            family: font::Family::Name("JetBrains Mono"),
            weight: font::Weight::Normal,
            ..Font::MONOSPACE
        }
    }

    pub fn mono_semibold() -> Font {
        Font {
            family: font::Family::Name("JetBrains Mono"),
            weight: font::Weight::Semibold,
            ..Font::MONOSPACE
        }
    }
}

/// Formats a NaiveDate naturally in Brazilian Portuguese (e.g. "Segunda, 28 de dezembro").
pub fn format_date_pt(date: NaiveDate) -> String {
    let weekday = match date.weekday() {
        chrono::Weekday::Mon => "Segunda",
        chrono::Weekday::Tue => "Terça",
        chrono::Weekday::Wed => "Quarta",
        chrono::Weekday::Thu => "Quinta",
        chrono::Weekday::Fri => "Sexta",
        chrono::Weekday::Sat => "Sábado",
        chrono::Weekday::Sun => "Domingo",
    };
    let month = match date.month() {
        1 => "janeiro",
        2 => "fevereiro",
        3 => "março",
        4 => "abril",
        5 => "maio",
        6 => "junho",
        7 => "julho",
        8 => "agosto",
        9 => "setembro",
        10 => "outubro",
        11 => "novembro",
        _ => "dezembro",
    };
    format!("{weekday}, {} de {month}", date.day())
}

/// Material 3 Expressive tonal surface + semantic accent palette (Indigo/Teal/Amber seed),
/// extended with subtle neumorphic directional light/shadow gradients (no ghost-card borders).
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,

    // M3 tone-based surface roles
    pub surface: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,

    // Content & outline roles (>= 4.5:1 body text contrast)
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,

    // Primary (active focus & primary action — one high-emphasis CTA per view)
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub primary_container_hi: Color,
    pub on_primary_container: Color,
    pub on_primary_container_muted: Color,

    // Secondary (nav active indicator, tonal controls, habits)
    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,

    // Tertiary (class-skip proposals, PDF import, crunch alerts)
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub tertiary_container_hi: Color,
    pub on_tertiary_container: Color,

    // Error / Success semantic roles
    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,
    pub success: Color,
    pub success_container: Color,
    pub on_success_container: Color,

    // Soft neumorphism (subtle directional gradient stops + diffused ambient shadow)
    pub neu_raise_hi: Color,
    pub neu_raise_lo: Color,
    pub neu_inset_hi: Color,
    pub neu_inset_lo: Color,
    pub neu_shadow: Color,
    pub neu_shadow_soft: Color,
    pub divider: Color,
}

const fn rgb(r: u8, g: u8, b: u8) -> Color {
    Color::from_rgb(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0)
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> Color {
    Color::from_rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a)
}

impl Palette {
    pub const fn dark() -> Self {
        Self {
            is_dark: true,
            surface: rgb(16, 19, 26),
            surface_container_lowest: rgb(11, 14, 20),
            surface_container_low: rgb(21, 25, 35),
            surface_container: rgb(27, 32, 45),
            surface_container_high: rgb(34, 40, 56),
            surface_container_highest: rgb(44, 52, 72),

            on_surface: rgb(235, 239, 248),
            on_surface_variant: rgb(156, 168, 192),
            outline: rgb(116, 128, 154),
            outline_variant: rgb(52, 61, 82),

            primary: rgb(148, 182, 255),
            on_primary: rgb(11, 31, 74),
            primary_container: rgb(30, 49, 94),
            primary_container_hi: rgb(41, 64, 118),
            on_primary_container: rgb(224, 234, 255),
            on_primary_container_muted: rgb(172, 196, 244),

            secondary: rgb(118, 214, 198),
            on_secondary: rgb(6, 52, 46),
            secondary_container: rgb(25, 68, 63),
            on_secondary_container: rgb(198, 244, 236),

            tertiary: rgb(255, 186, 122),
            on_tertiary: rgb(68, 34, 4),
            tertiary_container: rgb(76, 46, 18),
            tertiary_container_hi: rgb(94, 58, 24),
            on_tertiary_container: rgb(255, 224, 194),

            error: rgb(255, 152, 152),
            on_error: rgb(88, 14, 18),
            error_container: rgb(96, 26, 32),
            on_error_container: rgb(255, 218, 218),

            success: rgb(126, 224, 158),
            success_container: rgb(22, 68, 40),
            on_success_container: rgb(198, 246, 212),

            neu_raise_hi: rgb(33, 39, 54),
            neu_raise_lo: rgb(24, 29, 41),
            neu_inset_hi: rgb(12, 15, 22),
            neu_inset_lo: rgb(19, 23, 33),
            neu_shadow: rgba(2, 4, 10, 0.42),
            neu_shadow_soft: rgba(2, 4, 10, 0.24),
            divider: rgba(255, 255, 255, 0.06),
        }
    }

    pub const fn light() -> Self {
        Self {
            is_dark: false,
            surface: rgb(243, 246, 252),
            surface_container_lowest: rgb(232, 236, 246),
            surface_container_low: rgb(237, 241, 250),
            surface_container: rgb(249, 250, 255),
            surface_container_high: rgb(255, 255, 255),
            surface_container_highest: rgb(223, 230, 244),

            on_surface: rgb(22, 27, 39),
            on_surface_variant: rgb(78, 88, 110),
            outline: rgb(118, 128, 152),
            outline_variant: rgb(206, 214, 230),

            primary: rgb(44, 88, 196),
            on_primary: rgb(255, 255, 255),
            primary_container: rgb(216, 228, 255),
            primary_container_hi: rgb(232, 240, 255),
            on_primary_container: rgb(16, 40, 96),
            on_primary_container_muted: rgb(54, 80, 142),

            secondary: rgb(15, 118, 106),
            on_secondary: rgb(255, 255, 255),
            secondary_container: rgb(198, 242, 234),
            on_secondary_container: rgb(8, 56, 50),

            tertiary: rgb(164, 84, 14),
            on_tertiary: rgb(255, 255, 255),
            tertiary_container: rgb(255, 228, 200),
            tertiary_container_hi: rgb(255, 238, 220),
            on_tertiary_container: rgb(76, 36, 4),

            error: rgb(186, 26, 36),
            on_error: rgb(255, 255, 255),
            error_container: rgb(255, 218, 218),
            on_error_container: rgb(96, 12, 18),

            success: rgb(20, 124, 62),
            success_container: rgb(208, 244, 218),
            on_success_container: rgb(10, 62, 30),

            neu_raise_hi: rgb(255, 255, 255),
            neu_raise_lo: rgb(242, 245, 252),
            neu_inset_hi: rgb(228, 233, 244),
            neu_inset_lo: rgb(240, 243, 250),
            neu_shadow: rgba(48, 66, 108, 0.11),
            neu_shadow_soft: rgba(48, 66, 108, 0.06),
            divider: rgba(24, 34, 58, 0.08),
        }
    }

    pub fn for_mode(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    pub fn iced_theme(self) -> iced::Theme {
        if self.is_dark {
            iced::Theme::Dark
        } else {
            iced::Theme::Light
        }
    }
}
