use api_versioning::writers::WriteError;
use thiserror::Error;

/// Represents the possible errors that can occur when an API version is written to a [reqwest] request.
#[derive(Debug, Error)]
pub enum Error {
    /// Indicates the API version could not be written to the request.
    #[error(transparent)]
    Write(#[from] WriteError),

    /// Indicates the URL of the request would be invalid after the API version was written to it.
    #[error(transparent)]
    InvalidUrl(#[from] url::ParseError),
}
