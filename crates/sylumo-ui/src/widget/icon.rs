use crate::event::{Event, EventCx, EventResult, KeyCode, MouseButton};
use crate::paint::{PaintCx, Painter};
use crate::widget::basics::next_id;
use crate::widget::control::focus_ring;
use crate::widget::semantics::{Role, Semantics};
use crate::widget::{Widget, hit};
use sylumo_core::color::Color;
use sylumo_core::geometry::{Point, Rect, Size};
use sylumo_core::style::{ControlSize, Cursor, Theme, Variant};
use sylumo_core::util::WidgetId;
use sylumo_draw::layout::{Constraints, LayoutCx};

/// Named built-in stroke icons.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum IconName {
    #[default]
    None,
    Close,
    Check,
    ChevronDown,
    ChevronUp,
    ChevronLeft,
    ChevronRight,
    Plus,
    Minus,
    Search,
    Menu,
    Home,
    Settings,
    User,
    Mail,
    Bell,
    Star,
    Heart,
    Trash,
    Edit,
    Copy,
    Download,
    Upload,
    File,
    Folder,
    Calendar,
    Clock,
    Info,
    Warning,
    AlertCircle,
    CheckCircle,
    XCircle,
    MoreH,
    MoreV,
    ExternalLink,
    Refresh,
    Eye,
    Lock,
    Filter,
}

