//! TextArea / TextInput: caret, selection, IME, wrapping, and drag selection.

use sylumo::app::DispatchOutcome;
use sylumo::event::{Event, KeyCode, Modifiers, MouseButton};
use sylumo::geometry::{Point, Size};
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{DrawCmd, PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::widget::{TextArea, Widget};

struct Harness<W: Widget> {
    w: W,
    focus: Option<sylumo::util::WidgetId>,
    capture: Option<sylumo::util::WidgetId>,
    theme: Theme,
    last: Option<DispatchOutcome>,
}

impl<W: Widget> Harness<W> {
    fn new(mut w: W) -> Self {
        let theme = Theme::util_light();
        let mut lcx = LayoutCx {
            origin: Point::ZERO,
            theme: &theme,
            scale: 1.0,
            safe_insets: sylumo::geometry::Insets::ZERO,
            ime_insets: sylumo::geometry::Insets::ZERO,
        };
        w.layout(&mut lcx, Constraints::loose(Size::new(240.0, 400.0)));
        Self {
            w,
            focus: None,
            capture: None,
            theme,
            last: None,
        }
    }
    fn send(&mut self, e: Event) -> &DispatchOutcome {
        let pos = self.w.bounds().origin;
        let out = Application::dispatch_event_outcome(
            &mut self.w,
            &e,
            &mut self.focus,
            &mut self.capture,
            pos,
        );
        self.last = Some(out);
        self.last.as_ref().unwrap()
    }
    fn click(&mut self, p: Point) {
        self.send(Event::PointerDown {
            pos: p,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
        self.send(Event::PointerUp {
            pos: p,
            button: MouseButton::Left,
            modifiers: Modifiers::default(),
        });
    }
    fn focus(&mut self) {
        let b = self.w.bounds();
        self.click(Point::new(b.left() + 4.0, b.top() + 4.0));
    }
    fn type_str(&mut self, s: &str) {
        for ch in s.chars() {
            if ch == '\n' {
                self.key(KeyCode::Enter, Modifiers::default());
            } else {
                self.send(Event::TextInput { ch });
            }
        }
    }
    fn key(&mut self, key: KeyCode, modifiers: Modifiers) {
        self.send(Event::KeyDown {
            key,
            modifiers,
            repeat: false,
        });
    }
    fn paint(&self) -> Painter {
        let mut p = Painter::new();
        self.w.paint(
            &PaintCx {
                theme: &self.theme,
                focus: self.focus,
                scale: 1.0,
                safe_insets: sylumo::geometry::Insets::ZERO,
                ime_insets: sylumo::geometry::Insets::ZERO,
            },
            &mut p,
        );
        p
    }
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    ctrl: false,
    alt: false,
    meta: false,
};

const CTRL: Modifiers = Modifiers {
    shift: false,
    ctrl: true,
    alt: false,
    meta: false,
};

const NONE: Modifiers = Modifiers {
    shift: false,
    ctrl: false,
    alt: false,
    meta: false,
};

#[test]
fn textarea_caret_selection_and_editing() {
    let mut h = Harness::new(TextArea::new().rows(4));
    h.focus();
    h.type_str("hello\nworld");
    assert_eq!(h.w.text(), "hello\nworld");
    assert_eq!(h.w.caret(), 11);

    h.key(KeyCode::Up, NONE);
    assert_eq!(h.w.caret(), 5);
    h.key(KeyCode::Home, NONE);
    assert_eq!(h.w.caret(), 0);
    h.key(KeyCode::End, NONE);
    assert_eq!(h.w.caret(), 5);

    h.key(KeyCode::Down, SHIFT);
    let (a, z) = h.w.selection().unwrap();
    assert_eq!(a, 5);
    assert!(
        (10..=11).contains(&z),
        "caret lands near the same x on line two, got {z}"
    );
    h.key(KeyCode::End, SHIFT);
    assert_eq!(h.w.selection(), Some((5, 11)));

    let out = h.send(Event::KeyDown {
        key: KeyCode::Char('c'),
        modifiers: CTRL,
        repeat: false,
    });
    assert_eq!(out.clipboard_set.as_deref(), Some("\nworld"));

    h.type_str("!");
    assert_eq!(h.w.text(), "hello!");
    h.key(KeyCode::Char('z'), CTRL);
    assert_eq!(h.w.text(), "hello\nworld");

    h.key(KeyCode::Char('a'), CTRL);
    assert_eq!(h.w.selection(), Some((0, 11)));
    h.key(KeyCode::Backspace, NONE);
    assert_eq!(h.w.text(), "");
}

#[test]
fn textarea_paints_selection_and_caret() {
    let mut h = Harness::new(TextArea::new().with_text("abc def"));
    h.focus();
    let count = |p: &Painter| {
        let fills = p
            .commands()
            .iter()
            .filter(|c| matches!(c, DrawCmd::FillRect { .. }))
            .count();
        let lines = p
            .commands()
            .iter()
            .filter(|c| matches!(c, DrawCmd::Line { .. }))
            .count();
        (fills, lines)
    };
    let (f0, l0) = count(&h.paint());
    assert!(l0 >= 1, "caret line painted when focused");
    h.key(KeyCode::Char('a'), CTRL);
    let (f1, _) = count(&h.paint());
    assert_eq!(f1, f0 + 1, "selection adds one highlight rect");
}

#[test]
fn textarea_ime_preedit_commit_and_position() {
    let mut h = Harness::new(TextArea::new());
    h.focus();
    h.type_str("a");
    h.send(Event::ImePreedit {
        text: "にほ".into(),
    });
    assert_eq!(h.w.text(), "a");
    let p = h.paint();
    let has_preedit_text = p
        .commands()
        .iter()
        .any(|c| matches!(c, DrawCmd::Text { .. }));
    assert!(has_preedit_text);
    let out = h.send(Event::ImePreedit {
        text: "にほん".into(),
    });
    let pos = out.ime_position.expect("IME position published");
    h.send(Event::ImeCommit {
        text: "日本".into(),
    });
    assert_eq!(h.w.text(), "a日本");
    assert_eq!(h.w.caret(), 3);
    let pos2 = h.last.as_ref().unwrap().ime_position.unwrap();
    assert!(pos2.x > 0.0 && pos.y > 0.0);
}

#[test]
fn textarea_soft_wraps_and_scrolls_to_caret() {
    let mut h = Harness::new(TextArea::new().rows(2));
    h.focus();
    for i in 0..6 {
        h.type_str(&format!("line {i}\n"));
    }
    let p = h.paint();
    let texts: Vec<String> = p
        .commands()
        .iter()
        .filter_map(|c| match c {
            DrawCmd::Text { .. } => Some(String::new()),
            _ => None,
        })
        .collect();
    assert!(
        texts.len() <= 3,
        "only ~rows lines painted, got {}",
        texts.len()
    );
    let mut h = Harness::new(TextArea::new().rows(6));
    h.focus();
    h.type_str(&"w".repeat(200));
    let p = h.paint();
    let n = p
        .commands()
        .iter()
        .filter(|c| matches!(c, DrawCmd::Text { .. }))
        .count();
    assert!(n >= 2, "wrapped onto several lines, got {n}");
}

#[test]
fn textarea_mouse_drag_selects() {
    let mut h = Harness::new(TextArea::new().with_text("hello world"));
    let b = h.w.bounds();
    let y = b.top() + 12.0;
    h.send(Event::PointerDown {
        pos: Point::new(b.left() + 7.0, y),
        button: MouseButton::Left,
        modifiers: NONE,
    });
    assert!(h.capture.is_some(), "drag captures the pointer");
    h.send(Event::PointerMove {
        pos: Point::new(b.left() + 80.0, y),
        modifiers: NONE,
    });
    h.send(Event::PointerUp {
        pos: Point::new(b.left() + 80.0, y),
        button: MouseButton::Left,
        modifiers: NONE,
    });
    assert!(h.capture.is_none());
    let (a, z) = h.w.selection().expect("dragged selection");
    assert!(a < z && z <= 11);
}

#[test]
fn textinput_drag_select_and_ime_position() {
    let mut h = Harness::new(TextInput::new().with_text("hello world"));
    let b = h.w.bounds();
    h.send(Event::PointerDown {
        pos: Point::new(b.left() + 8.0, b.top() + 10.0),
        button: MouseButton::Left,
        modifiers: NONE,
    });
    h.send(Event::PointerMove {
        pos: Point::new(b.left() + 60.0, b.top() + 10.0),
        modifiers: NONE,
    });
    let out = h.send(Event::PointerUp {
        pos: Point::new(b.left() + 60.0, b.top() + 10.0),
        button: MouseButton::Left,
        modifiers: NONE,
    });
    assert!(out.ime_position.is_some());
    let (a, z) = h.w.selection().expect("selection");
    assert!(a < z);
    h.send(Event::ImeCommit { text: "!".into() });
    assert_eq!(h.w.selection(), None);
}
