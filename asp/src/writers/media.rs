use super::{WriteError, Writer};
use crate::{ApiVersion, RequestInfo};
use http::HeaderValue;
use http::header::{ACCEPT, CONTENT_TYPE};
use smallvec::SmallVec;
use std::borrow::Cow;

/// Represents an API version writer that writes the value to a media type parameter in the request.
///
/// # Remarks
///
/// The API version is written as a parameter of every media range in the `Accept` headers and the media type in the
/// `Content-Type` header. A media type that already has the parameter is not changed. When a media range has a quality
/// parameter, such as `q=0.5`, the API version parameter is written before it. A request without an `Accept` or
/// `Content-Type` header is not changed.
///
/// Media type parameter names are compared without regard to ASCII case. A custom media type, such as
/// `application/vnd.1.0+json`, is specific to an individual request and must be written by the request itself.
///
/// # Examples
///
/// ```
/// use api_versioning::writers::MediaTypeWriter;
///
/// // writes 'application/json;v=1.0'
/// let writer = MediaTypeWriter::default();
///
/// // writes 'application/json;ver=1.0'
/// let writer = MediaTypeWriter::new("ver");
/// ```
#[derive(Clone, Debug)]
pub struct MediaTypeWriter(Cow<'static, str>);

impl Default for MediaTypeWriter {
    fn default() -> Self {
        Self("v".into())
    }
}

impl MediaTypeWriter {
    /// Initializes a new [MediaTypeWriter].
    ///
    /// # Arguments
    ///
    /// * `name` - the media type parameter to write the API version to
    pub fn new(name: impl Into<Cow<'static, str>>) -> Self {
        Self(name.into())
    }

    /// Appends the API version parameter to a single media type or range, returning `true` if it was changed.
    fn append_to(&self, media_range: &str, version: &str, output: &mut String) -> bool {
        let mut parts = media_range.split(';');
        let media_type = parts.next().unwrap_or_default();
        let mut offset = media_type.len();
        let mut insert_at = None;

        if media_type.trim().is_empty() {
            output.push_str(media_range);
            return false;
        }

        for part in parts {
            let key = part.split_once('=').map_or(part, |(key, _)| key).trim();

            // media type parameter names are case-insensitive
            if key.eq_ignore_ascii_case(&self.0) {
                output.push_str(media_range);
                return false;
            } else if insert_at.is_none() && key.eq_ignore_ascii_case("q") {
                // media type parameters must precede the accept parameters, which start with 'q'
                insert_at = Some(offset);
            }

            offset += part.len() + 1;
        }

        let head = media_range[..insert_at.unwrap_or(media_range.len())].trim_end();

        output.push_str(head);
        output.push(';');
        output.push_str(&self.0);
        output.push('=');
        output.push_str(version);
        output.push_str(&media_range[head.len()..]);
        true
    }

    /// Appends the API version parameter to a HTTP header value, returning the new value if it was changed.
    fn update(&self, value: &HeaderValue, version: &str, list: bool) -> Result<Option<HeaderValue>, WriteError> {
        let Ok(text) = value.to_str() else {
            return Ok(None);
        };
        let mut output = String::with_capacity(text.len() + self.0.len() + version.len() + 2);
        let mut changed = false;

        if list {
            for (index, media_range) in text.split(',').enumerate() {
                if index > 0 {
                    output.push(',');
                }

                changed |= self.append_to(media_range, version, &mut output);
            }
        } else {
            changed = self.append_to(text, version, &mut output);
        }

        Ok(if changed {
            Some(HeaderValue::try_from(output)?)
        } else {
            None
        })
    }
}

impl Writer for MediaTypeWriter {
    fn write(&self, request: &mut dyn RequestInfo, version: &ApiVersion<'_>) -> Result<(), WriteError> {
        let version = version.to_string();
        let headers = request.headers();
        let mut changed = false;
        let mut accept = SmallVec::<[HeaderValue; 1]>::new();
        let content_type = match headers.get(CONTENT_TYPE) {
            Some(value) => self.update(value, &version, false)?,
            _ => None,
        };

        for value in headers.get_all(ACCEPT) {
            match self.update(value, &version, true)? {
                Some(updated) => {
                    changed = true;
                    accept.push(updated);
                }
                _ => accept.push(value.clone()),
            }
        }

        if !changed && content_type.is_none() {
            return Ok(());
        }

        let headers = request.headers_mut().ok_or(WriteError::ReadOnly)?;

        if changed {
            headers.remove(ACCEPT);

            for value in accept {
                headers.append(ACCEPT, value);
            }
        }

        if let Some(value) = content_type {
            headers.insert(CONTENT_TYPE, value);
        }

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
    use http::{HeaderName, Request};
    use rstest::rstest;

    fn new_request(headers: &[(HeaderName, &'static str)]) -> Request<()> {
        let mut request = Request::new(());

        for (name, value) in headers {
            request.headers_mut().append(name, HeaderValue::from_static(value));
        }

        request
    }

    #[rstest]
    #[case(MediaTypeWriter::default(), "application/json", "application/json;v=1.0")]
    #[case(MediaTypeWriter::new("ver"), "application/json", "application/json;ver=1.0")]
    #[case(
        MediaTypeWriter::default(),
        "application/json; charset=utf-8",
        "application/json; charset=utf-8;v=1.0"
    )]
    #[case(MediaTypeWriter::default(), "application/json;q=0.5", "application/json;v=1.0;q=0.5")]
    #[case(
        MediaTypeWriter::default(),
        "application/json ; Q=0.5",
        "application/json;v=1.0 ; Q=0.5"
    )]
    #[case(
        MediaTypeWriter::default(),
        "application/json, text/plain;q=0.5",
        "application/json;v=1.0, text/plain;v=1.0;q=0.5"
    )]
    #[case(
        MediaTypeWriter::default(),
        "application/json , text/plain",
        "application/json;v=1.0 , text/plain;v=1.0"
    )]
    #[case(MediaTypeWriter::default(), "application/json;v=2.0", "application/json;v=2.0")]
    #[case(MediaTypeWriter::default(), "application/json;V=2.0", "application/json;V=2.0")]
    #[case(MediaTypeWriter::new("Ver"), "application/json;vER=2.0", "application/json;vER=2.0")]
    #[case(
        MediaTypeWriter::default(),
        "application/json;v=2.0, text/plain",
        "application/json;v=2.0, text/plain;v=1.0"
    )]
    #[case(
        MediaTypeWriter::default(),
        "application/json;q=0.5;v=2.0",
        "application/json;q=0.5;v=2.0"
    )]
    fn write_should_update_accept(
        #[case] writer: MediaTypeWriter,
        #[case] accept: &'static str,
        #[case] expected: &str,
    ) {
        // arrange
        let mut request = new_request(&[(ACCEPT, accept)]);

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.headers()[ACCEPT], expected);
    }

    #[test]
    fn write_should_update_all_accept_headers() {
        // arrange
        let writer = MediaTypeWriter::default();
        let mut request = new_request(&[(ACCEPT, "application/json;v=2.0"), (ACCEPT, "text/plain")]);

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        let accept: Vec<_> = request.headers().get_all(ACCEPT).iter().collect();
        assert_eq!(accept, ["application/json;v=2.0", "text/plain;v=1.0"]);
    }

    #[rstest]
    #[case("application/json", "application/json;v=1.0")]
    #[case("application/json; charset=utf-8", "application/json; charset=utf-8;v=1.0")]
    #[case("application/json;v=2.0", "application/json;v=2.0")]
    fn write_should_update_content_type(#[case] content_type: &'static str, #[case] expected: &str) {
        // arrange
        let writer = MediaTypeWriter::default();
        let mut request = new_request(&[(CONTENT_TYPE, content_type)]);

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert_eq!(request.headers()[CONTENT_TYPE], expected);
    }

    #[test]
    fn write_should_update_accept_and_content_type() {
        // arrange
        let writer = MediaTypeWriter::default();
        let mut request = new_request(&[(ACCEPT, "application/json"), (CONTENT_TYPE, "application/json")]);

        // act
        writer.write(&mut request, &api_version!(2026-10-25)).unwrap();

        // assert
        assert_eq!(request.headers()[ACCEPT], "application/json;v=2026-10-25");
        assert_eq!(request.headers()[CONTENT_TYPE], "application/json;v=2026-10-25");
    }

    #[test]
    fn write_should_not_add_headers() {
        // arrange
        let writer = MediaTypeWriter::default();
        let mut request = Request::new(());

        // act
        writer.write(&mut request, &api_version!(1.0)).unwrap();

        // assert
        assert!(request.headers().is_empty());
    }
}
