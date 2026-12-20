//! Platform backends.
//!
//! Windowing and present live in the backend crates. This module re-exports them
//! and selects the default platform for the current target.

pub use sylumo_platform::platform;
pub use sylumo_platform::{NullPlatform, Platform, WindowHandle};

#[cfg(target_os = "linux")]
pub use sylumo_platform::desktop;

#[cfg(all(target_os = "linux", feature = "x11"))]
pub use sylumo_x11 as x11;

#[cfg(feature = "wayland")]
pub use sylumo_wayland as wayland;

#[cfg(all(target_os = "windows", feature = "win32"))]
pub use sylumo_win32 as win32;

#[cfg(all(target_os = "macos", feature = "macos"))]
pub use sylumo_macos as macos;

#[cfg(all(target_os = "android", feature = "android"))]
pub use sylumo_android as android;

#[cfg(all(target_os = "ios", feature = "ios"))]
pub use sylumo_ios as ios;

/// Creates the default platform for this target.
pub fn default_platform() -> crate::error::Result<Box<dyn Platform>> {
    #[cfg(all(target_os = "linux", feature = "wayland"))]
    {
        if let Ok(wl) = wayland::WaylandPlatform::connect() {
            return Ok(Box::new(wl));
        }
    }
    #[cfg(all(target_os = "linux", feature = "x11"))]
    {
        return Ok(Box::new(x11::X11Platform::connect()?));
    }
    #[cfg(all(target_os = "windows", feature = "win32"))]
    {
        return Ok(Box::new(win32::Win32Platform::new()?));
    }
    #[cfg(all(target_os = "macos", feature = "macos"))]
    {
        return Ok(Box::new(macos::MacosPlatform::new()?));
    }
    #[cfg(all(target_os = "android", feature = "android"))]
    {
        return Ok(Box::new(android::AndroidPlatform::connect()?));
    }
    #[cfg(all(target_os = "ios", feature = "ios"))]
    {
        return Ok(Box::new(ios::IosPlatform::connect()?));
    }
    #[allow(unreachable_code)]
    Ok(Box::new(NullPlatform::new()))
}

/// Starts UIKit and pumps the retained tree from `CADisplayLink`.
///
/// Call this from the iOS application entry. The function does not return.
#[cfg(all(target_os = "ios", feature = "ios"))]
pub fn run_ios(root: impl crate::widget::Widget + 'static) {
    use std::cell::RefCell;
    thread_local! {
        static APP: RefCell<Option<crate::Application>> = const { RefCell::new(None) };
        static ROOT: RefCell<Option<crate::widget::BoxedWidget>> = const { RefCell::new(None) };
    }

    fn launch() {
        let root = ROOT.with(|slot| slot.borrow_mut().take());
        let Some(root) = root else {
            return;
        };
        let platform = match ios::IosPlatform::connect() {
            Ok(p) => p,
            Err(_) => return,
        };
        let mut app = crate::Application::with_platform(Box::new(platform))
            .theme(crate::Theme::util_dark_touch())
            .window(crate::WindowOptions::mobile("sylumo"))
            .vsync(false);
        let opts = crate::WindowOptions::mobile("sylumo");
        if app.start_with(vec![(opts, root)]).is_ok() {
            APP.with(|slot| *slot.borrow_mut() = Some(app));
        }
    }

    fn frame() {
        APP.with(|slot| {
            if let Some(app) = slot.borrow_mut().as_mut() {
                let _ = app.pump();
            }
        });
    }

    ROOT.with(|slot| *slot.borrow_mut() = Some(Box::new(root)));
    ios::set_launch_hook(launch);
    ios::set_frame_hook(frame);
    ios::run_uikit();
}
