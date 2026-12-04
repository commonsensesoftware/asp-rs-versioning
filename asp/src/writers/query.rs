use super::{WriteError, Writer, encode, set_path_and_query};
use crate::{ApiVersion, RequestInfo};
use std::borrow::Cow;

/// Represents an API version writer that writes the value to the query string in a URL.
///
/// # Remarks
///
/// The query string parameter is not written if it is already present in the request URL. Query string parameter names
/// are compared without regard to ASCII case.
///
/// # Examples
///
/// ```
/// use api_versioning::writers::QueryStringWriter;
///
/// // writes '?api-version=1.0'
/// let writer = QueryStringWriter::default();
///
/// // writes '?ver=1.0'
/// let writer = QueryStringWriter::new("ver");
/// ```
#[derive(Clone, Debug)]
pub struct QueryStringWriter(Cow<'static, str>);

impl Default for QueryStringWriter {
    fn default() -> Self {
        Self("api-version".into())
    }
}

impl QueryStringWriter {
    /// Initializes a new [QueryStringWriter].
    ///
    /// # Arguments
    ///
    /// * `name` - the query string parameter to write the API version to
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self(name.into())
    }

    fn contains(&self, query: &str) -> bool {
        query.split('&').any(|pair| {
            let key = pair.split_once('=').map_or(pair, |(key, _)| key);
            key.eq_ignore_ascii_case(&self.0)
        })
    }
}

impl Writer for QueryStringWriter {
    fn write(&self, request: &mut dyn RequestInfo, version: &ApiVersion<'_>) -> Result<(), WriteError> {
        if request.uri().query().is_some_and(|query| self.contains(query)) {
            return Ok(());
        }

        let uri = request.uri_mut().ok_or(WriteError::ReadOnly)?;
        let mut path_and_query = String::from(uri.path());

        path_and_query.push('?');

        if let Some(query) = uri.query().filter(|query| !query.is_empty()) {
            path_and_query.push_str(query);

            if !query.ends_with('&') {
                path_and_query.push('&');
            }
        }

        path_and_query.push_str(&encode(&self.0));
        path_and_query.push('=');
        path_and_query.push_str(&encode(&version.to_string()));
        set_path_and_query(uri, path_and_query.into_bytes())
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
        QueryStringWriter::default(),
        "http://localhost/test",
        "http://localhost/test?api-version=1.0"
    )]
    #[case(
        QueryStringWriter::default(),
        "http://localhost/test?",
        "http://localhost/test?api-version=1.0"
    )]
    #[case(
        QueryStringWriter::default(),
        "http://localhost/test?foo=bar",
        "http://localhost/test?foo=bar&api-version=1.0"
    )]
    #[case(
        QueryStringWriter::default(),
        "http://localhost/test?foo=bar&",
        "http://localhost/test?foo=bar&api-version=1.0"
    )]
    #[case(QueryStringWriter::default(), "/test", "/test?api-version=1.0")]
    #[case(
        QueryStringWriter::new("ver"),
        "http://localhost/test",
        "http://localhost/test?ver=1.0"
    )]
    #[case(
        QueryStringWriter::new("ver"),
        "http://localhost/test?api-version=2.0",
        "http://localhost/test?api-version=2.0&ver=1.0"
    )]
    fn write_should_append_query_parameter(
        #[case] writer: QueryStringWriter,
        #[case] uri: &str,
        #[case] expected: &str,
    ) {
        // arrange
        let mut request = Request::get(uri).body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.uri(), expected);
    }

    #[rstest]
    #[case("http://localhost/test?api-version=2.0")]
    #[case("http://localhost/test?foo=bar&API-Version=2.0")]
    #[case("http://localhost/test?api-version")]
    fn write_should_not_replace_existing_query_parameter(#[case] uri: &str) {
        // arrange
        let writer = QueryStringWriter::default();
        let mut request = Request::get(uri).body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.uri(), uri);
    }

    #[test]
    fn write_should_not_match_parameter_with_same_prefix() {
        // arrange
        let writer = QueryStringWriter::new("v");
        let mut request = Request::get("http://localhost/test?version=2.0").body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.uri(), "http://localhost/test?version=2.0&v=1.0");
    }

    #[test]
    fn write_should_encode_query_parameter() {
        // arrange
        let writer = QueryStringWriter::new("api version");
        let mut request = Request::get("http://localhost/test").body(()).unwrap();

        // act
        writer.write(&mut request, &api_version!(1.0-beta)).unwrap();

        // assert
        assert_eq!(request.uri(), "http://localhost/test?api%20version=1.0-beta");
    }
}