/// Draw `name` centered in `bounds` with a stroke of `color`.
pub fn paint_icon(painter: &mut Painter, name: IconName, bounds: Rect, color: Color) {
    if name == IconName::None {
        return;
    }
    let pad = bounds.width().min(bounds.height()) * 0.22;
    let r = bounds.inset(sylumo_core::geometry::Insets::all(pad));
    fn stroke_line(p: &mut Painter, a: Point, b: Point, color: Color) {
        p.line(a, b, color);
    }
    let mid = |a: Point, b: Point| Point::new((a.x + b.x) / 2.0, (a.y + b.y) / 2.0);
    match name {
        IconName::Close => {
            stroke_line(painter, r.top_left(), r.bottom_right(), color);
            stroke_line(painter, r.top_right(), r.bottom_left(), color);
        }
        IconName::Check => {
            stroke_line(
                painter,
                Point::new(r.left(), r.top() + r.height() * 0.55),
                Point::new(r.left() + r.width() * 0.38, r.bottom()),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.38, r.bottom()),
                Point::new(r.right(), r.top() + r.height() * 0.25),
                color,
            );
        }
        IconName::ChevronDown | IconName::ChevronUp => {
            let (a, b, c) = if name == IconName::ChevronDown {
                (
                    Point::new(r.left(), r.top()),
                    Point::new(r.right(), r.top()),
                    Point::new(mid(r.top_left(), r.top_right()).x, r.bottom()),
                )
            } else {
                (
                    Point::new(r.left(), r.bottom()),
                    Point::new(r.right(), r.bottom()),
                    Point::new(mid(r.bottom_left(), r.bottom_right()).x, r.top()),
                )
            };
            stroke_line(painter, a, b, color);
            stroke_line(painter, a, c, color);
            stroke_line(painter, b, c, color);
        }
        IconName::ChevronLeft | IconName::ChevronRight => {
            let (a, b, c) = if name == IconName::ChevronLeft {
                (
                    Point::new(r.right(), r.top()),
                    Point::new(r.right(), r.bottom()),
                    Point::new(r.left(), mid(r.top_right(), r.bottom_right()).y),
                )
            } else {
                (
                    Point::new(r.left(), r.top()),
                    Point::new(r.left(), r.bottom()),
                    Point::new(r.right(), mid(r.top_left(), r.bottom_left()).y),
                )
            };
            stroke_line(painter, a, c, color);
            stroke_line(painter, b, c, color);
        }
        IconName::Plus => {
            let c = mid(r.top_left(), r.bottom_right());
            stroke_line(
                painter,
                Point::new(r.left(), c.y),
                Point::new(r.right(), c.y),
                color,
            );
            stroke_line(
                painter,
                Point::new(c.x, r.top()),
                Point::new(c.x, r.bottom()),
                color,
            );
        }
        IconName::Minus => {
            let c = mid(r.top_left(), r.bottom_right());
            stroke_line(
                painter,
                Point::new(r.left(), c.y),
                Point::new(r.right(), c.y),
                color,
            );
        }
        IconName::Search => {
            let cx = r.left() + r.width() * 0.42;
            let cy = r.top() + r.height() * 0.42;
            let rad = r.width().min(r.height()) * 0.28;
            let segs = 8;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(cx + a0.cos() * rad, cy + a0.sin() * rad),
                    Point::new(cx + a1.cos() * rad, cy + a1.sin() * rad),
                    color,
                );
            }
            stroke_line(
                painter,
                Point::new(cx + rad * 0.7, cy + rad * 0.7),
                Point::new(r.right(), r.bottom()),
                color,
            );
        }
        IconName::Menu => {
            for i in 0..3 {
                let y = r.top() + r.height() * (0.28 + i as f32 * 0.22);
                stroke_line(
                    painter,
                    Point::new(r.left(), y),
                    Point::new(r.right(), y),
                    color,
                );
            }
        }
        IconName::Home => {
            stroke_line(
                painter,
                r.bottom_left(),
                Point::new(r.left() + r.width() / 2.0, r.top()),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top()),
                r.bottom_right(),
                color,
            );
            let door = Rect::from_xywh(
                r.left() + r.width() * 0.38,
                r.top() + r.height() * 0.45,
                r.width() * 0.24,
                r.height() * 0.55,
            );
            painter.stroke_rect(door, color, 1.0);
        }
        IconName::Settings => {
            let c = mid(r.top_left(), r.bottom_right());
            let rad = r.width().min(r.height()) * 0.22;
            for i in 0..6 {
                let a = i as f32 / 6.0 * std::f32::consts::TAU;
                let p0 = Point::new(c.x + a.cos() * rad, c.y + a.sin() * rad);
                let p1 = Point::new(c.x + a.cos() * (rad + 3.0), c.y + a.sin() * (rad + 3.0));
                stroke_line(painter, p0, p1, color);
            }
            let segs = 6;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad * 0.55, c.y + a0.sin() * rad * 0.55),
                    Point::new(c.x + a1.cos() * rad * 0.55, c.y + a1.sin() * rad * 0.55),
                    color,
                );
            }
        }
        IconName::User => {
            let head = Rect::from_xywh(
                r.left() + r.width() * 0.3,
                r.top(),
                r.width() * 0.4,
                r.height() * 0.38,
            );
            painter.stroke_rect(head, color, 1.0);
            stroke_line(
                painter,
                Point::new(r.left(), r.bottom()),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.52),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.52),
                Point::new(r.right(), r.bottom()),
                color,
            );
        }
        IconName::Mail => {
            painter.stroke_rect(r, color, 1.0);
            stroke_line(painter, r.top_left(), r.bottom_right(), color);
            stroke_line(painter, r.top_right(), r.bottom_left(), color);
        }
        IconName::Bell => {
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.2, r.bottom() - r.height() * 0.12),
                Point::new(r.left() + r.width() * 0.35, r.top() + r.height() * 0.2),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.35, r.top() + r.height() * 0.2),
                Point::new(r.right() - r.width() * 0.35, r.top() + r.height() * 0.2),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right() - r.width() * 0.35, r.top() + r.height() * 0.2),
                Point::new(r.right() - r.width() * 0.2, r.bottom() - r.height() * 0.12),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.38, r.bottom() - r.height() * 0.12),
                Point::new(r.right() - r.width() * 0.38, r.bottom() - r.height() * 0.12),
                color,
            );
        }
        IconName::Star => {
            let c = mid(r.top_left(), r.bottom_right());
            for i in 0..5 {
                let a = -std::f32::consts::FRAC_PI_2 + i as f32 * std::f32::consts::TAU / 5.0;
                let a2 =
                    -std::f32::consts::FRAC_PI_2 + (i as f32 + 2.0) * std::f32::consts::TAU / 5.0;
                let rad = r.width().min(r.height()) * 0.45;
                stroke_line(
                    painter,
                    Point::new(c.x + a.cos() * rad, c.y + a.sin() * rad),
                    Point::new(c.x + a2.cos() * rad * 0.4, c.y + a2.sin() * rad * 0.4),
                    color,
                );
            }
        }
        IconName::Heart => {
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.bottom()),
                Point::new(r.left(), r.top() + r.height() * 0.35),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left(), r.top() + r.height() * 0.35),
                Point::new(r.left() + r.width() / 2.0, r.top()),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top()),
                Point::new(r.right(), r.top() + r.height() * 0.35),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right(), r.top() + r.height() * 0.35),
                Point::new(r.left() + r.width() / 2.0, r.bottom()),
                color,
            );
        }
        IconName::Trash => {
            painter.stroke_rect(
                Rect::from_xywh(
                    r.left() + r.width() * 0.12,
                    r.top() + r.height() * 0.22,
                    r.width() * 0.76,
                    r.height() * 0.72,
                ),
                color,
                1.0,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.22, r.top() + r.height() * 0.22),
                Point::new(r.right() - r.width() * 0.22, r.top() + r.height() * 0.22),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.38, r.top()),
                Point::new(r.right() - r.width() * 0.38, r.top()),
                color,
            );
        }
        IconName::Edit => {
            stroke_line(painter, r.bottom_left(), r.top_right(), color);
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.55, r.top()),
                Point::new(r.right(), r.top() + r.height() * 0.18),
                color,
            );
        }
        IconName::Copy => {
            let inner = r.inset(sylumo_core::geometry::Insets::all(r.width() * 0.18));
            painter.stroke_rect(inner, color, 1.0);
            let outer = inner.translate(-inner.width() * 0.22, -inner.height() * 0.22);
            painter.stroke_rect(Rect::new(outer.origin, inner.size), color, 1.0);
        }
        IconName::Download => {
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top()),
                Point::new(r.left() + r.width() / 2.0, r.bottom() - r.height() * 0.25),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.32, r.top() + r.height() * 0.42),
                Point::new(r.left() + r.width() / 2.0, r.bottom() - r.height() * 0.25),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right() - r.width() * 0.32, r.top() + r.height() * 0.42),
                Point::new(r.left() + r.width() / 2.0, r.bottom() - r.height() * 0.25),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left(), r.bottom()),
                Point::new(r.right(), r.bottom()),
                color,
            );
        }
        IconName::Upload => {
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.bottom()),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.25),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.32, r.top() + r.height() * 0.42),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.25),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right() - r.width() * 0.32, r.top() + r.height() * 0.42),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.25),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left(), r.bottom()),
                Point::new(r.right(), r.bottom()),
                color,
            );
        }
        IconName::File => {
            painter.stroke_rect(r, color, 1.0);
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.55, r.top()),
                Point::new(r.right(), r.top() + r.height() * 0.22),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.55, r.top()),
                Point::new(r.left() + r.width() * 0.55, r.top() + r.height() * 0.22),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.55, r.top() + r.height() * 0.22),
                Point::new(r.right(), r.top() + r.height() * 0.22),
                color,
            );
        }
        IconName::Folder => {
            stroke_line(
                painter,
                Point::new(r.left(), r.top() + r.height() * 0.28),
                Point::new(r.left() + r.width() * 0.38, r.top() + r.height() * 0.28),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.38, r.top() + r.height() * 0.28),
                Point::new(r.left() + r.width() * 0.52, r.top()),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.52, r.top()),
                Point::new(r.right(), r.top()),
                color,
            );
            painter.stroke_rect(
                Rect::from_xywh(
                    r.left(),
                    r.top() + r.height() * 0.28,
                    r.width(),
                    r.height() * 0.72,
                ),
                color,
                1.0,
            );
        }
        IconName::Calendar => {
            painter.stroke_rect(r, color, 1.0);
            stroke_line(
                painter,
                Point::new(r.left(), r.top() + r.height() * 0.28),
                Point::new(r.right(), r.top() + r.height() * 0.28),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.28, r.top()),
                Point::new(r.left() + r.width() * 0.28, r.top() + r.height() * 0.18),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right() - r.width() * 0.28, r.top()),
                Point::new(r.right() - r.width() * 0.28, r.top() + r.height() * 0.18),
                color,
            );
        }
        IconName::Clock => {
            let c = mid(r.top_left(), r.bottom_right());
            let rad = r.width().min(r.height()) * 0.42;
            let segs = 12;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                    Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                    color,
                );
            }
            stroke_line(painter, c, Point::new(c.x, c.y - rad * 0.55), color);
            stroke_line(painter, c, Point::new(c.x + rad * 0.45, c.y), color);
        }
        IconName::Info => {
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.22),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.38),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.52),
                Point::new(r.left() + r.width() / 2.0, r.bottom()),
                color,
            );
        }
        IconName::Warning => {
            stroke_line(painter, r.bottom_left(), r.top_right(), color);
            stroke_line(painter, r.bottom_right(), r.top_left(), color);
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.35),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.62),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.72),
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.78),
                color,
            );
        }
        IconName::AlertCircle => {
            let c = mid(r.top_left(), r.bottom_right());
            let rad = r.width().min(r.height()) * 0.42;
            let segs = 12;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                    Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                    color,
                );
            }
            stroke_line(
                painter,
                Point::new(c.x, c.y - rad * 0.35),
                Point::new(c.x, c.y + rad * 0.05),
                color,
            );
            stroke_line(
                painter,
                Point::new(c.x, c.y + rad * 0.25),
                Point::new(c.x, c.y + rad * 0.32),
                color,
            );
        }
        IconName::CheckCircle => {
            let c = mid(r.top_left(), r.bottom_right());
            let rad = r.width().min(r.height()) * 0.42;
            let segs = 12;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                    Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                    color,
                );
            }
            stroke_line(
                painter,
                Point::new(c.x - rad * 0.35, c.y),
                Point::new(c.x - rad * 0.05, c.y + rad * 0.28),
                color,
            );
            stroke_line(
                painter,
                Point::new(c.x - rad * 0.05, c.y + rad * 0.28),
                Point::new(c.x + rad * 0.38, c.y - rad * 0.22),
                color,
            );
        }
        IconName::XCircle => {
            let c = mid(r.top_left(), r.bottom_right());
            let rad = r.width().min(r.height()) * 0.42;
            let segs = 12;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                    Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                    color,
                );
            }
            stroke_line(
                painter,
                Point::new(c.x - rad * 0.32, c.y - rad * 0.32),
                Point::new(c.x + rad * 0.32, c.y + rad * 0.32),
                color,
            );
            stroke_line(
                painter,
                Point::new(c.x + rad * 0.32, c.y - rad * 0.32),
                Point::new(c.x - rad * 0.32, c.y + rad * 0.32),
                color,
            );
        }
        IconName::MoreH => {
            for i in 0..3 {
                let x = r.left() + r.width() * (0.28 + i as f32 * 0.22);
                let y = mid(r.top_left(), r.bottom_left()).y;
                painter.fill_rect(Rect::from_xywh(x - 1.0, y - 1.0, 2.0, 2.0), color);
            }
        }
        IconName::MoreV => {
            for i in 0..3 {
                let y = r.top() + r.height() * (0.28 + i as f32 * 0.22);
                let x = mid(r.top_left(), r.top_right()).x;
                painter.fill_rect(Rect::from_xywh(x - 1.0, y - 1.0, 2.0, 2.0), color);
            }
        }
        IconName::ExternalLink => {
            stroke_line(
                painter,
                Point::new(r.left(), r.bottom()),
                Point::new(r.right() - r.width() * 0.18, r.top() + r.height() * 0.18),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right() - r.width() * 0.42, r.top()),
                Point::new(r.right(), r.top()),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.right(), r.top()),
                Point::new(r.right(), r.top() + r.height() * 0.28),
                color,
            );
            painter.stroke_rect(
                Rect::from_xywh(
                    r.left(),
                    r.top() + r.height() * 0.38,
                    r.width() * 0.62,
                    r.height() * 0.62,
                ),
                color,
                1.0,
            );
        }
        IconName::Refresh => {
            let c = mid(r.top_left(), r.bottom_right());
            let rad = r.width().min(r.height()) * 0.38;
            let segs = 8;
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU * 0.75;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU * 0.75;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                    Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                    color,
                );
            }
            stroke_line(
                painter,
                Point::new(c.x + rad, c.y),
                Point::new(c.x + rad + 4.0, c.y - 4.0),
                color,
            );
        }
        IconName::Eye => {
            stroke_line(
                painter,
                Point::new(r.left(), mid(r.top_left(), r.bottom_left()).y),
                Point::new(r.left() + r.width() * 0.35, r.top() + r.height() * 0.42),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.35, r.top() + r.height() * 0.42),
                Point::new(r.left() + r.width() * 0.65, r.top() + r.height() * 0.42),
                color,
            );
            stroke_line(
                painter,
                Point::new(r.left() + r.width() * 0.65, r.top() + r.height() * 0.42),
                Point::new(r.right(), mid(r.top_right(), r.bottom_right()).y),
                color,
            );
            let segs = 6;
            let c = mid(r.top_left(), r.bottom_right());
            for i in 0..segs {
                let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
                let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * 3.0, c.y + a0.sin() * 2.5),
                    Point::new(c.x + a1.cos() * 3.0, c.y + a1.sin() * 2.5),
                    color,
                );
            }
        }
        IconName::Lock => {
            painter.stroke_rect(
                Rect::from_xywh(
                    r.left() + r.width() * 0.18,
                    r.top() + r.height() * 0.42,
                    r.width() * 0.64,
                    r.height() * 0.58,
                ),
                color,
                1.0,
            );
            let segs = 6;
            let c = Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.42);
            let rad = r.width() * 0.22;
            for i in 0..segs {
                let a0 = std::f32::consts::PI + i as f32 / segs as f32 * std::f32::consts::PI;
                let a1 = std::f32::consts::PI + (i + 1) as f32 / segs as f32 * std::f32::consts::PI;
                stroke_line(
                    painter,
                    Point::new(c.x + a0.cos() * rad, c.y + a0.sin() * rad),
                    Point::new(c.x + a1.cos() * rad, c.y + a1.sin() * rad),
                    color,
                );
            }
        }
        IconName::Filter => {
            stroke_line(painter, r.top_left(), r.bottom_right(), color);
            stroke_line(painter, r.top_right(), r.bottom_left(), color);
            stroke_line(
                painter,
                Point::new(r.left() + r.width() / 2.0, r.top() + r.height() * 0.48),
                Point::new(r.left() + r.width() / 2.0, r.bottom()),
                color,
            );
        }
        IconName::None => {}
    }
}

