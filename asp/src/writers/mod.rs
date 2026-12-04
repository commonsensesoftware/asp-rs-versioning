mod combine;
mod error;
mod header;
mod media;
mod query;
mod url;

pub use combine::CombinedWriter;
pub use error::WriteError;
pub use header::HeaderWriter;
pub use media::MediaTypeWriter;
pub use query::QueryStringWriter;
pub use url::UrlWriter;

use crate::{ApiVersion, RequestInfo};
use http::Uri;
use http::uri::PathAndQuery;
use std::borrow::Cow;
use std::fmt::{Debug, Write};

/// Defines the behavior of an API version writer.
///
/// # Remarks
///
/// A writer is the reciprocal of a [reader](crate::readers::Reader). A reader reads the API version from an incoming
/// request, whereas a writer writes the API version to an outgoing request, such as the requests sent by a HTTP client.
/// A writer should not replace an API version that has already been written to the request so that the API version of
/// an individual request can be specified explicitly.
pub trait Writer: Debug + Send + Sync {
    /// Writes the API version to the given request.
    ///
    /// # Arguments
    ///
    /// * `request` - the [request](RequestInfo) to write the API version to
    /// * `version` - the [API version](ApiVersion) to write
    ///
    /// # Errors
    ///
    /// Returns an error if the request is read-only or the API version cannot be written to the request.
    fn write(&self, request: &mut dyn RequestInfo, version: &ApiVersion<'_>) -> Result<(), WriteError>;

    /// Clones the current writer.
    fn clone(&self) -> Box<dyn Writer>;
}

impl Clone for Box<dyn Writer> {
    fn clone(&self) -> Self {
        (**self).clone()
    }
}

/// Percent-encodes all characters in the text, except the unreserved characters defined by
/// [RFC 3986](https://www.rfc-editor.org/rfc/rfc3986#section-2.3).
fn encode(text: &str) -> Cow<'_, str> {
    #[inline]
    fn unreserved(byte: u8) -> bool {
        byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'.' | b'_' | b'~')
    }

    if text.bytes().all(unreserved) {
        return Cow::Borrowed(text);
    }

    let mut encoded = String::with_capacity(text.len() * 3);

    for byte in text.bytes() {
        if unreserved(byte) {
            encoded.push(byte as char);
        } else {
            // writing to a string never fails
            let _ = write!(encoded, "%{byte:02X}");
        }
    }

    Cow::Owned(encoded)
}

/// Replaces the path and query of the URI.
fn set_path_and_query(uri: &mut Uri, path_and_query: Vec<u8>) -> Result<(), WriteError> {
    let mut parts = uri.clone().into_parts();
    parts.path_and_query = Some(PathAndQuery::try_from(path_and_query)?);
    *uri = Uri::from_parts(parts)?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{api_version, prelude::*};
    use http::Request;
    use rstest::rstest;

    #[rstest]
    #[case("1.0", "1.0")]
    #[case("2026-10-25", "2026-10-25")]
    #[case("1.0-beta", "1.0-beta")]
    #[case("1.0 beta", "1.0%20beta")]
    #[case("a/b?c", "a%2Fb%3Fc")]
    #[case("é", "%C3%A9")]
    fn encode_should_escape_reserved_characters(#[case] text: &str, #[case] expected: &str) {
        // arrange

        // act
        let encoded = encode(text);

        // assert
        assert_eq!(encoded, expected);
    }

    #[test]
    fn combine_should_write_with_all_writers() {
        // arrange
        let writer = QueryStringWriter::default().combine(HeaderWriter::new("x-api-version"));
        let mut request = Request::get("http://localhost/test").body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.uri(), "http://localhost/test?api-version=1.0");
        assert_eq!(request.headers()["x-api-version"], "1.0");
    }

    #[test]
    fn combine_should_append_writer_to_combined_writer() {
        // arrange
        let writer = QueryStringWriter::default()
            .combine(HeaderWriter::new("x-api-version"))
            .combine(MediaTypeWriter::default());
        let mut request = Request::get("http://localhost/test")
            .header("accept", "application/json")
            .body(())
            .unwrap();

        // act
        writer.write(&mut request, &api_version!(2.0)).unwrap();

        // assert
        assert_eq!(request.uri(), "http://localhost/test?api-version=2.0");
        assert_eq!(request.headers()["x-api-version"], "2.0");
        assert_eq!(request.headers()["accept"], "application/json;v=2.0");
    }
}
