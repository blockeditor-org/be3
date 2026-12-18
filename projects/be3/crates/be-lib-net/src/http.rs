//! Plain HTTP requests to any URL, and why one fails (`Error`). Natively each request takes a
//! connection of its own (http or https, through `HTTPS_PROXY` as a socket does), and the parts
//! a client that keeps its connection reads answers with (`Target`, `read_head`, `read_body`).

use std::fmt;

#[cfg(not(target_arch = "wasm32"))]
mod client;
#[cfg(not(target_arch = "wasm32"))]
pub use client::*;

/// Why a request failed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Error {
    /// The server answered 404.
    NotFound,
    /// The server refused the request with another status that is not 2xx or 5xx (an expired
    /// or wrong signature, a checksum that does not match), and what it said why.
    Refused { status: u16, message: String },
    /// The answer is longer than the limit it was read with.
    TooLarge { limit: usize },
    /// The URL or a header cannot be sent.
    Invalid(String),
    /// The server could not be reached, stopped answering, failed (5xx) or sent something that
    /// is not HTTP; the same request may succeed later.
    Failed(String),
}

impl Error {
    /// The error a request answered `status` with `message` fails with.
    pub fn from_status(status: u16, message: String) -> Self {
        match status {
            404 => Self::NotFound,
            500..=599 => Self::Failed(match message.is_empty() {
                true => format!("the server answered {status}"),
                false => format!("the server answered {status}: {message}"),
            }),
            status => Self::Refused { status, message },
        }
    }
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotFound => write!(formatter, "not found"),
            Self::Refused { status, message } if message.is_empty() => {
                write!(formatter, "the server refused the request ({status})")
            }
            Self::Refused { status, message } => {
                write!(
                    formatter,
                    "the server refused the request ({status}): {message}"
                )
            }
            Self::TooLarge { limit } => {
                write!(formatter, "the answer is longer than {limit} bytes")
            }
            Self::Invalid(reason) | Self::Failed(reason) => write!(formatter, "{reason}"),
        }
    }
}

impl std::error::Error for Error {}

