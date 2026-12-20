# How to add a platform backend

1. Add a workspace crate such as `crates/sylumo-my-os` implementing `Platform`. Gate OS-only code with `#![cfg(...)]` so `cargo test --workspace` still builds on Linux.
2. Convert OS input to `Event` (`Pointer*`, `Key*`, `Window*`, and on phones `Touch*` / `Back` / `AppLifecycle` / `InsetsChanged` / `Orientation`). The primary finger should also emit `Pointer*` with `MouseButton::Left` so existing widgets keep working.
3. `present`: upload `Framebuffer::pixels()` (RGBA8) to the native surface. Honor `Framebuffer::dirty()` when the surface can blit a sub-rectangle. Prefer `physical_framebuffer() == true` and a real `scale()`.
4. Re-export the backend from the facade `crates/sylumo/src/sys/mod.rs` and add a Cargo feature. Mobile features need `--no-default-features` because Cargo defaults are not target-specific.
5. Never pull in winit/wgpu - prefer raw FFI like X11.
6. Mobile hosts own the process. Drive frames with `Application::pump` (`CADisplayLink` on iOS). `sylumo::app!` starts `Application::run` on a worker thread after `ANativeActivity_onCreate`, because widgets use `Rc`. Do not call blocking `run` from UIKit `main`. iOS `wait_events` must not sleep.
7. Phone backends should implement `safe_insets`, `ime_insets`, `show_soft_keyboard` / `hide_soft_keyboard`, `open_url`, `prefers_reduced_motion`, `open_folder_dialog`, `a11y_dump_path`, and `publish_a11y_label`. `publish_a11y_label` runs after the JSON dump is written, so the backend can rebuild TalkBack or VoiceOver nodes from that file. File pickers that finish later call `note_file_widget` and then push `Event::FileDialog`.

Minimal skeleton:

```rust
impl Platform for MyPlatform {
    fn create_window(&mut self, opts: &WindowOptions) -> Result<WindowHandle> {
        todo!()
    }

    fn destroy_window(&mut self, window: WindowHandle) {
        todo!()
    }

    fn poll_events(&mut self) -> Vec<Event> {
        todo!()
    }

    fn wait_events(&mut self, timeout_ms: Option<u64>) -> Vec<Event> {
        todo!()
    }

    fn set_title(&mut self, window: WindowHandle, title: &str) {
        todo!()
    }

    fn set_size(&mut self, window: WindowHandle, size: Size) {
        todo!()
    }

    fn present(&mut self, window: WindowHandle, fb: &Framebuffer) -> Result<()> {
        todo!()
    }

    fn request_redraw(&mut self, window: WindowHandle) {
        todo!()
    }

    fn size(&self, window: WindowHandle) -> Size {
        todo!()
    }

    fn scale(&self, _window: WindowHandle) -> Scale {
        Scale::new(1.0)
    }

    fn physical_framebuffer(&self) -> bool {
        true
    }
}
```