trait RectExt {
    fn top_left(self) -> Point;
    fn top_right(self) -> Point;
    fn bottom_left(self) -> Point;
    fn bottom_right(self) -> Point;
}

impl RectExt for Rect {
    fn top_left(self) -> Point {
        Point::new(self.left(), self.top())
    }
    fn top_right(self) -> Point {
        Point::new(self.right(), self.top())
    }
    fn bottom_left(self) -> Point {
        Point::new(self.left(), self.bottom())
    }
    fn bottom_right(self) -> Point {
        Point::new(self.right(), self.bottom())
    }
}

pub struct Icon {
    id: WidgetId,
    name: IconName,
    size: f32,
    color: Option<Color>,
    bounds: Rect,
}

impl Icon {
    pub fn new(name: IconName, size: f32) -> Self {
        Self {
            id: next_id(),
            name,
            size,
            color: None,
            bounds: Rect::ZERO,
        }
    }

    pub fn color(mut self, color: Color) -> Self {
        self.color = Some(color);
        self
    }
}

impl Widget for Icon {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, _cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let s = constraints.constrain(Size::new(self.size, self.size));
        self.bounds = Rect::new(_cx.origin, s);
        s
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let color = self.color.unwrap_or(cx.theme.foreground);
        paint_icon(painter, self.name, self.bounds, color);
    }

    fn event(&mut self, _cx: &mut EventCx<'_>, _event: &Event) -> EventResult {
        EventResult::Ignored
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Image, "icon"))
    }
}

