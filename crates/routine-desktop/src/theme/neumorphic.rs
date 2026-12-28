use iced::border::Radius as BorderRadius;
use iced::gradient;
use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Gradient, Radians, Shadow, Theme, Vector};

use super::palette::{Palette, Radius};

fn soft_diagonal_gradient(top_left: Color, bottom_right: Color) -> Background {
    Background::Gradient(Gradient::Linear(
        gradient::Linear::new(Radians(2.356)) // 135 deg top-left -> bottom-right
            .add_stop(0.0, top_left)
            .add_stop(1.0, bottom_right),
    ))
}

pub fn canvas_surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        text_color: Some(p.on_surface),
        ..Default::default()
    }
}

pub fn rail_surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container_low)),
        text_color: Some(p.on_surface),
        ..Default::default()
    }
}

pub fn drawer_surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container_low)),
        text_color: Some(p.on_surface),
        shadow: Shadow {
            color: p.neu_shadow_soft,
            offset: Vector::new(-6.0, 0.0),
            blur_radius: 24.0,
        },
        ..Default::default()
    }
}

/// Hairline horizontal/vertical divider (uses M3 `outline_variant` / soft alpha).
pub fn hairline_divider(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.divider)),
        ..Default::default()
    }
}

/// Hero Moment 1: "Foco Agora" card — M3 Expressive 32px radius + soft neumorphic diagonal light
/// and diffused ambient shadow (no hard 1px border competing with shadow).
pub fn hero_focus_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(soft_diagonal_gradient(
            p.primary_container_hi,
            p.primary_container,
        )),
        text_color: Some(p.on_primary_container),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::XL_INCREASED.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow,
            offset: Vector::new(0.0, 12.0),
            blur_radius: 30.0,
        },
        snap: false,
    }
}

/// Hero Moment 2: Pending Agent Proposal (ClassSkip / PDF Import) in warm tertiary container.
pub fn proposal_hero_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(soft_diagonal_gradient(
            p.tertiary_container_hi,
            p.tertiary_container,
        )),
        text_color: Some(p.on_tertiary_container),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::XL.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow,
            offset: Vector::new(0.0, 10.0),
            blur_radius: 26.0,
        },
        snap: false,
    }
}

/// Soft neumorphic elevated surface (subtle top-left light -> bottom-right shade + soft shadow,
/// no competing border). Used sparingly for primary content panels.
pub fn neu_surface(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(soft_diagonal_gradient(p.neu_raise_hi, p.neu_raise_lo)),
        text_color: Some(p.on_surface),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow_soft,
            offset: Vector::new(0.0, 8.0),
            blur_radius: 22.0,
        },
        snap: false,
    }
}

/// Clean M3 Filled tonal container (separation purely by surface tone, zero shadow/border noise).
pub fn tonal_card(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container)),
        text_color: Some(p.on_surface),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Soft inset neumorphic container (for prompt composer, empty timeline trays, grouped inputs).
