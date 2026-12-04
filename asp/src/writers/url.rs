use super::{WriteError, Writer, encode, set_path_and_query};
use crate::{ApiVersion, RequestInfo};
use std::borrow::Cow;

/// Represents an API version writer that writes the value to the path of the request URL.
///
/// # Remarks
///
/// The request URL contains a token, which is a placeholder that is substituted with the API version before the
/// request is sent. The default token is `{api_version}`, which mirrors the route template matched by a
/// [UrlReader](crate::readers::UrlReader) with its default parameter name. Every occurrence of the token in the path is
/// substituted, whether it appears literally or percent-encoded, such as `%7Bapi_version%7D`. Tokens are matched
/// with regard to case. A request URL without the token is not changed, which also means the API version is never
/// replaced once it has been written.
///
/// The API version is written in its alternate form, which omits a minor version of 0 so that `1.0` is written as `1`
/// and `1.1` is written as `1.1`. A [custom format](crate::CustomFormat) defines its own alternate form.
///
/// # Examples
///
/// ```
/// use api_versioning::writers::UrlWriter;
///
/// // writes '/v1/orders' for the URL '/v{api_version}/orders' and API version 1.0
/// let writer = UrlWriter::default();
///
/// // writes '/v1/orders' for the URL '/v{ver}/orders' and API version 1.0
/// let writer = UrlWriter::new("{ver}");
/// ```
#[derive(Clone, Debug)]
pub struct UrlWriter(Cow<'static, str>);

impl Default for UrlWriter {
    fn default() -> Self {
        Self("{api_version}".into())
    }
}

impl UrlWriter {
    /// Initializes a new [UrlWriter].
    ///
    /// # Arguments
    ///
    /// * `token` - the placeholder token in the request URL that is substituted with the API version
    ///
    /// # Remarks
    ///
    /// An empty token never matches.
    pub fn new(token: impl Into<Cow<'static, str>>) -> Self {
        Self(token.into())
    }

    /// Substitutes the token in the path with the value, returning the new path if the token was found.
    fn substitute(&self, path: &str, value: &str) -> Option<Vec<u8>> {
        let path = path.as_bytes();
        let token = self.0.as_bytes();
        let mut output = Vec::new();
        let mut start = 0;
        let mut index = 0;

        if token.is_empty() {
            return None;
        }

        while index < path.len() {
            match matches(path, index, token) {
                Some(len) => {
                    output.extend_from_slice(&path[start..index]);
                    output.extend_from_slice(value.as_bytes());
                    index += len;
                    start = index;
                }
                _ => index += 1,
            }
        }

        if start == 0 {
            None
        } else {
            output.extend_from_slice(&path[start..]);
            Some(output)
        }
    }
}

/// Decodes a percent-encoded byte from two hexadecimal digits.
fn decode(hex: &[u8]) -> Option<u8> {
    let text = str::from_utf8(hex).ok()?;
    u8::from_str_radix(text, 16).ok()
}

/// Matches the token at the index of the path, returning the number of bytes matched in the path.
fn matches(path: &[u8], mut index: usize, token: &[u8]) -> Option<usize> {
    let start = index;

    for &expected in token {
        let actual = match *path.get(index)? {
            b'%' if let Some(byte) = path.get(index + 1..index + 3).and_then(decode) => {
                index += 3;
                byte
            }
            byte => {
                index += 1;
                byte
            }
        };

        if actual != expected {
            return None;
        }
    }

    Some(index - start)
}

impl Writer for UrlWriter {
    fn write(&self, request: &mut dyn RequestInfo, version: &ApiVersion<'_>) -> Result<(), WriteError> {
        // the alternate form omits a minor version of 0, such as 1 rather than 1.0, which is how the API version
        // usually appears in a URL
        let version = format!("{version:#}");
        let Some(mut path_and_query) = self.substitute(request.uri().path(), &encode(&version)) else {
            return Ok(());
        };
        let uri = request.uri_mut().ok_or(WriteError::ReadOnly)?;

        if let Some(query) = uri.query() {
            path_and_query.push(b'?');
            path_and_query.extend_from_slice(query.as_bytes());
        }

        set_path_and_query(uri, path_and_query)
    }

    fn clone(&self) -> Box<dyn Writer> {
        Box::new(Clone::clone(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_version;
    use http::Request;
    use rstest::rstest;

    #[rstest]
    #[case(
        UrlWriter::default(),
        "http://localhost/v%7Bapi_version%7D/orders",
        "http://localhost/v1/orders"
    )]
    #[case(
        UrlWriter::default(),
        "http://localhost/v%7bapi_version%7d/orders",
        "http://localhost/v1/orders"
    )]
    #[case(UrlWriter::default(), "/v%7Bapi_version%7D/orders?id=42", "/v1/orders?id=42")]
    #[case(UrlWriter::default(), "/%7Bapi_version%7D", "/1")]
    #[case(UrlWriter::default(), "/v%7Bapi_version%7D/x/v%7Bapi_version%7D", "/v1/x/v1")]
    #[case(UrlWriter::default(), "/v%7BAPI_VERSION%7D/orders", "/v%7BAPI_VERSION%7D/orders")]
    #[case(UrlWriter::default(), "/v2.0/orders", "/v2.0/orders")]
    #[case(UrlWriter::new("{ver}"), "/v%7Bver%7D/orders", "/v1/orders")]
    #[case(UrlWriter::new(":version"), "/v:version/orders", "/v1/orders")]
    #[case(UrlWriter::new("%version%"), "/v%version%/orders", "/v1/orders")]
    #[case(UrlWriter::new("%version%"), "/v%25version%25/orders", "/v1/orders")]
    #[case(UrlWriter::new(""), "/v/orders", "/v/orders")]
    fn write_should_substitute_token(#[case] writer: UrlWriter, #[case] uri: &str, #[case] expected: &str) {
        // arrange
        let mut request = Request::get(uri).body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.uri(), expected);
    }

    #[rstest]
    #[case(api_version!(1.0), "/v1/orders")]
    #[case(api_version!(1.1), "/v1.1/orders")]
    #[case(api_version!(2), "/v2/orders")]
    #[case(api_version!(0.9), "/v0.9/orders")]
    #[case(api_version!(1.0-beta), "/v1-beta/orders")]
    #[case(api_version!(2026-10-25), "/v2026-10-25/orders")]
    fn write_should_substitute_alternate_form(#[case] version: ApiVersion<'static>, #[case] expected: &str) {
        // arrange
        let writer = UrlWriter::default();
        let mut request = Request::get("/v%7Bapi_version%7D/orders").body(()).unwrap();

        // act
        writer.write(&mut request, &version).unwrap();

        // assert
        assert_eq!(request.uri(), expected);
    }

    #[test]
    fn write_should_encode_api_version() {
        // arrange
        let writer = UrlWriter::default();
        let mut request = Request::get("/v%7Bapi_version%7D/orders").body(()).unwrap();
        let version = ApiVersion::numeric(1, 0, 0, Some("a b".into()));

        // act
        writer.write(&mut request, &version).unwrap();

        // assert
        assert_eq!(request.uri(), "/v1-a%20b/orders");
    }
}