/// Square icon-only button.
pub struct IconButton {
    id: WidgetId,
    icon: IconName,
    size: ControlSize,
    variant: Variant,
    bounds: Rect,
    hovered: bool,
    pressed: bool,
    enabled: bool,
    on_click: Option<Box<dyn FnMut(&mut EventCx<'_>)>>,
}

impl IconButton {
    pub fn new(icon: IconName) -> Self {
        Self {
            id: next_id(),
            icon,
            size: ControlSize::Md,
            variant: Variant::Ghost,
            bounds: Rect::ZERO,
            hovered: false,
            pressed: false,
            enabled: true,
            on_click: None,
        }
    }

    pub fn variant(mut self, variant: Variant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ControlSize) -> Self {
        self.size = size;
        self
    }

    pub fn enabled(mut self, enabled: bool) -> Self {
        self.enabled = enabled;
        self
    }

    pub fn on_click(mut self, f: impl FnMut(&mut EventCx<'_>) + 'static) -> Self {
        self.on_click = Some(Box::new(f));
        self
    }
}

impl IconButton {
    fn paint_bg(&self, theme: &Theme) -> Color {
        if !self.enabled {
            return theme.control_disabled;
        }
        match self.variant {
            Variant::Primary => theme.accent,
            Variant::Secondary => theme.control,
            Variant::Ghost => {
                if self.pressed {
                    theme.control_active
                } else if self.hovered {
                    theme.control_hover
                } else {
                    Color::TRANSPARENT
                }
            }
            Variant::Danger => theme.danger,
            Variant::Link => Color::TRANSPARENT,
        }
    }

