//! Multi-window `Application::run_with` on a scripted headless platform.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use sylumo::WindowOptions;
use sylumo::error::Result;
use sylumo::event::{Event, EventCx, EventResult, KeyCode};
use sylumo::geometry::{Rect, Size};
use sylumo::gfx::Framebuffer;
use sylumo::layout::{Constraints, LayoutCx};
use sylumo::paint::{PaintCx, Painter};
use sylumo::prelude::*;
use sylumo::sys::NullPlatform;
use sylumo::sys::platform::{Platform, WindowHandle};
use sylumo::util::WidgetId;
use sylumo::widget::Widget;

type Log = Rc<RefCell<Vec<String>>>;

struct Scripted {
    inner: NullPlatform,
    script: VecDeque<Vec<(Option<WindowHandle>, Event)>>,
    log: Log,
}

impl Platform for Scripted {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        let h = self.inner.create_window(opts)?;
        self.log.borrow_mut().push(format!("create {}", h.0));
        Ok(h)
    }
    fn destroy_window(&mut self, w: WindowHandle) {
        self.log.borrow_mut().push(format!("destroy {}", w.0));
        self.inner.destroy_window(w)
    }
    fn poll_events(&mut self) -> Vec<Event> {
        Vec::new()
    }
    fn wait_events(&mut self, _t: Option<u64>) -> Vec<Event> {
        Vec::new()
    }
    fn wait_window_events(&mut self, _t: Option<u64>) -> Vec<(Option<WindowHandle>, Event)> {
        match self.script.pop_front() {
            Some(batch) => batch,
            None => vec![(None, Event::WindowClose)],
        }
    }
    fn set_title(&mut self, w: WindowHandle, t: &str) {
        self.inner.set_title(w, t)
    }
    fn set_size(&mut self, w: WindowHandle, s: Size) {
        self.inner.set_size(w, s)
    }
    fn present(&mut self, w: WindowHandle, fb: &Framebuffer) -> Result<()> {
        self.log.borrow_mut().push(format!("present {}", w.0));
        self.inner.present(w, fb)
    }
    fn request_redraw(&mut self, w: WindowHandle) {
        self.inner.request_redraw(w)
    }
    fn size(&self, w: WindowHandle) -> Size {
        self.inner.size(w)
    }
}

struct Probe {
    name: &'static str,
    inner: Label,
    log: Log,
}

impl Probe {
    fn new(name: &'static str, log: &Log) -> Self {
        Self {
            name,
            inner: Label::new(name),
            log: log.clone(),
        }
    }
}

impl Widget for Probe {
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
            ..
        } = e
        {
            self.log
                .borrow_mut()
                .push(format!("{} key {}", self.name, c));
            match c {
                'n' => cx.open_window(
                    WindowOptions::new("child").size(Size::new(200.0, 100.0)),
                    Probe::new("child", &self.log),
                ),
                'c' => cx.close_window(),
                'q' => cx.quit_app(),
                _ => {}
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
        modifiers: Default::default(),
        repeat: false,
    }
}

fn app(script: Vec<Vec<(Option<WindowHandle>, Event)>>, log: &Log) -> Application {
    Application::with_platform(Box::new(Scripted {
        inner: NullPlatform::new(),
        script: script.into(),
        log: log.clone(),
    }))
}

#[test]
fn events_route_per_window_and_closing_one_keeps_the_rest() {
    let log: Log = Rc::default();
    let (w1, w2) = (WindowHandle(1), WindowHandle(2));
    let script = vec![
        vec![(Some(w2), key('x'))],
        vec![(Some(w1), key('y'))],
        vec![(Some(w1), Event::WindowClose)],
        vec![(Some(w2), key('z'))],
        vec![(Some(w2), Event::WindowClose)],
    ];
    app(script, &log)
        .run_with(vec![
            (WindowOptions::new("a"), Box::new(Probe::new("a", &log))),
            (WindowOptions::new("b"), Box::new(Probe::new("b", &log))),
        ])
        .unwrap();
    let l = log.borrow();
    let keys: Vec<&String> = l.iter().filter(|s| s.contains("key")).collect();
    assert_eq!(keys, ["b key x", "a key y", "b key z"], "{l:?}");
    assert!(l.contains(&"present 1".to_string()) && l.contains(&"present 2".to_string()));
    let destroys: Vec<&String> = l.iter().filter(|s| s.starts_with("destroy")).collect();
    assert_eq!(destroys, ["destroy 1", "destroy 2"], "{l:?}");
}

#[test]
fn widgets_can_open_and_close_windows() {
    let log: Log = Rc::default();
    let w1 = WindowHandle(1);
    let script = vec![
        vec![(Some(w1), key('n'))],
        vec![(Some(WindowHandle(2)), key('k'))],
        vec![(Some(WindowHandle(2)), key('c'))],
        vec![(Some(w1), key('q'))],
    ];
    app(script, &log)
        .run_with(vec![(
            WindowOptions::new("main"),
            Box::new(Probe::new("main", &log)),
        )])
        .unwrap();
    let l = log.borrow();
    assert!(l.contains(&"create 2".to_string()), "{l:?}");
    assert!(l.contains(&"child key k".to_string()), "{l:?}");
    assert!(l.contains(&"present 2".to_string()), "{l:?}");
    let pos = |s: &str| l.iter().position(|x| x == s).unwrap_or(usize::MAX);
    assert!(
        pos("destroy 2") < pos("destroy 1"),
        "child closed before main: {l:?}"
    );
}

#[test]
fn single_root_run_still_works() {
    let log: Log = Rc::default();
    let script = vec![vec![(None, key('q'))]];
    app(script, &log).run(Probe::new("only", &log)).unwrap();
    assert!(log.borrow().contains(&"only key q".to_string()));
}
