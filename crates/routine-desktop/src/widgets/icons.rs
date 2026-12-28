use iced::widget::canvas::{self, Canvas, Frame, Geometry, LineCap, LineJoin, Path, Stroke};
use iced::{Color, Element, Length, Point, Rectangle, Renderer, Size, Theme};

/// Consistent geometric vector icon set inspired by Material Symbols Rounded.
/// Drawn on Canvas at crisp DPI with rounded caps/joins and optional `filled` state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(dead_code)]
pub enum IconKind {
    Today,
    Week,
    Projects,
    Courses,
    Settings,
    Sparkle,
    Menu,
    Send,
    Check,
    Undo,
    Refresh,
    Plus,
    Lock,
    Unlock,
    Upload,
    Sun,
    Moon,
    Close,
    Clock,
    Trash,
    Alert,
    ChevronLeft,
    ChevronRight,
}

pub struct VectorIcon {
    kind: IconKind,
    color: Color,
    filled: bool,
    size: f32,
}

pub fn icon<'a, Message: 'a>(kind: IconKind, size: f32, color: Color) -> Element<'a, Message> {
    icon_styled(kind, size, color, false)
}

pub fn icon_styled<'a, Message: 'a>(
    kind: IconKind,
    size: f32,
    color: Color,
    filled: bool,
) -> Element<'a, Message> {
    Canvas::new(VectorIcon {
        kind,
        color,
        filled,
        size,
    })
    .width(Length::Fixed(size))
    .height(Length::Fixed(size))
    .into()
}

impl<Message> canvas::Program<Message> for VectorIcon {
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
        let s = self.size;
        let p = |x: f32, y: f32| Point::new(x * s / 24.0, y * s / 24.0);
        let stroke_w = (s / 24.0 * if self.filled { 2.2 } else { 1.85 }).max(1.3);
        let stroke = Stroke::default()
            .with_color(self.color)
            .with_width(stroke_w)
            .with_line_cap(LineCap::Round)
            .with_line_join(LineJoin::Round);

