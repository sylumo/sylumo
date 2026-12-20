use std::fmt;

/// `Result` alias for Sylumo operations.
pub type Result<T> = std::result::Result<T, SylumoError>;

#[derive(Debug, Clone)]
pub enum SylumoError {
    Platform(String),
    /// Invalid argument or state.
    Invalid(String),
    /// I/O failure, for example while writing a PPM file.
    Io(String),
}

impl fmt::Display for SylumoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Platform(m) => write!(f, "platform error: {m}"),
            Self::Invalid(m) => write!(f, "invalid: {m}"),
            Self::Io(m) => write!(f, "io error: {m}"),
        }
    }
}

impl std::error::Error for SylumoError {}

impl From<std::io::Error> for SylumoError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e.to_string())
    }
}
