use iced::{Color, Font, font};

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
        (outer - padding).max(Self::XS)
    }
}

/// Exact M3 Expressive typography sizes (baseline and emphasized share identical sizes;
/// emphasized switches weight Regular->Medium or Medium->Bold).
pub struct TypeScale;

#[allow(dead_code)]
impl TypeScale {
    pub const HEADLINE_LARGE: f32 = 32.0;
    pub const HEADLINE_MEDIUM: f32 = 28.0;
    pub const HEADLINE_SMALL: f32 = 24.0;
    pub const TITLE_LARGE: f32 = 22.0;
    pub const TITLE_MEDIUM: f32 = 16.0;
    pub const TITLE_SMALL: f32 = 14.0;
    pub const BODY_LARGE: f32 = 16.0;
    pub const BODY_MEDIUM: f32 = 14.0;
    pub const BODY_SMALL: f32 = 12.0;
    pub const LABEL_LARGE: f32 = 14.0;
    pub const LABEL_MEDIUM: f32 = 12.0;
    pub const LABEL_SMALL: f32 = 11.0;

    pub fn medium_font() -> Font {
        Font {
            weight: font::Weight::Medium,
            ..Font::DEFAULT
        }
    }

    pub fn bold_font() -> Font {
        Font {
            weight: font::Weight::Bold,
            ..Font::DEFAULT
        }
    }

    pub fn mono_font() -> Font {
        Font::MONOSPACE
    }
}

/// Material 3 tonal surface + semantic accent palette (Indigo/Teal seed),
/// extended with subtle neumorphic rim & ambient shadow tokens.
#[allow(dead_code)]
#[derive(Debug, Clone, Copy)]
pub struct Palette {
    pub is_dark: bool,
    // M3 tone-based surface roles (never elevation-overlay derived)
    pub surface: Color,
    pub surface_container_lowest: Color,
    pub surface_container_low: Color,
    pub surface_container: Color,
    pub surface_container_high: Color,
    pub surface_container_highest: Color,

    // Content & outline roles (>= 4.5:1 small text contrast)
    pub on_surface: Color,
    pub on_surface_variant: Color,
    pub outline: Color,
    pub outline_variant: Color,

    // Primary (agent actions & active focus)
    pub primary: Color,
    pub on_primary: Color,
    pub primary_container: Color,
    pub on_primary_container: Color,

    // Secondary (study blocks, courses, habits)
    pub secondary: Color,
    pub on_secondary: Color,
    pub secondary_container: Color,
    pub on_secondary_container: Color,

    // Tertiary (crunch alerts, class-skip proposals, PDF import)
    pub tertiary: Color,
    pub on_tertiary: Color,
    pub tertiary_container: Color,
    pub on_tertiary_container: Color,

    // Semantic error / warning / success accents
    pub error: Color,
    pub on_error: Color,
    pub error_container: Color,
    pub on_error_container: Color,
    pub success: Color,
    pub success_container: Color,

    // Design decision (subtle neumorphism): top-left specular rim + soft diffused shadow
    pub neu_light_rim: Color,
    pub neu_inset_rim: Color,
    pub neu_shadow: Color,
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
            surface: rgb(15, 18, 25),
            surface_container_lowest: rgb(10, 12, 18),
            surface_container_low: rgb(20, 24, 34),
            surface_container: rgb(25, 30, 42),
            surface_container_high: rgb(33, 39, 54),
            surface_container_highest: rgb(42, 50, 68),

            on_surface: rgb(232, 236, 246),
            on_surface_variant: rgb(164, 174, 196),
            outline: rgb(118, 129, 152),
            outline_variant: rgb(54, 63, 84),

            primary: rgb(144, 178, 255),
            on_primary: rgb(13, 34, 78),
            primary_container: rgb(34, 57, 112),
            on_primary_container: rgb(219, 230, 255),

            secondary: rgb(118, 214, 200),
            on_secondary: rgb(6, 52, 46),
            secondary_container: rgb(23, 74, 68),
            on_secondary_container: rgb(196, 244, 236),

            tertiary: rgb(255, 184, 118),
            on_tertiary: rgb(68, 36, 4),
            tertiary_container: rgb(92, 54, 18),
            on_tertiary_container: rgb(255, 224, 194),

            error: rgb(255, 148, 148),
            on_error: rgb(88, 14, 18),
            error_container: rgb(110, 28, 34),
            on_error_container: rgb(255, 218, 218),

            success: rgb(134, 226, 162),
            success_container: rgb(24, 78, 44),

            neu_light_rim: rgba(255, 255, 255, 0.08),
            neu_inset_rim: rgba(0, 0, 0, 0.45),
            neu_shadow: rgba(3, 5, 10, 0.55),
        }
    }

    pub const fn light() -> Self {
        Self {
            is_dark: false,
            surface: rgb(245, 247, 252),
            surface_container_lowest: rgb(234, 238, 247),
            surface_container_low: rgb(240, 243, 250),
            surface_container: rgb(250, 251, 255),
            surface_container_high: rgb(255, 255, 255),
            surface_container_highest: rgb(225, 231, 244),

            on_surface: rgb(24, 29, 41),
            on_surface_variant: rgb(74, 83, 104),
            outline: rgb(116, 126, 148),
            outline_variant: rgb(206, 213, 228),

            primary: rgb(47, 90, 196),
            on_primary: rgb(255, 255, 255),
            primary_container: rgb(219, 230, 255),
            on_primary_container: rgb(18, 43, 102),

            secondary: rgb(16, 116, 104),
            on_secondary: rgb(255, 255, 255),
            secondary_container: rgb(198, 242, 234),
            on_secondary_container: rgb(8, 56, 50),

            tertiary: rgb(166, 86, 16),
            on_tertiary: rgb(255, 255, 255),
            tertiary_container: rgb(255, 226, 196),
            on_tertiary_container: rgb(78, 38, 4),

            error: rgb(186, 26, 36),
            on_error: rgb(255, 255, 255),
            error_container: rgb(255, 218, 218),
            on_error_container: rgb(96, 12, 18),

            success: rgb(22, 126, 62),
            success_container: rgb(208, 244, 218),

            neu_light_rim: rgba(255, 255, 255, 0.80),
            neu_inset_rim: rgba(145, 158, 186, 0.35),
            neu_shadow: rgba(56, 72, 108, 0.14),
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
