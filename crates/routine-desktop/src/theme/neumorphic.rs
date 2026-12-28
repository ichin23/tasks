use iced::widget::{button, container, text_input};
use iced::{Background, Border, Color, Shadow, Theme, Vector};

use super::palette::{Palette, Radius};

pub fn canvas_surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface)),
        text_color: Some(p.on_surface),
        ..Default::default()
    }
}

pub fn rail_surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container)),
        text_color: Some(p.on_surface),
        border: Border {
            color: p.outline_variant,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

pub fn drawer_surface(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container_low)),
        text_color: Some(p.on_surface),
        border: Border {
            color: p.outline_variant,
            width: 1.0,
            radius: 0.0.into(),
        },
        ..Default::default()
    }
}

/// Hero Moment 1: "Foco Agora" card (M3 Expressive 32px radius + soft neumorphic depth).
pub fn hero_focus_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.primary_container)),
        text_color: Some(p.on_primary_container),
        border: Border {
            color: p.neu_light_rim,
            width: 1.2,
            radius: Radius::XL_INCREASED.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow,
            offset: Vector::new(4.0, 10.0),
            blur_radius: 26.0,
        },
        snap: false,
    }
}

/// Hero Moment 2: Pending Agent Proposal card (ClassSkip / PDF Import) in tertiary container.
pub fn proposal_hero_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.tertiary_container)),
        text_color: Some(p.on_tertiary_container),
        border: Border {
            color: p.tertiary,
            width: 1.2,
            radius: Radius::XL.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow,
            offset: Vector::new(3.0, 8.0),
            blur_radius: 22.0,
        },
        snap: false,
    }
}

/// Standard neumorphic card (M3 Expressive 20px radius, subtle top-left light rim + diffused shadow).
pub fn neu_card(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container)),
        text_color: Some(p.on_surface),
        border: Border {
            color: p.neu_light_rim,
            width: 1.0,
            radius: Radius::LG_INCREASED.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow,
            offset: Vector::new(3.0, 6.0),
            blur_radius: 18.0,
        },
        snap: false,
    }
}

/// Elevated neumorphic container for interactive panels / forms.
pub fn neu_card_high(p: Palette) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container_high)),
        text_color: Some(p.on_surface),
        border: Border {
            color: p.neu_light_rim,
            width: 1.0,
            radius: Radius::LG_INCREASED.into(),
        },
        shadow: Shadow {
            color: p.neu_shadow,
            offset: Vector::new(2.0, 5.0),
            blur_radius: 14.0,
        },
        snap: false,
    }
}

/// Soft inset surface (for empty timeline slots, input trays, and nested optical containers).
pub fn neu_inset(p: Palette, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(p.surface_container_lowest)),
        text_color: Some(p.on_surface),
        border: Border {
            color: p.neu_inset_rim,
            width: 1.0,
            radius: radius.into(),
        },
        shadow: Shadow::default(),
        snap: false,
    }
}

/// Semantic tonal block card (nested inside a day/week column -> optical inner radius).
pub fn block_tile(bg: Color, fg: Color, accent: Color, radius: f32) -> impl Fn(&Theme) -> container::Style {
    move |_| container::Style {
        background: Some(Background::Color(bg)),
        text_color: Some(fg),
        border: Border {
            color: accent,
            width: 1.0,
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

pub fn chat_bubble(p: Palette, is_user: bool) -> impl Fn(&Theme) -> container::Style {
    move |_| {
        let (bg, fg, rim) = if is_user {
            (p.primary_container, p.on_primary_container, p.neu_light_rim)
        } else {
            (p.surface_container_high, p.on_surface, p.neu_light_rim)
        };
        container::Style {
            background: Some(Background::Color(bg)),
            text_color: Some(fg),
            border: Border {
                color: rim,
                width: 1.0,
                radius: Radius::LG_INCREASED.into(),
            },
            shadow: Shadow {
                color: p.neu_shadow,
                offset: Vector::new(1.0, 3.0),
                blur_radius: 10.0,
            },
            snap: false,
        }
    }
}

pub fn primary_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = p.primary;
        if status == button::Status::Hovered {
            bg = lighten(bg, if p.is_dark { 0.07 } else { -0.06 });
        } else if status == button::Status::Pressed {
            bg = lighten(bg, -0.08);
        } else if status == button::Status::Disabled {
            bg = Color { a: 0.38, ..p.primary };
        }
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_primary,
            border: Border {
                color: p.neu_light_rim,
                width: 1.0,
                radius: Radius::FULL.into(),
            },
            shadow: Shadow {
                color: p.neu_shadow,
                offset: Vector::new(0.0, 4.0),
                blur_radius: 12.0,
            },
            snap: false,
        }
    }
}