        match self.kind {
            IconKind::Today => {
                // Calendar with focused dot
                let body = Path::rounded_rectangle(
                    p(3.5, 5.5),
                    Size::new(17.0 * s / 24.0, 15.0 * s / 24.0),
                    (3.0 * s / 24.0).into(),
                );
                if self.filled {
                    frame.fill(&body, Color { a: 0.22, ..self.color });
                }
                frame.stroke(&body, stroke);
                frame.stroke(&Path::line(p(3.5, 10.0), p(20.5, 10.0)), stroke);
                frame.stroke(&Path::line(p(8.0, 3.0), p(8.0, 6.5)), stroke);
                frame.stroke(&Path::line(p(16.0, 3.0), p(16.0, 6.5)), stroke);
                let dot = Path::circle(p(12.0, 15.2), 2.1 * s / 24.0);
                frame.fill(&dot, self.color);
            }
            IconKind::Week => {
                // 3-column schedule grid
                let outer = Path::rounded_rectangle(
                    p(3.5, 4.5),
                    Size::new(17.0 * s / 24.0, 15.0 * s / 24.0),
                    (3.0 * s / 24.0).into(),
                );
                if self.filled {
                    frame.fill(&outer, Color { a: 0.20, ..self.color });
                }
                frame.stroke(&outer, stroke);
                frame.stroke(&Path::line(p(9.2, 4.5), p(9.2, 19.5)), stroke);
                frame.stroke(&Path::line(p(14.8, 4.5), p(14.8, 19.5)), stroke);
                frame.stroke(&Path::line(p(3.5, 9.5), p(20.5, 9.5)), stroke);
            }
            IconKind::Projects => {
                // Stacked layers / folder cards
                let top = Path::new(|b| {
                    b.move_to(p(12.0, 3.5));
                    b.line_to(p(20.5, 8.2));
                    b.line_to(p(12.0, 12.9));
                    b.line_to(p(3.5, 8.2));
                    b.close();
                });
                if self.filled {
                    frame.fill(&top, Color { a: 0.28, ..self.color });
                }
                frame.stroke(&top, stroke);
                let mid = Path::new(|b| {
                    b.move_to(p(3.5, 12.5));
                    b.line_to(p(12.0, 17.0));
                    b.line_to(p(20.5, 12.5));
                });
                frame.stroke(&mid, stroke);
                let bot = Path::new(|b| {
                    b.move_to(p(3.5, 16.5));
                    b.line_to(p(12.0, 21.0));
                    b.line_to(p(20.5, 16.5));
                });
                frame.stroke(&bot, stroke);
            }
            IconKind::Courses => {
                // Graduation cap
                let diamond = Path::new(|b| {
                    b.move_to(p(12.0, 4.5));
                    b.line_to(p(21.5, 9.5));
                    b.line_to(p(12.0, 14.5));
                    b.line_to(p(2.5, 9.5));
                    b.close();
                });
                if self.filled {
                    frame.fill(&diamond, Color { a: 0.25, ..self.color });
                }
                frame.stroke(&diamond, stroke);
                let base = Path::new(|b| {
                    b.move_to(p(6.5, 12.0));
                    b.line_to(p(6.5, 16.8));
                    b.quadratic_curve_to(p(12.0, 20.5), p(17.5, 16.8));
                    b.line_to(p(17.5, 12.0));
                });
                frame.stroke(&base, stroke);
                frame.stroke(&Path::line(p(21.0, 9.8), p(21.0, 15.5)), stroke);
            }
            IconKind::Settings => {
                // Sliders / tuning controls (cleaner than jagged gear at 18-20px)
                frame.stroke(&Path::line(p(4.0, 7.0), p(20.0, 7.0)), stroke);
                frame.stroke(&Path::line(p(4.0, 12.0), p(20.0, 12.0)), stroke);
                frame.stroke(&Path::line(p(4.0, 17.0), p(20.0, 17.0)), stroke);
                let c1 = Path::circle(p(9.0, 7.0), 2.3 * s / 24.0);
                let c2 = Path::circle(p(15.5, 12.0), 2.3 * s / 24.0);
                let c3 = Path::circle(p(10.0, 17.0), 2.3 * s / 24.0);
                frame.fill(&c1, self.color);
                frame.fill(&c2, self.color);
                frame.fill(&c3, self.color);
            }
            IconKind::Sparkle => {
                // 4-point expressive star
                let star = Path::new(|b| {
                    b.move_to(p(12.0, 2.5));
                    b.quadratic_curve_to(p(12.8, 11.2), p(21.5, 12.0));
                    b.quadratic_curve_to(p(12.8, 12.8), p(12.0, 21.5));
                    b.quadratic_curve_to(p(11.2, 12.8), p(2.5, 12.0));
                    b.quadratic_curve_to(p(11.2, 11.2), p(12.0, 2.5));
                    b.close();
                });
                if self.filled {
                    frame.fill(&star, self.color);
                } else {
                    frame.fill(&star, Color { a: 0.25, ..self.color });
                    frame.stroke(&star, stroke);
                }
            }
            IconKind::Menu => {
                frame.stroke(&Path::line(p(4.0, 7.0), p(20.0, 7.0)), stroke);
                frame.stroke(&Path::line(p(4.0, 12.0), p(20.0, 12.0)), stroke);
                frame.stroke(&Path::line(p(4.0, 17.0), p(15.0, 17.0)), stroke);
            }
            IconKind::Send => {
                // Crisp upward arrow (modern AI composer style)
                frame.stroke(&Path::line(p(12.0, 19.0), p(12.0, 5.5)), stroke);
                let head = Path::new(|b| {
                    b.move_to(p(6.5, 11.0));
                    b.line_to(p(12.0, 5.2));
                    b.line_to(p(17.5, 11.0));
                });
                frame.stroke(&head, stroke);
            }
            IconKind::Check => {
                let tick = Path::new(|b| {
                    b.move_to(p(5.0, 12.5));
                    b.line_to(p(9.8, 17.3));
                    b.line_to(p(19.0, 7.2));
                });
                frame.stroke(&tick, stroke);
            }
            IconKind::Undo => {
                let curve = Path::new(|b| {
                    b.move_to(p(8.5, 8.5));
                    b.line_to(p(14.5, 8.5));
                    b.quadratic_curve_to(p(20.0, 8.5), p(20.0, 14.0));
                    b.quadratic_curve_to(p(20.0, 19.0), p(14.5, 19.0));
                    b.line_to(p(9.0, 19.0));
                });
                frame.stroke(&curve, stroke);
                let head = Path::new(|b| {
                    b.move_to(p(10.5, 5.0));
                    b.line_to(p(6.5, 8.5));
                    b.line_to(p(10.5, 12.0));
                });
                frame.stroke(&head, stroke);
            }
            IconKind::Refresh => {
                let arc = Path::new(|b| {
                    b.move_to(p(19.5, 12.0));
                    b.quadratic_curve_to(p(19.5, 19.5), p(12.0, 19.5));
                    b.quadratic_curve_to(p(4.5, 19.5), p(4.5, 12.0));
                    b.quadratic_curve_to(p(4.5, 4.5), p(12.0, 4.5));
                    b.quadratic_curve_to(p(16.5, 4.5), p(18.5, 7.5));
                });
                frame.stroke(&arc, stroke);
                let head = Path::new(|b| {
                    b.move_to(p(15.2, 7.8));
                    b.line_to(p(19.0, 7.8));
                    b.line_to(p(19.0, 4.0));
                });
                frame.stroke(&head, stroke);
            }
            IconKind::Plus => {
                frame.stroke(&Path::line(p(12.0, 5.0), p(12.0, 19.0)), stroke);
                frame.stroke(&Path::line(p(5.0, 12.0), p(19.0, 12.0)), stroke);
            }
            IconKind::Lock => {
                let body = Path::rounded_rectangle(
                    p(5.5, 11.0),
                    Size::new(13.0 * s / 24.0, 9.5 * s / 24.0),
                    (2.5 * s / 24.0).into(),
                );
                frame.fill(&body, Color { a: 0.24, ..self.color });
                frame.stroke(&body, stroke);
                let shackle = Path::new(|b| {
                    b.move_to(p(8.5, 11.0));
                    b.line_to(p(8.5, 7.8));
                    b.quadratic_curve_to(p(8.5, 4.0), p(12.0, 4.0));
                    b.quadratic_curve_to(p(15.5, 4.0), p(15.5, 7.8));
                    b.line_to(p(15.5, 11.0));
                });
                frame.stroke(&shackle, stroke);
            }
            IconKind::Unlock => {
                let body = Path::rounded_rectangle(
                    p(5.5, 11.0),
                    Size::new(13.0 * s / 24.0, 9.5 * s / 24.0),
                    (2.5 * s / 24.0).into(),
                );
                frame.stroke(&body, stroke);
                let shackle = Path::new(|b| {
                    b.move_to(p(8.5, 11.0));
                    b.line_to(p(8.5, 7.8));
                    b.quadratic_curve_to(p(8.5, 4.0), p(12.0, 4.0));
                    b.quadratic_curve_to(p(15.2, 4.0), p(15.5, 6.8));
                });
                frame.stroke(&shackle, stroke);
            }
            IconKind::Upload => {
                frame.stroke(&Path::line(p(12.0, 15.5), p(12.0, 4.5)), stroke);
                let head = Path::new(|b| {
                    b.move_to(p(7.5, 9.0));
                    b.line_to(p(12.0, 4.5));
                    b.line_to(p(16.5, 9.0));
                });
                frame.stroke(&head, stroke);
                let tray = Path::new(|b| {
                    b.move_to(p(4.5, 15.5));
                    b.line_to(p(4.5, 18.5));
                    b.quadratic_curve_to(p(4.5, 20.0), p(6.0, 20.0));
                    b.line_to(p(18.0, 20.0));
                    b.quadratic_curve_to(p(19.5, 20.0), p(19.5, 18.5));
                    b.line_to(p(19.5, 15.5));
                });
                frame.stroke(&tray, stroke);
            }
            IconKind::Sun => {
                let core = Path::circle(p(12.0, 12.0), 4.2 * s / 24.0);
                frame.stroke(&core, stroke);
                for deg in [0.0f32, 45.0, 90.0, 135.0, 180.0, 225.0, 270.0, 315.0] {
                    let rad = deg.to_radians();
                    let x1 = 12.0 + rad.cos() * 7.2;
                    let y1 = 12.0 + rad.sin() * 7.2;
                    let x2 = 12.0 + rad.cos() * 9.5;
                    let y2 = 12.0 + rad.sin() * 9.5;
                    frame.stroke(&Path::line(p(x1, y1), p(x2, y2)), stroke);
                }
            }
            IconKind::Moon => {
                let crescent = Path::new(|b| {
                    b.move_to(p(18.5, 14.5));
                    b.quadratic_curve_to(p(11.5, 15.0), p(10.0, 8.5));
                    b.quadratic_curve_to(p(9.5, 6.2), p(11.0, 4.0));
                    b.quadratic_curve_to(p(5.2, 5.2), p(5.0, 12.0));
                    b.quadratic_curve_to(p(5.0, 19.2), p(12.2, 19.5));
                    b.quadratic_curve_to(p(16.5, 19.5), p(18.5, 14.5));
                    b.close();
                });
                frame.stroke(&crescent, stroke);
            }
            IconKind::Close => {
                frame.stroke(&Path::line(p(6.5, 6.5), p(17.5, 17.5)), stroke);
                frame.stroke(&Path::line(p(17.5, 6.5), p(6.5, 17.5)), stroke);
            }
            IconKind::Clock => {
                let ring = Path::circle(p(12.0, 12.0), 8.2 * s / 24.0);
                frame.stroke(&ring, stroke);
                let hands = Path::new(|b| {
                    b.move_to(p(12.0, 7.5));
                    b.line_to(p(12.0, 12.2));
                    b.line_to(p(15.5, 14.2));
                });
                frame.stroke(&hands, stroke);
            }
            IconKind::Trash => {
                frame.stroke(&Path::line(p(4.5, 7.0), p(19.5, 7.0)), stroke);
                frame.stroke(&Path::line(p(9.5, 4.2), p(14.5, 4.2)), stroke);
                let bin = Path::new(|b| {
                    b.move_to(p(6.5, 7.0));
                    b.line_to(p(7.5, 19.2));
                    b.quadratic_curve_to(p(7.6, 20.2), p(8.8, 20.2));
                    b.line_to(p(15.2, 20.2));
                    b.quadratic_curve_to(p(16.4, 20.2), p(16.5, 19.2));
                    b.line_to(p(17.5, 7.0));
                });
                frame.stroke(&bin, stroke);
            }
            IconKind::Alert => {
                let ring = Path::circle(p(12.0, 12.0), 8.5 * s / 24.0);
                frame.fill(&ring, Color { a: 0.20, ..self.color });
                frame.stroke(&ring, stroke);
                frame.stroke(&Path::line(p(12.0, 8.0), p(12.0, 12.8)), stroke);
                frame.fill(&Path::circle(p(12.0, 16.0), 1.2 * s / 24.0), self.color);
            }
            IconKind::ChevronLeft => {
                let chev = Path::new(|b| {
                    b.move_to(p(14.5, 6.0));
                    b.line_to(p(8.5, 12.0));
                    b.line_to(p(14.5, 18.0));
                });
                frame.stroke(&chev, stroke);
            }
            IconKind::ChevronRight => {
                let chev = Path::new(|b| {
                    b.move_to(p(9.5, 6.0));
                    b.line_to(p(15.5, 12.0));
                    b.line_to(p(9.5, 18.0));
                });
                frame.stroke(&chev, stroke);
            }
        }

        vec![frame.into_geometry()]
    }
}
