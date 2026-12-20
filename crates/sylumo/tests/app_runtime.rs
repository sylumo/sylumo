//! Application runtime: damage to framebuffer dirty rect, `Ctrl+Shift+D` debug-layout toggle, and the debug panic hook.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use sylumo::WindowOptions;
use sylumo::error::Result;
use sylumo::event::{Event, EventCx, EventResult, KeyCode, Modifiers};
use sylumo::geometry::{Rect, Size};
use sylumo::gfx::Framebuffer;
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::sys::NullPlatform;
use sylumo::sys::platform::{Platform, WindowHandle};
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

type Frames = Rc<RefCell<Vec<(Option<Rect>, u64, (u32, u32))>>>;

struct Scripted {
    inner: NullPlatform,
    script: VecDeque<Vec<(Option<WindowHandle>, Event)>>,
    frames: Frames,
}

impl Platform for Scripted {
    fn create_window(&mut self, o: &WindowOptions) -> Result<WindowHandle> {
        self.inner.create_window(o)
    }
    fn destroy_window(&mut self, w: WindowHandle) {
        self.inner.destroy_window(w)
    }
    fn poll_events(&mut self) -> Vec<Event> {
        Vec::new()
    }
    fn wait_events(&mut self, _t: Option<u64>) -> Vec<Event> {
        Vec::new()
    }
    fn wait_window_events(&mut self, _t: Option<u64>) -> Vec<(Option<WindowHandle>, Event)> {
        self.script
            .pop_front()
            .unwrap_or_else(|| vec![(None, Event::WindowClose)])
    }
    fn set_title(&mut self, w: WindowHandle, t: &str) {
        self.inner.set_title(w, t)
    }
    fn set_size(&mut self, w: WindowHandle, s: Size) {
        self.inner.set_size(w, s)
    }
    fn present(&mut self, w: WindowHandle, fb: &Framebuffer) -> Result<()> {
        self.frames
            .borrow_mut()
            .push((fb.dirty(), fb.pixel_hash(), (fb.width(), fb.height())));
        self.inner.present(w, fb)
    }
    fn request_redraw(&mut self, w: WindowHandle) {
        self.inner.request_redraw(w)
    }
    fn size(&self, w: WindowHandle) -> Size {
        self.inner.size(w)
    }
}

struct Damager {
    inner: Label,
}

impl Widget for Damager {
    fn id(&self) -> WidgetId {
        self.inner.id()
    }
    fn layout(&mut self, cx: &mut LayoutCx<'_>, c: Constraints) -> Size {
        self.inner.layout(cx, c)
    }
    fn paint(&self, cx: &PaintCx<'_>, p: &mut Painter) {
        self.inner.paint(cx, p)
    }
    fn event(&mut self, cx: &mut EventCx<'_>, e: &Event) -> EventResult {
        if let Event::KeyDown {
            key: KeyCode::Char(c),
            modifiers,
            ..
        } = e
            && !modifiers.ctrl
        {
            match c {
                'x' => cx.invalidate_rect(Rect::from_xywh(10.0, 20.0, 30.0, 40.0)),
                'y' => cx.request_redraw(),
                _ => return EventResult::Ignored,
            }
            return EventResult::Handled;
        }
        EventResult::Ignored
    }
    fn bounds(&self) -> Rect {
        self.inner.bounds()
    }
}

fn key(c: char) -> Event {
    Event::KeyDown {
        key: KeyCode::Char(c),
        modifiers: Modifiers::default(),
        repeat: false,
    }
}

fn ctrl_shift_d() -> Event {
    Event::KeyDown {
        key: KeyCode::Char('D'),
        modifiers: Modifiers {
            ctrl: true,
            shift: true,
            ..Default::default()
        },
        repeat: false,
    }
}

fn run(script: Vec<Vec<(Option<WindowHandle>, Event)>>) -> Vec<(Option<Rect>, u64, (u32, u32))> {
    let frames: Frames = Rc::default();
    Application::with_platform(Box::new(Scripted {
        inner: NullPlatform::new(),
        script: script.into(),
        frames: frames.clone(),
    }))
    .debug_layout(false)
    .run(Damager {
        inner: Label::new("damage"),
    })
    .unwrap();

    frames.borrow().clone()
}

#[test]
fn damage_narrows_framebuffer_dirty_rect_but_repaints_everything() {
    let frames = run(vec![
        vec![],
        vec![(None, key('x'))],
        vec![(None, key('y'))],
        vec![(None, key('x')), (None, key('y'))],
    ]);
    assert!(frames.len() >= 4, "{frames:?}");
    let (w, h) = frames[0].2;
    let full = Rect::from_xywh(0.0, 0.0, w as f32, h as f32);
    assert_eq!(frames[0].0, Some(full), "first frame is full");

    let part = frames[1].0.expect("dirty rect present");
    assert!(
        part.width() < w as f32 && part.height() < h as f32,
        "{part:?}"
    );
    assert!(part.left() <= 10.0 && part.right() >= 40.0, "{part:?}");
    assert!(part.top() <= 20.0 && part.bottom() >= 60.0, "{part:?}");
    assert_eq!(frames[0].1, frames[1].1);

    assert_eq!(
        frames[2].0,
        Some(full),
        "plain redraw widens damage to full"
    );
    assert_eq!(
        frames[3].0,
        Some(full),
        "partial + full in one frame is full"
    );
}

#[test]
fn ctrl_shift_d_toggles_debug_layout_overlay() {
    let frames = run(vec![
        vec![],
        vec![(None, ctrl_shift_d())],
        vec![(None, ctrl_shift_d())],
    ]);
    assert!(frames.len() >= 3, "{frames:?}");
    assert_ne!(frames[0].1, frames[1].1, "overlay changes pixels");
    assert_eq!(frames[0].1, frames[2].1, "toggling back restores the frame");
    let (w, h) = frames[1].2;
    assert_eq!(
        frames[1].0,
        Some(Rect::from_xywh(0.0, 0.0, w as f32, h as f32))
    );
}

#[test]
fn debug_panic_hook_keeps_panics_catchable() {
    let _ = run(vec![vec![]]);
    let r = std::panic::catch_unwind(|| panic!("expected test panic"));
    assert!(r.is_err());
    let r = std::panic::catch_unwind(|| panic!("{}", String::from("formatted")));
    assert!(r.is_err());
}