    fn icon_color(&self, theme: &Theme) -> Color {
        if !self.enabled {
            return theme.fg_muted;
        }
        match self.variant {
            Variant::Primary => theme.accent_fg,
            Variant::Danger => theme.danger_fg,
            Variant::Link => theme.accent,
            _ => theme.foreground,
        }
    }
}

impl Widget for IconButton {
    fn id(&self) -> WidgetId {
        self.id
    }

    fn layout(&mut self, cx: &mut LayoutCx<'_>, constraints: Constraints) -> Size {
        let h = self.size.height_for(cx.theme.density);
        let size = constraints.constrain(Size::new(h, h));
        self.bounds = Rect::new(cx.origin, size);
        size
    }

    fn paint(&self, cx: &PaintCx<'_>, painter: &mut Painter) {
        let theme = cx.theme;
        let bg = self.paint_bg(theme);
        let radius = theme.radius.value;
        if bg.a > 0 {
            painter.fill_rounded_rect(self.bounds, radius, bg);
        }
        if self.variant == Variant::Secondary {
            painter.stroke_rect(self.bounds, theme.border, theme.border_width);
        }
        paint_icon(painter, self.icon, self.bounds, self.icon_color(theme));
        focus_ring(painter, self.bounds, theme, cx.focus == Some(self.id));
    }

