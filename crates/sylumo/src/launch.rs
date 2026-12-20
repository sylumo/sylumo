//! Shared desktop, Android, and iOS entry points for application crates.

use crate::widget::Widget;
use std::ffi::c_void;

/// Opens a desktop window titled with the application package name.
pub fn run_desktop<W, F>(title: &str, root: F) -> crate::Result<()>
where
    W: Widget + 'static,
    F: FnOnce() -> W,
{
    crate::Application::new()?
        .theme(crate::Theme::util_dark())
        .window(crate::WindowOptions::new(title).size(crate::Size::new(640.0, 400.0)))
        .run(root())
}

/// Starts the NativeActivity pump on a worker thread.
///
/// # Safety
///
/// `activity` must be the pointer Android passed to `ANativeActivity_onCreate`.
pub unsafe fn start_android<W, F>(activity: *mut c_void, title: &str, root: F)
where
    W: Widget + 'static,
    F: FnOnce() -> W + Send + 'static,
{
    #[cfg(all(target_os = "android", feature = "android"))]
    {
        unsafe {
            crate::sys::android::on_create(activity as *mut _);
        }
        let title = title.to_string();
        let _ = std::thread::Builder::new()
            .name("sylumo-app".into())
            .spawn(move || {
                let platform = match crate::sys::android::AndroidPlatform::connect() {
                    Ok(platform) => platform,
                    Err(_) => return,
                };
                platform.wait_for_window();
                let finisher = match crate::sys::android::AndroidPlatform::connect() {
                    Ok(platform) => platform,
                    Err(_) => return,
                };
                let _ = crate::Application::with_platform(Box::new(platform))
                    .theme(crate::Theme::util_dark_touch())
                    .window(crate::WindowOptions::mobile(title))
                    .run(root());
                finisher.finish();
            });
        crate::sys::android::keep_jni();
    }
    #[cfg(not(all(target_os = "android", feature = "android")))]
    {
        let _ = activity;
        let _ = title;
        let _ = root();
    }
}

/// Starts UIKit and pumps the retained tree from `CADisplayLink`.
pub fn start_ios<W, F>(root: F)
where
    W: Widget + 'static,
    F: FnOnce() -> W,
{
    #[cfg(all(target_os = "ios", feature = "ios"))]
    {
        crate::sys::run_ios(root());
    }
    #[cfg(not(all(target_os = "ios", feature = "ios")))]
    {
        let _ = root();
    }
}

/// Declares the Android and iOS symbols that load the application library.
#[doc(hidden)]
#[macro_export]
macro_rules! __sylumo_mobile_entry {
    ($mobile:path) => {
        /// NativeActivity entry. Android loads this symbol from the application `.so`.
        #[unsafe(no_mangle)]
        pub unsafe extern "C" fn ANativeActivity_onCreate(
            activity: *mut ::std::ffi::c_void,
            _saved: *mut ::std::ffi::c_void,
            _saved_size: usize,
        ) {
            unsafe {
                $crate::launch::start_android(activity, env!("CARGO_PKG_NAME"), move || $mobile());
            }
        }

        /// iOS entry called from `ios/main.m`.
        #[unsafe(no_mangle)]
        pub extern "C" fn sylumo_main() {
            $crate::launch::start_ios(move || $mobile());
        }
    };
}

/// Starts the same application UI on desktop, Android, and iOS.
///
/// `sylumo::app!(desktop_root, mobile_root)` installs `run`, `ANativeActivity_onCreate`,
/// and `sylumo_main`. Desktop `src/main.rs` calls `run`. Use
/// `sylumo::app!(mobile: mobile_root)` when desktop binaries live in other files.
#[macro_export]
macro_rules! app {
    (mobile: $mobile:path) => {
        $crate::__sylumo_mobile_entry!($mobile);
    };
    ($desktop:path, $mobile:path) => {
        $crate::__sylumo_mobile_entry!($mobile);

        /// Desktop entry used by `src/main.rs`.
        pub fn run() -> $crate::Result<()> {
            $crate::launch::run_desktop(env!("CARGO_PKG_NAME"), $desktop)
        }
    };
}
