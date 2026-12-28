use iced::widget::canvas::{self, Canvas, Frame, Geometry, Path, Stroke};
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
        .height(Length::Fixed(14.0))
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

        // Straight subtle track for remaining portion
        let track = Path::line(Point::new(fill_x.min(w), cy), Point::new(w, cy));
        frame.stroke(
            &track,
            Stroke::default()
                .with_color(self.track_color)
                .with_width(4.0)
                .with_line_cap(canvas::LineCap::Round),
        );

        // Wavy active portion
        if fill_x > 2.0 {
            let amplitude = 3.2_f32;
            let wavelength = 24.0_f32;
            let wave = Path::new(|b| {
                let steps = (fill_x / 2.0).ceil().max(2.0) as u32;
                for i in 0..=steps {
                    let x = (i as f32 / steps as f32) * fill_x;
                    let theta = (x / wavelength) * std::f32::consts::TAU + self.phase;
                    // Smooth taper near the start/end
                    let edge_taper = ((x / 8.0).min(1.0) * ((fill_x - x) / 8.0).min(1.0)).max(0.2);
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
                    .with_width(4.5)
                    .with_line_cap(canvas::LineCap::Round),
            );
        }

        vec![frame.into_geometry()]
    }
}

/// Segmented absence budget meter showing used absences, max limit (25%), and safety buffer marker.
pub struct AbsenceMeter {
    pub used: u32,
    pub max_absences: u32,
    pub safety_buffer: u32,
    pub track_color: Color,
    pub fill_color: Color,
    pub buffer_marker_color: Color,
}

impl AbsenceMeter {
    pub fn view<'a, Message: 'a>(
        used: u32,
        max_absences: u32,
        safety_buffer: u32,
        track_color: Color,
        fill_color: Color,
        buffer_marker_color: Color,
    ) -> Element<'a, Message> {
        Canvas::new(Self {
            used,
            max_absences,
            safety_buffer,
            track_color,
            fill_color,
            buffer_marker_color,
        })
        .width(Length::Fill)
        .height(Length::Fixed(12.0))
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

        // Track
        let track_path = Path::rounded_rectangle(Point::ORIGIN, Size::new(w, h), radius.into());
        frame.fill(&track_path, self.track_color);

        // Filled ratio
        let denom = self.max_absences.max(1) as f32;
        let fill_ratio = (self.used as f32 / denom).clamp(0.0, 1.0);
        let fill_w = (w * fill_ratio).max(if self.used > 0 { h } else { 0.0 });
        if fill_w > 0.0 {
            let fill_path =
                Path::rounded_rectangle(Point::ORIGIN, Size::new(fill_w.min(w), h), radius.into());
            frame.fill(&fill_path, self.fill_color);
        }

        // Safety buffer marker line
        if self.max_absences > self.safety_buffer && self.safety_buffer > 0 {
            let safe_ratio =
                ((self.max_absences - self.safety_buffer) as f32 / denom).clamp(0.05, 0.95);
            let marker_x = w * safe_ratio;
            let marker = Path::line(Point::new(marker_x, 0.0), Point::new(marker_x, h));
            frame.stroke(
                &marker,
                Stroke::default()
                    .with_color(self.buffer_marker_color)
                    .with_width(2.0),
            );
        }

        vec![frame.into_geometry()]
    }
}
