use http::{HeaderMap, Uri};

/// Defines the behavior to access HTTP request information.
///
/// # Remarks
///
/// Request information is read-only by default, which is all that an API version [reader](crate::readers::Reader)
/// requires. A request that can be modified, such as an outgoing request created by a HTTP client, provides mutable
/// access to its URI and headers so that an API version [writer](crate::writers::Writer) can write to it.
pub trait RequestInfo {
    /// Gets the URI of the request.
    fn uri(&self) -> &Uri;

    /// Gets the headers of the request.
    fn headers(&self) -> &HeaderMap;

    /// Gets the value of a named parameter captured by the routing system, if any.
    ///
    /// # Arguments
    ///
    /// * `name` - the name of the route parameter
    ///
    /// # Remarks
    ///
    /// The default implementation does not provide any route parameters. Routing is the responsibility of a web
    /// framework, which is expected to provide the parameters it captured when it matched the request.
    fn route_parameter(&self, _name: &str) -> Option<&str> {
        None
    }

    /// Gets the mutable URI of the request, if the request can be modified.
    ///
    /// # Remarks
    ///
    /// The default implementation returns [None], which indicates the request is read-only.
    fn uri_mut(&mut self) -> Option<&mut Uri> {
        None
    }

    /// Gets the mutable headers of the request, if the request can be modified.
    ///
    /// # Remarks
    ///
    /// The default implementation returns [None], which indicates the request is read-only.
    fn headers_mut(&mut self) -> Option<&mut HeaderMap> {
        None
    }
}

impl<T> RequestInfo for http::Request<T> {
    fn uri(&self) -> &Uri {
        self.uri()
    }

    fn headers(&self) -> &HeaderMap {
        self.headers()
    }

    fn uri_mut(&mut self) -> Option<&mut Uri> {
        Some(self.uri_mut())
    }

    fn headers_mut(&mut self) -> Option<&mut HeaderMap> {
        Some(self.headers_mut())
    }
}
