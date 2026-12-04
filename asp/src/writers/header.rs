use super::{WriteError, Writer};
use crate::{ApiVersion, RequestInfo};
use http::{HeaderName, HeaderValue};
use std::borrow::Cow;

/// Represents an API version writer that writes the value to a HTTP header.
///
/// # Remarks
///
/// The HTTP header is not written if it is already present in the request.
///
/// # Examples
///
/// ```
/// use api_versioning::writers::HeaderWriter;
///
/// // writes 'x-api-version: 1.0'
/// let writer = HeaderWriter::new("x-api-version");
/// ```
#[derive(Clone, Debug)]
pub struct HeaderWriter(Cow<'static, str>);

impl HeaderWriter {
    /// Initializes a new [HeaderWriter].
    ///
    /// # Arguments
    ///
    /// * `name` - the HTTP header name to write the API version to
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self(name.into())
    }
}

impl Writer for HeaderWriter {
    fn write(&self, request: &mut dyn RequestInfo, version: &ApiVersion<'_>) -> Result<(), WriteError> {
        let name = HeaderName::from_bytes(self.0.as_bytes())?;

        if request.headers().contains_key(&name) {
            return Ok(());
        }

        let value = HeaderValue::try_from(version.to_string())?;
        let headers = request.headers_mut().ok_or(WriteError::ReadOnly)?;

        headers.insert(name, value);
        Ok(())
    }

    fn clone(&self) -> Box<dyn Writer> {
        Box::new(Clone::clone(self))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api_version;
    use http::{HeaderMap, Request, Uri};

    struct ReadOnlyRequest(HeaderMap, Uri);

    impl RequestInfo for ReadOnlyRequest {
        fn uri(&self) -> &Uri {
            &self.1
        }

        fn headers(&self) -> &HeaderMap {
            &self.0
        }
    }

    #[test]
    fn write_should_add_header() {
        // arrange
        let writer = HeaderWriter::new("x-api-version");
        let mut request = Request::new(());

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.headers()["x-api-version"], "1.0");
    }

    #[test]
    fn write_should_normalize_header_name() {
        // arrange
        let writer = HeaderWriter::new("X-API-Version");
        let mut request = Request::new(());

        // act
        writer.write(&mut request, &api_version!(2026-10-25)).unwrap();

        // assert
        assert_eq!(request.headers()["x-api-version"], "2026-10-25");
    }

    #[test]
    fn write_should_not_replace_existing_header() {
        // arrange
        let writer = HeaderWriter::new("x-api-version");
        let mut request = Request::builder().header("x-api-version", "2.0").body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(
            request.headers().get_all("x-api-version").iter().collect::<Vec<_>>(),
            ["2.0"]
        );
    }

    #[test]
    fn write_should_fail_for_invalid_header_name() {
        // arrange
        let writer = HeaderWriter::new("api version");
        let mut request = Request::new(());

        // act
        let result = writer.write(&mut request, &api_version!(1.0));

        // assert
        assert!(matches!(result, Err(WriteError::InvalidHeaderName(_))));
    }

    #[test]
    fn write_should_fail_for_read_only_request() {
        // arrange
        let writer = HeaderWriter::new("x-api-version");
        let mut request = ReadOnlyRequest(HeaderMap::new(), Uri::default());

        // act
        let result = writer.write(&mut request, &api_version!(1.0));

        // assert
        assert!(matches!(result, Err(WriteError::ReadOnly)));
    }
}