pub fn neu_inset(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(soft_diagonal_gradient(p.neu_inset_hi, p.neu_inset_lo)),
        text_color: Some(p.on_surface),
        border: Border {
            color: Color {
                a: if p.is_dark { 0.45 } else { 0.55 },
                ..p.outline_variant
            },
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Clean tonal block surface (no harsh outline — separation via semantic tint alone).
pub fn block_surface(bg: Color, fg: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

pub fn pill_badge(bg: Color, fg: Color) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: Radius::FULL.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Asymmetric modern chat bubbles (tail corner tighter).
pub fn chat_bubble(p: Palette, is_user: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (bg, fg, radius) = if is_user {
            (
                soft_diagonal_gradient(p.primary_container_hi, p.primary_container),
                p.on_primary_container,
                BorderRadius {
                    top_left: 20.0,
                    top_right: 20.0,
                    bottom_right: 6.0,
                    bottom_left: 20.0,
                },
            )
        } else {
            (
                Background::Color(p.surface_container_high),
                p.on_surface,
                BorderRadius {
                    top_left: 20.0,
                    top_right: 20.0,
                    bottom_right: 20.0,
                    bottom_left: 6.0,
                },
            )
        };
        container::Style {
            background: Some(bg),
            text_color: Some(fg),
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius,
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// M3 Expressive FAB (rounded square 16px -> morphs to 12px when pressed).
pub fn fab_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg_hi, bg_lo, radius) = match status {
            button::Status::Hovered => (
                lighten(p.primary_container_hi, if p.is_dark { 0.06 } else { -0.04 }),
                lighten(p.primary_container, if p.is_dark { 0.05 } else { -0.04 }),
                Radius::LG,
            ),
            button::Status::Pressed => (
                lighten(p.primary_container, -0.03),
                lighten(p.primary_container, -0.06),
                Radius::MD,
            ),
            _ => (p.primary_container_hi, p.primary_container, Radius::LG),
        };
        button::Style {
            background: Some(soft_diagonal_gradient(bg_hi, bg_lo)),
            text_color: p.on_primary_container,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow {
                color: p.neu_shadow_soft,
                offset: Vector::new(0.0, 6.0),
                blur_radius: 16.0,
            },
            snap: false,
        }
    }
}

/// M3 Expressive Filled button (High emphasis — max 1 per screen).
/// Round pill resting -> morphs to 12px on press!
pub fn filled_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, radius) = match status {
            button::Status::Hovered => (
                lighten(p.primary, if p.is_dark { 0.06 } else { -0.06 }),
                Radius::FULL,
            ),
            button::Status::Pressed => (lighten(p.primary, -0.08), Radius::MD),
            button::Status::Disabled => (Color { a: 0.35, ..p.primary }, Radius::FULL),
            button::Status::Active => (p.primary, Radius::FULL),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_primary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow {
                color: p.neu_shadow_soft,
                offset: Vector::new(0.0, 4.0),
                blur_radius: 14.0,
            },
            snap: false,
        }
    }
}

/// M3 Expressive Filled Tertiary button (for Proposal approval Hero CTA).
pub fn filled_tertiary_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, radius) = match status {
            button::Status::Hovered => (
                lighten(p.tertiary, if p.is_dark { 0.06 } else { -0.06 }),
                Radius::FULL,
            ),
            button::Status::Pressed => (lighten(p.tertiary, -0.08), Radius::MD),
            _ => (p.tertiary, Radius::FULL),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_tertiary,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow {
                color: p.neu_shadow_soft,
                offset: Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
            snap: false,
        }
    }
}

