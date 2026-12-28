pub mod icons;

use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

/// M3 Expressive organic wavy progress indicator (Hero "Foco Agora").
pub struct WavyProgress {
    pub progress: f32,
    pub track_color: Color,
    pub fill_color: Color,
    pub phase: f32,
}

impl WavyProgress {
    pub fn view<'a, Message: 'a>(
        progress: f32,
        track_color: Color,
        fill_color: Color,
        phase: f32,
    ) -> Element<'a, Message> {
        Canvas::new(Self {
            progress: progress.clamp(0.0, 1.0),
            track_color,
            fill_color,
            phase,
        })
        .width(Length::Fill)
        .height(Length::Fixed(12.0))
        .into()
    }
}

impl<Message> canvas::Program<Message> for WavyProgress {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let cy = bounds.height * 0.5;
        let w = bounds.width.max(1.0);
        let fill_x = (w * self.progress).clamp(0.0, w);

        // Clean straight track for remaining progress (with M3 gap between active and track)
        let track_start = if fill_x > 2.0 {
            (fill_x + 8.0).min(w)
        } else {
            0.0
        };
        if track_start < w - 1.0 {
            let track = Path::line(Point::new(track_start, cy), Point::new(w, cy));
            frame.stroke(
                &track,
                Stroke::default()
                    .with_color(self.track_color)
                    .with_width(3.5)
                    .with_line_cap(LineCap::Round),
            );
        }

        // Expressive organic wave for completed portion
        if fill_x > 2.0 {
            let amplitude = 2.6_f32;
            let wavelength = 26.0_f32;
            let wave = Path::new(|b| {
                let steps = (fill_x / 2.0).ceil().max(2.0) as u32;
                for i in 0..=steps {
                    let x = (i as f32 / steps as f32) * fill_x;
                    let theta = (x / wavelength) * std::f32::consts::TAU + self.phase;
                    let edge_taper =
                        ((x / 10.0).min(1.0) * ((fill_x - x) / 10.0).min(1.0)).max(0.15);
                    let y = cy + theta.sin() * amplitude * edge_taper;
                    if i == 0 {
                        b.move_to(Point::new(x, y));
                    } else {
                        b.line_to(Point::new(x, y));
                    }
                }
            });
            frame.stroke(
                &wave,
                Stroke::default()
                    .with_color(self.fill_color)
                    .with_width(4.0)
                    .with_line_cap(LineCap::Round),
            );
        }

        vec![frame.into_geometry()]
    }
}

/// Clean absence budget meter with safety buffer notch.
pub struct AbsenceMeter {
    pub used: u32,
    pub max_absences: u32,
    pub safety_buffer: u32,
    pub track_color: Color,
    pub fill_color: Color,
    pub marker_color: Color,
}

impl AbsenceMeter {
    pub fn view<'a, Message: 'a>(
        used: u32,
        max_absences: u32,
        safety_buffer: u32,
        track_color: Color,
        fill_color: Color,
        marker_color: Color,
    ) -> Element<'a, Message> {
        Canvas::new(Self {
            used,
            max_absences,
            safety_buffer,
            track_color,
            fill_color,
            marker_color,
        })
        .width(Length::Fill)
        .height(Length::Fixed(8.0))
        .into()
    }
}

impl<Message> canvas::Program<Message> for AbsenceMeter {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height;
        let radius = h * 0.5;

        let track = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), radius.into());
        frame.fill(&track, self.track_color);

        let denom = self.max_absences.max(1) as f32;
        let ratio = (self.used as f32 / denom).clamp(0.0, 1.0);
        let fill_w = (w * ratio).max(if self.used > 0 { h } else { 0.0 });
        if fill_w > 0.0 {
            let fill =
                Path::rounded_rectangle(Point::ORIGIN, Size::new(fill_w.min(w), h), radius.into());
            frame.fill(&fill, self.fill_color);
        }

        if self.max_absences > self.safety_buffer && self.safety_buffer > 0 {
            let safe_ratio =
                ((self.max_absences - self.safety_buffer) as f32 / denom).clamp(0.05, 0.95);
            let x = w * safe_ratio;
            frame.stroke(
                &Path::line(Point::new(x, -1.0), Point::new(x, h + 1.0)),
                Stroke::default()
                    .with_color(self.marker_color)
                    .with_width(2.0)
                    .with_line_cap(LineCap::Round),
            );
        }

        vec![frame.into_geometry()]
    }
}

/// Thin linear progress bar for project completion.
pub struct LinearProgress {
    pub ratio: f32,
    pub track_color: Color,
    pub fill_color: Color,
}

impl LinearProgress {
    pub fn view<'a, Message: 'a>(
        ratio: f32,
        track_color: Color,
        fill_color: Color,
    ) -> Element<'a, Message> {
        Canvas::new(Self {
            ratio: ratio.clamp(0.0, 1.0),
            track_color,
            fill_color,
        })
        .width(Length::Fill)
        .height(Length::Fixed(6.0))
        .into()
    }
}

impl<Message> canvas::Program<Message> for LinearProgress {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let w = bounds.width.max(1.0);
        let h = bounds.height;
        let r = h * 0.5;

        frame.fill(
            &Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), r.into()),
            self.track_color,
        );
        let fw = w * self.ratio;
        if fw > 1.0 {
            frame.fill(
                &Path::rounded_rectangle(Point::ORIGIN, Size::new(fw.max(h).min(w), h), r.into()),
                self.fill_color,
            );
        }
        vec![frame.into_geometry()]
    }
}

/// Vertical timeline spine dot + connector for the Today schedule view.
pub struct TimelineMarker {
    pub dot_color: Color,
    pub line_color: Color,
    pub is_active: bool,
    pub is_first: bool,
    pub is_last: bool,
}

impl TimelineMarker {
    pub fn view<'a, Message: 'a>(
        dot_color: Color,
        line_color: Color,
        is_active: bool,
        is_first: bool,
        is_last: bool,
    ) -> Element<'a, Message> {
        Canvas::new(Self {
            dot_color,
            line_color,
            is_active,
            is_first,
            is_last,
        })
        .width(Length::Fixed(20.0))
        .height(Length::Fixed(52.0))
        .into()
    }
}

impl<Message> canvas::Program<Message> for TimelineMarker {
    type State = ();

    fn draw(
        &self,
        _state: &Self::State,
        renderer: &Renderer,
        _theme: &Theme,
        bounds: Rectangle,
        _cursor: iced::mouse::Cursor,
    ) -> Vec<Geometry> {
        let mut frame = Frame::new(renderer, bounds.size());
        let cx = bounds.width * 0.5;
        let cy = bounds.height * 0.5;
        let line_stroke = Stroke::default()
            .with_color(self.line_color)
            .with_width(1.6)
            .with_line_cap(LineCap::Round);

        if !self.is_first {
            frame.stroke(
                &Path::line(Point::new(cx, 0.0), Point::new(cx, cy - 7.0)),
                line_stroke,
            );
        }
        if !self.is_last {
            frame.stroke(
                &Path::line(Point::new(cx, cy + 7.0), Point::new(cx, bounds.height)),
                line_stroke,
            );
        }

        if self.is_active {
            frame.fill(
                &Path::circle(Point::new(cx, cy), 8.0),
                Color {
                    a: 0.24,
                    ..self.dot_color
                },
            );
            frame.fill(&Path::circle(Point::new(cx, cy), 4.5), self.dot_color);
        } else {
            frame.fill(&Path::circle(Point::new(cx, cy), 3.6), self.dot_color);
        }

        vec![frame.into_geometry()]
    }
}
