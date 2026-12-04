use http::header::{InvalidHeaderName, InvalidHeaderValue};
use http::uri::{InvalidUri, InvalidUriParts};
use thiserror::Error;

/// Represents the possible errors that can occur when an API version is written to a request.
#[derive(Debug, Error)]
pub enum WriteError {
    /// Indicates the request is read-only and cannot be written to.
    #[error("the request is read-only")]
    ReadOnly,

    /// Indicates the name of a HTTP header is invalid.
    #[error(transparent)]
    InvalidHeaderName(#[from] InvalidHeaderName),

    /// Indicates the value of a HTTP header is invalid.
    #[error(transparent)]
    InvalidHeaderValue(#[from] InvalidHeaderValue),

    /// Indicates the URI of the request would be invalid.
    #[error(transparent)]
    InvalidUri(#[from] InvalidUri),

    /// Indicates the parts of the URI of the request would be invalid.
    #[error(transparent)]
    InvalidUriParts(#[from] InvalidUriParts),
}