    fn event(&mut self, cx: &mut EventCx<'_>, event: &Event) -> EventResult {
        if !self.enabled {
            return EventResult::Ignored;
        }
        cx.register_focusable(self.id);
        match event {
            Event::PointerMove { pos, .. } => {
                let inside = hit(self.bounds, cx, self.id, *pos);
                if inside {
                    cx.cursor = Cursor::Pointer;
                }
                if inside != self.hovered {
                    self.hovered = inside;
                    cx.request_redraw();
                }
                if inside {
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::PointerDown {
                pos,
                button: MouseButton::Left,
                ..
            } if hit(self.bounds, cx, self.id, *pos) => {
                self.pressed = true;
                cx.set_capture(self.id);
                cx.set_focus(self.id);
                cx.request_redraw();
                EventResult::Handled
            }
            Event::PointerUp {
                pos,
                button: MouseButton::Left,
                ..
            } => {
                let was = self.pressed;
                self.pressed = false;
                if cx.capture == Some(self.id) {
                    cx.clear_capture();
                }
                if was && hit(self.bounds, cx, self.id, *pos) {
                    if let Some(cb) = self.on_click.as_mut() {
                        cb(cx);
                    }
                    cx.request_redraw();
                    EventResult::Handled
                } else if was {
                    cx.request_redraw();
                    EventResult::Handled
                } else {
                    EventResult::Ignored
                }
            }
            Event::KeyDown {
                key: KeyCode::Enter | KeyCode::Space,
                ..
            } if cx.is_focused(self.id) => {
                if let Some(cb) = self.on_click.as_mut() {
                    cb(cx);
                }
                EventResult::Handled
            }
            _ => EventResult::Ignored,
        }
    }

    fn bounds(&self) -> Rect {
        self.bounds
    }

    fn semantics(&self) -> Option<Semantics> {
        Some(Semantics::new(Role::Button, "icon-button"))
    }
}
