use crate::Error;
use api_versioning::{RequestInfo, writers::WriteError};
use http::{HeaderMap, Uri};
use reqwest::{Request, Url};

/// Represents an outgoing [reqwest] request that an API version can be written to.
///
/// # Remarks
///
/// A [reqwest] request uses a [Url] rather than a [Uri]. The URL is converted to a URI that can be written to and is
/// only converted back to a URL when the URI was modified. The URL fragment is never sent in a request and is not part
/// of the URI, but it is preserved.
pub(crate) struct OutgoingRequest<'a> {
    request: &'a mut Request,
    uri: Uri,
    modified: bool,
}

impl<'a> OutgoingRequest<'a> {
    pub fn new(request: &'a mut Request) -> Result<Self, Error> {
        let uri = Uri::try_from(request.url().as_str()).map_err(WriteError::from)?;

        Ok(Self {
            request,
            uri,
            modified: false,
        })
    }

    /// Applies any changes to the URI to the underlying request.
    pub fn commit(self) -> Result<(), Error> {
        if self.modified {
            let mut url = Url::parse(&self.uri.to_string())?;
            url.set_fragment(self.request.url().fragment());
            *self.request.url_mut() = url;
        }

        Ok(())
    }
}

impl RequestInfo for OutgoingRequest<'_> {
    fn uri(&self) -> &Uri {
        &self.uri
    }

    fn headers(&self) -> &HeaderMap {
        self.request.headers()
    }

    fn uri_mut(&mut self) -> Option<&mut Uri> {
        self.modified = true;
        Some(&mut self.uri)
    }

    fn headers_mut(&mut self) -> Option<&mut HeaderMap> {
        Some(self.request.headers_mut())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use reqwest::Method;
    use rstest::rstest;

    fn new_request(url: &str) -> Request {
        Request::new(Method::GET, Url::parse(url).unwrap())
    }

    #[rstest]
    #[case("http://localhost/test")]
    #[case("https://user:pass@localhost:8443/v%7Bapi_version%7D/orders?id=42&filter={a}|b")]
    fn new_should_convert_url_to_uri(#[case] url: &str) {
        // arrange
        let mut request = new_request(url);

        // act
        let outgoing = OutgoingRequest::new(&mut request).unwrap();

        // assert
        assert_eq!(outgoing.uri().to_string(), Url::parse(url).unwrap().as_str());
    }

    #[test]
    fn commit_should_update_url_and_preserve_fragment() {
        // arrange
        let mut request = new_request("http://localhost/test#top");
        let mut outgoing = OutgoingRequest::new(&mut request).unwrap();

        *outgoing.uri_mut().unwrap() = Uri::from_static("http://localhost/test?api-version=1.0");

        // act
        outgoing.commit().unwrap();

        // assert
        assert_eq!(request.url().as_str(), "http://localhost/test?api-version=1.0#top");
    }

    #[test]
    fn commit_should_not_update_url_when_uri_is_unmodified() {
        // arrange
        let mut request = new_request("http://localhost/test#top");
        let outgoing = OutgoingRequest::new(&mut request).unwrap();

        // act
        outgoing.commit().unwrap();

        // assert
        assert_eq!(request.url().as_str(), "http://localhost/test#top");
    }
}
