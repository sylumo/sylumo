//! Xdnd (drag-and-drop) target side, protocol version 5.
//!
//! Flow: `XdndEnter` -> many `XdndPosition` (reply `XdndStatus`) -> `XdndLeave` or `XdndDrop` (convert `XdndSelection`, emit [`Event::Drop`], and reply `XdndFinished`).

use super::X11Platform;
use super::ffi::*;
use std::os::raw::{c_int, c_long, c_ulong};
use std::time::Duration;
use sylumo_core::geometry::Point;
use sylumo_ui::event::Event;

/// Data-fetch timeouts (the source is another process).
const ENTER_FETCH_TIMEOUT: Duration = Duration::from_millis(150);
const DROP_FETCH_TIMEOUT: Duration = Duration::from_millis(1500);

/// Payload carried by a drag: `(file paths, text)`.
pub type DragPayload = (Vec<String>, String);

/// State of a drag currently over one of our windows.
pub struct XdndState {
    /// Source window (sends us position / drop messages).
    pub source: Window,
    pub target: Window,
    /// Negotiated protocol version (≤ 5).
    pub version: u32,
    pub types: Vec<Atom>,
    /// Type we will request (`0` = nothing acceptable).
    pub chosen: Atom,
    /// `DragEnter` already sent to the application.
    pub entered: bool,
    /// Last pointer position (window coordinates).
    pub pos: Point,
    /// Payload fetched on enter (when possible).
    pub payload: Option<DragPayload>,
    /// Re-entrancy guard while waiting for a selection conversion.
    pub fetching: bool,
}

/// Picks the best offered type: uri-list > UTF-8 text > plain text > STRING.
pub fn choose_type(
    offered: &[Atom],
    uri_list: Atom,
    utf8_plain: Atom,
    utf8_string: Atom,
    plain: Atom,
) -> Atom {
    for want in [uri_list, utf8_plain, utf8_string, plain, XA_STRING] {
        if want != 0 && offered.contains(&want) {
            return want;
        }
    }
    0
}

