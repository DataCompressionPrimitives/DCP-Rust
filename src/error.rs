use std::fmt;

/// Error type used throughout DCP-Rust.
#[derive(Debug)]
pub enum DcpError {
    InvalidArgument(String),
    IndexOutOfBounds(String),
    InvalidState(String),
    Io(std::io::Error),
}

impl DcpError {
    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }

    pub fn index_out_of_bounds(message: impl Into<String>) -> Self {
        Self::IndexOutOfBounds(message.into())
    }

    pub fn invalid_state(message: impl Into<String>) -> Self {
        Self::InvalidState(message.into())
    }
}

impl fmt::Display for DcpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidArgument(message) => write!(formatter, "invalid argument: {message}"),
            Self::IndexOutOfBounds(message) => write!(formatter, "index out of bounds: {message}"),
            Self::InvalidState(message) => write!(formatter, "invalid state: {message}"),
            Self::Io(error) => write!(formatter, "I/O error: {error}"),
        }
    }
}

impl std::error::Error for DcpError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io(error) => Some(error),
            _ => None,
        }
    }
}

impl From<std::io::Error> for DcpError {
    fn from(error: std::io::Error) -> Self {
        Self::Io(error)
    }
}

/// Result alias used by DCP-Rust.
pub type Result<T> = std::result::Result<T, DcpError>;