pub fn tonal_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = p.surface_container_highest;
        if status == button::Status::Hovered {
            bg = lighten(bg, if p.is_dark { 0.06 } else { -0.04 });
        } else if status == button::Status::Pressed {
            bg = lighten(bg, -0.05);
        }
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_surface,
            border: Border {
                color: p.neu_light_rim,
                width: 1.0,
                radius: Radius::FULL.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

pub fn tertiary_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = p.tertiary;
        if status == button::Status::Hovered {
            bg = lighten(bg, if p.is_dark { 0.06 } else { -0.06 });
        }
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_tertiary,
            border: Border {
                color: p.neu_light_rim,
                width: 1.0,
                radius: Radius::FULL.into(),
            },
            shadow: Shadow {
                color: p.neu_shadow,
                offset: Vector::new(0.0, 3.0),
                blur_radius: 10.0,
            },
            snap: false,
        }
    }
}

pub fn danger_button(p: Palette) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let mut bg = p.error_container;
        if status == button::Status::Hovered {
            bg = lighten(bg, if p.is_dark { 0.08 } else { -0.05 });
        }
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: p.on_error_container,
            border: Border {
                color: p.error,
                width: 1.0,
                radius: Radius::FULL.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

pub fn nav_item_button(p: Palette, active: bool) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, rim) = if active {
            (p.primary_container, p.on_primary_container, p.neu_light_rim)
        } else if status == button::Status::Hovered {
            (p.surface_container_high, p.on_surface, Color::TRANSPARENT)
        } else {
            (Color::TRANSPARENT, p.on_surface_variant, Color::TRANSPARENT)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: rim,
                width: if active { 1.0 } else { 0.0 },
                radius: Radius::FULL.into(),
            },
            shadow: if active {
                Shadow {
                    color: p.neu_shadow,
                    offset: Vector::new(0.0, 3.0),
                    blur_radius: 10.0,
                }
            } else {
                Shadow::default()
            },
            snap: false,
        }
    }
}

pub fn chip_button(
    p: Palette,
    selected: bool,
) -> impl Fn(&Theme, button::Status) -> button::Style {
    move |_, status| {
        let (bg, fg, border_color) = if selected {
            (p.secondary_container, p.on_secondary_container, p.secondary)
        } else if status == button::Status::Hovered {
            (p.surface_container_highest, p.on_surface, p.outline_variant)
        } else {
            (p.surface_container_low, p.on_surface_variant, p.outline_variant)
        };
        button::Style {
            background: Some(Background::Color(bg)),
            text_color: fg,
            border: Border {
                color: border_color,
                width: 1.0,
                radius: Radius::FULL.into(),
            },
            shadow: Shadow::default(),
            snap: false,
        }
    }
}

pub fn neu_text_input(p: Palette) -> impl Fn(&Theme, text_input::Status) -> text_input::Style {
    move |_, status| {
        let border_color = match status {
            text_input::Status::Focused { .. } => p.primary,
            text_input::Status::Hovered => p.outline,
            _ => p.neu_inset_rim,
        };
        text_input::Style {
            background: Background::Color(p.surface_container_lowest),
            border: Border {
                color: border_color,
                width: if matches!(status, text_input::Status::Focused { .. }) {
                    1.5
                } else {
                    1.0
                },
                radius: Radius::LG.into(),
            },
            icon: p.on_surface_variant,
            placeholder: p.on_surface_variant,
            value: p.on_surface,
            selection: p.primary_container,
        }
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