/// Decodes `%XX` escape sequences (malformed ones are kept as-is).
pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'%' && i + 2 < b.len() {
            let hex = |c: u8| (c as char).to_digit(16);
            if let (Some(h), Some(l)) = (hex(b[i + 1]), hex(b[i + 2])) {
                out.push((h * 16 + l) as u8);
                i += 3;
                continue;
            }
        }
        out.push(b[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Parses a `text/uri-list` body into local file paths.
///
/// Comment lines (`#...`) are skipped; only `file://` URIs are returned (empty host or `localhost`).
/// Non-file URIs are ignored.
pub fn parse_uri_list(body: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in body.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(rest) = line.strip_prefix("file://") {
            // `file://[host]/path`
            let path_start = rest.find('/').unwrap_or(rest.len());
            let host = &rest[..path_start];
            if !host.is_empty() && host != "localhost" {
                continue;
            }
            let path = &rest[path_start..];
            if !path.is_empty() {
                out.push(percent_decode(path));
            }
        }
    }
    out
}

impl X11Platform {
    /// Dispatches an `Xdnd*` client message.
    pub(super) fn handle_xdnd_message(&mut self, msg: XClientMessageEvent) {
        let a = self.atoms;
        if msg.message_type == a.xdnd_enter {
            self.xdnd_enter(msg);
        } else if msg.message_type == a.xdnd_position {
            self.xdnd_position(msg);
        } else if msg.message_type == a.xdnd_leave {
            self.xdnd_leave(msg);
        } else if msg.message_type == a.xdnd_drop {
            self.xdnd_drop(msg);
        }
    }

    fn xdnd_enter(&mut self, msg: XClientMessageEvent) {
        let a = self.atoms;
        let source = msg.data[0] as Window;
        let flags = msg.data[1] as c_ulong;
        let version = ((flags >> 24) & 0xff) as u32;
        if version > 5 {
            return;
        }
        let mut types: Vec<Atom> = msg.data[2..5]
            .iter()
            .map(|&v| v as Atom)
            .filter(|&t| t != 0)
            .collect();
        if flags & 1 != 0 {
            // More than three types: they live in `XdndTypeList` on the source.
            if let Some((_, 32, bytes)) = self.read_property(source, a.xdnd_type_list, false) {
                let w = std::mem::size_of::<c_ulong>();
                types = bytes
                    .chunks_exact(w)
                    .map(|c| {
                        let mut buf = [0u8; 8];
                        buf[..w].copy_from_slice(c);
                        u64::from_ne_bytes(buf) as Atom
                    })
                    .filter(|&t| t != 0)
                    .collect();
            }
        }
        let chosen = choose_type(
            &types,
            a.text_uri_list,
            a.text_plain_utf8,
            a.utf8_string,
            a.text_plain,
        );
        self.xdnd = Some(XdndState {
            source,
            target: msg.window,
            version: version.min(5),
            types,
            chosen,
            entered: false,
            pos: Point::ZERO,
            payload: None,
            fetching: false,
        });
    }

    fn xdnd_position(&mut self, msg: XClientMessageEvent) {
        let source = msg.data[0] as Window;
        let packed = msg.data[2] as c_ulong;
        let (x_root, y_root) = (
            ((packed >> 16) & 0xffff) as c_int,
            (packed & 0xffff) as c_int,
        );
        let time = msg.data[3] as Time;

        let Some(st) = self.xdnd.as_ref().filter(|s| s.source == source) else {
            return;
        };
        let (target, chosen, version, entered, fetching) =
            (st.target, st.chosen, st.version, st.entered, st.fetching);
        if fetching {
            return; // Nested position while waiting for data; the next one replies.
        }

        // Root -> window coordinates.
        let (mut wx, mut wy): (c_int, c_int) = (0, 0);
        let mut child: Window = 0;
        unsafe {
            XTranslateCoordinates(
                self.display,
                XRootWindow(self.display, self.screen),
                target,
                x_root,
                y_root,
                &mut wx,
                &mut wy,
                &mut child,
            );
        }
        let pos = Point::new(wx as f32 / self.dpi_scale, wy as f32 / self.dpi_scale);

        if !entered {
            let payload = if chosen != 0 {
                self.xdnd_fetch(time_for(version, time), ENTER_FETCH_TIMEOUT)
            } else {
                None
            };
            let (paths, text) = payload.clone().unwrap_or_default();
            if let Some(st) = self.xdnd.as_mut() {
                st.entered = true;
                st.payload = payload;
                st.pos = pos;
            }
            self.push(Event::DragEnter { pos, paths, text });
        } else {
            if let Some(st) = self.xdnd.as_mut() {
                st.pos = pos;
            }
            self.push(Event::DragOver { pos });
        }

        // Read `types` explicitly: without offered atoms we do not accept the drop.
        let accept = chosen != 0
            && self
                .xdnd
                .as_ref()
                .map(|s| !s.types.is_empty())
                .unwrap_or(false);
        let a = self.atoms;
        let action = if accept { a.xdnd_action_copy } else { XNone };
        self.send_dnd_message(
            source,
            a.xdnd_status,
            [
                target as c_long,
                accept as c_long, // bit0 = accept; empty rectangle -> keep sending positions.
                0,
                0,
                action as c_long,
            ],
        );
    }

    fn xdnd_leave(&mut self, msg: XClientMessageEvent) {
        let source = msg.data[0] as Window;
        if self.xdnd.as_ref().is_some_and(|s| s.source == source) {
            let entered = self.xdnd.take().is_some_and(|s| s.entered);
            if entered {
                self.push(Event::DragLeave);
            }
        }
    }

    fn xdnd_drop(&mut self, msg: XClientMessageEvent) {
        let source = msg.data[0] as Window;
        let time = msg.data[2] as Time;
        let Some(st) = self.xdnd.as_ref().filter(|s| s.source == source) else {
            return;
        };
        let (target, chosen, version, pos) = (st.target, st.chosen, st.version, st.pos);
        let cached = st.payload.clone();

        let fetched = if chosen != 0 {
            self.xdnd_fetch(time_for(version, time), DROP_FETCH_TIMEOUT)
        } else {
            None
        };
        let payload = match fetched {
            Some(p) if !(p.0.is_empty() && p.1.is_empty()) => Some(p),
            _ => cached.filter(|p| !(p.0.is_empty() && p.1.is_empty())),
        };
        self.xdnd = None;

        let accepted = payload.is_some();
        if let Some((paths, text)) = payload {
            self.push(Event::Drop { pos, paths, text });
        } else {
            self.push(Event::DragLeave);
        }
        if version >= 2 {
            let a = self.atoms;
            self.send_dnd_message(
                source,
                a.xdnd_finished,
                [
                    target as c_long,
                    accepted as c_long,
                    if accepted {
                        a.xdnd_action_copy as c_long
                    } else {
                        0
                    },
                    0,
                    0,
                ],
            );
        }
    }

    /// Requests the chosen type from the drag source and parses it.
    fn xdnd_fetch(&mut self, time: Time, timeout: Duration) -> Option<DragPayload> {
        let a = self.atoms;
        let (target, chosen) = {
            let st = self.xdnd.as_mut()?;
            if st.chosen == 0 {
                return None;
            }
            st.fetching = true;
            (st.target, st.chosen)
        };
        unsafe {
            XDeleteProperty(self.display, target, a.xdnd_prop);
            XConvertSelection(
                self.display,
                a.xdnd_selection,
                chosen,
                a.xdnd_prop,
                target,
                time,
            );
            XFlush(self.display);
        }
        let ok = self.wait_selection_notify(target, a.xdnd_selection, timeout);
        if let Some(st) = self.xdnd.as_mut() {
            st.fetching = false;
        }
        if !ok {
            return None;
        }
        let (ty, format, bytes) = self.read_property(target, a.xdnd_prop, true)?;
        if format != 8 || ty == a.incr {
            return None;
        }
        let text: String = if chosen == XA_STRING {
            bytes.iter().map(|&b| b as char).collect()
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        };
        if chosen == a.text_uri_list {
            let paths = parse_uri_list(&text);
            // Non-file URIs (for example http links) are delivered as text.
            let text = if paths.is_empty() {
                text
            } else {
                String::new()
            };
            Some((paths, text))
        } else {
            Some((Vec::new(), text.trim_end_matches('\0').to_string()))
        }
    }

    /// Sends a 32-bit `ClientMessage` to `to`.
    fn send_dnd_message(&mut self, to: Window, message_type: Atom, data: [c_long; 5]) {
        let mut ev: XEvent = unsafe { std::mem::zeroed() };
        ev.xclient = XClientMessageEvent {
            type_: ClientMessage,
            serial: 0,
            send_event: 1,
            display: self.display,
            window: to,
            message_type,
            format: 32,
            data,
        };
        unsafe {
            XSendEvent(self.display, to, 0, NoEventMask, &mut ev);
            XFlush(self.display);
        }
    }
}

/// Version-0 sources do not send timestamps.
fn time_for(version: u32, time: Time) -> Time {
    if version == 0 { CurrentTime } else { time }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn uri_list_parsing() {
        let body = "# comment\r\nfile:///home/u/a%20b.txt\r\nfile://localhost/tmp/x\r\nfile://otherhost/nope\r\nhttp://example.com/\r\n\r\nfile:///caf%C3%A9\r\n";
        assert_eq!(
            parse_uri_list(body),
            vec!["/home/u/a b.txt", "/tmp/x", "/café"]
        );
        assert!(parse_uri_list("http://x/y").is_empty());
    }

    #[test]
    fn percent_decoding_edge_cases() {
        assert_eq!(percent_decode("a%2Fb"), "a/b");
        assert_eq!(percent_decode("100%"), "100%");
        assert_eq!(percent_decode("%zz%4"), "%zz%4");
        assert_eq!(percent_decode("%41"), "A");
        assert_eq!(percent_decode(""), "");
    }

    #[test]
    fn type_choice_prefers_uri_list() {
        let (uri, utf8p, utf8s, plain) = (100, 101, 102, 103);
        assert_eq!(choose_type(&[plain, uri], uri, utf8p, utf8s, plain), uri);
        assert_eq!(
            choose_type(&[plain, utf8s], uri, utf8p, utf8s, plain),
            utf8s
        );
        assert_eq!(
            choose_type(&[XA_STRING], uri, utf8p, utf8s, plain),
            XA_STRING
        );
        assert_eq!(choose_type(&[999], uri, utf8p, utf8s, plain), 0);
        assert_eq!(choose_type(&[], uri, utf8p, utf8s, plain), 0);
    }
}