/// M3 Expressive Tonal button (Medium emphasis — secondaryContainer, no shadow).
pub fn tonal_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, radius) = match status {
            button::Status::Hovered => (
                lighten(p.secondary_container, if p.is_dark { 0.06 } else { -0.05 }),
                Radius::FULL,
            ),
            button::Status::Pressed => (lighten(p.secondary_container, -0.05), Radius::MD),
            _ => (p.secondary_container, Radius::FULL),
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_secondary_container,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// M3 Outlined button (Medium emphasis — alternative / cancel / escape action).
pub fn outlined_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, radius) = match status {
            button::Status::Hovered => (Some(Background::Color(p.surface_container_high)), Radius::FULL),
            button::Status::Pressed => (Some(Background::Color(p.surface_container_highest)), Radius::MD),
            _ => (None, Radius::FULL),
        };
        button::Style {
            background: bg,
            text_color: p.on_surface,
            border: Border {
                color: p.outline_variant,
                width: 1.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// M3 Text button (Low emphasis — invisible at rest, subtle hover fill).
pub fn text_button(_p: Palette, tint: Color) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, radius) = match status {
            button::Status::Hovered => (
                Some(Background::Color(Color { a: 0.10, ..tint })),
                Radius::FULL,
            ),
            button::Status::Pressed => (
                Some(Background::Color(Color { a: 0.18, ..tint })),
                Radius::MD,
            ),
            _ => (None, Radius::FULL),
        };
        button::Style {
            background: bg,
            text_color: tint,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// M3 Icon button (compact circular target, subtle state layer on hover/press).
pub fn icon_button(
    p: Palette,
    active_tint: Option<Color>,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let fg = active_tint.unwrap_or(p.on_surface_variant);
        let (bg, radius) = match status {
            button::Status::Hovered => (
                Some(Background::Color(Color {
                    a: if p.is_dark { 0.10 } else { 0.08 },
                    ..p.on_surface
                })),
                Radius::FULL,
            ),
            button::Status::Pressed => (
                Some(Background::Color(Color {
                    a: if p.is_dark { 0.16 } else { 0.13 },
                    ..p.on_surface
                })),
                Radius::MD,
            ),
            _ => (None, Radius::FULL),
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: radius.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// M3 Expressive Navigation Rail destination item.
/// Uses `secondary_container` indicator for active state (exact M3 Navigation Rail color role).
pub fn rail_item_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg) = if active {
            (Some(Background::Color(p.secondary_container)), p.on_secondary_container)
        } else if status == button::Status::Hovered {
            (
                Some(Background::Color(Color {
                    a: if p.is_dark { 0.07 } else { 0.06 },
                    ..p.on_surface
                })),
                p.on_surface,
            )
        } else {
            (None, p.on_surface_variant)
        };
        button::Style {
            background: bg,
            text_color: fg,
            border: Border {
                color: Color::TRANSPARENT,
                width: 0.0,
                radius: Radius::FULL.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// M3 Expressive Toggle / Filter Chip (round unselected -> square-ish 10px when selected!).
pub fn toggle_chip(p: Palette, selected: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, border_c, radius) = if selected {
            (
                p.secondary_container,
                p.on_secondary_container,
                Color::TRANSPARENT,
                Radius::MD, // M3 Expressive shape morph on selection
            )
        } else if status == button::Status::Hovered {
            (
                p.surface_container_high,
                p.on_surface,
                p.outline_variant,
                Radius::FULL,
            )
        } else {
            (
                Color::TRANSPARENT,
                p.on_surface_variant,
                p.outline_variant,
                Radius::FULL,
            )
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_c,
                width: if selected { 0.0 } else { 1.0 },
                radius: radius.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

/// Clean inset text input (for forms & settings).
pub fn neu_text_input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let (border_color, width) = match status {
            text_input::Status::Focused { .. } => (p.primary, 1.5),
            text_input::Status::Hovered => (p.outline, 1.0),
            _ => (
                Color {
                    a: if p.is_dark { 0.50 } else { 0.65 },
                    ..p.outline_variant
                },
                1.0,
            ),
        };
        text_input::Style {
            background: soft_diagonal_gradient(p.neu_inset_hi, p.neu_inset_lo),
            border: Border {
                color: border_color,
                width,
                radius: Radius::MD.into(),
            },
            icon: p.on_surface_variant,
            placeholder: p.on_surface_variant,
            value: p.on_surface,
            selection: p.primary_container,
        }
    }
}

/// Borderless text input meant to live inside a pill composer tray (`neu_inset`).
pub fn seamless_text_input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, _| text_input::Style {
        background: Background::Color(Color::TRANSPARENT),
        border: Border {
            color: Color::TRANSPARENT,
            width: 0.0,
            radius: 0.0.into(),
        },
        icon: p.on_surface_variant,
        placeholder: p.on_surface_variant,
        value: p.on_surface,
        selection: p.primary_container,
    }
}

fn lighten(c: Color, delta: f32) -> Color {
    Color {
        r: (c.r + delta).clamp(0.0, 1.0),
        g: (c.g + delta).clamp(0.0, 1.0),
        b: (c.b + delta).clamp(0.0, 1.0),
        a: c.a,
    }
}
