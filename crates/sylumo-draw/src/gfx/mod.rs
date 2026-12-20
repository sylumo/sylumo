mod framebuffer;
pub mod jpeg;
pub mod png;

pub use framebuffer::Framebuffer;
pub use jpeg::{decode_jpeg, is_jpeg};
pub use png::{decode_png, encode_png, is_png};
