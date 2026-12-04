use crate::{ApiInfo, metadata};
use api_versioning::policy::{DeprecationPolicy, SunsetPolicy};
use api_versioning::{ApiVersion, ReportHeaders};
use reqwest::{Response, Url};
use std::collections::HashMap;

/// Provides API versioning extension methods for a [Response].
pub trait ResponseExt {
    /// Reads the distinct API versions reported in the named HTTP header, in ascending order.
    ///
    /// # Arguments
    ///
    /// * `name` - the name of the HTTP header to read
    ///
    /// # Remarks
    ///
    /// The HTTP header may be single-valued, multi-valued, or appear multiple times. Values that are not valid API
    /// versions are ignored.
    fn api_versions(&self, name: &str) -> Vec<ApiVersion<'static>>;

    /// Reads the supported API versions, in ascending order.
    ///
    /// # Remarks
    ///
    /// The API versions are read from the `api-supported-versions` HTTP header. Use
    /// [api_versions](Self::api_versions) to read from a different HTTP header.
    fn supported_api_versions(&self) -> Vec<ApiVersion<'static>> {
        self.api_versions(ReportHeaders::default().supported)
    }

    /// Reads the deprecated API versions, in ascending order.
    ///
    /// # Remarks
    ///
    /// The API versions are read from the `api-deprecated-versions` HTTP header. Use
    /// [api_versions](Self::api_versions) to read from a different HTTP header.
    fn deprecated_api_versions(&self) -> Vec<ApiVersion<'static>> {
        self.api_versions(ReportHeaders::default().deprecated)
    }

    /// Reads the [deprecation policy](DeprecationPolicy), if any.
    ///
    /// # Remarks
    ///
    /// The policy date is the earliest date in the `deprecation` HTTP headers as defined by [RFC 9745]. The policy
    /// links are the `link` HTTP headers with the `deprecation` relation type. Relative link targets are resolved against
    /// the URL of the response. Returns [None] if there is neither a date nor a link.
    ///
    /// [RFC 9745]: https://datatracker.ietf.org/doc/html/rfc9745
    fn deprecation_policy(&self) -> Option<DeprecationPolicy>;

    /// Reads the [sunset policy](SunsetPolicy), if any.
    ///
    /// # Remarks
    ///
    /// The policy date is the latest date in the `sunset` HTTP headers as defined by [RFC 8594]. The policy links are the
    /// `link` HTTP headers with the `sunset` relation type. Relative link targets are resolved against the URL of the
    /// response. Returns [None] if there is neither a date nor a link.
    ///
    /// [RFC 8594]: https://datatracker.ietf.org/doc/html/rfc8594
    fn sunset_policy(&self) -> Option<SunsetPolicy>;

    /// Reads the URLs of the OpenAPI documents by [API version](ApiVersion).
    ///
    /// # Remarks
    ///
    /// An OpenAPI document is a `link` HTTP header with the `openapi` or `swagger` relation type. The API version of the
    /// document is the value of the `api-version` link extension. A document without a valid API version is mapped to
    /// the [neutral](ApiVersion::NEUTRAL) API version. Relative URLs are resolved against the URL of the response.
    fn openapi_links(&self) -> HashMap<ApiVersion<'static>, Url>;

    /// Reads all of the [API versioning information](ApiInfo), if any.
    ///
    /// # Remarks
    ///
    /// The API versions are read from the default HTTP headers. Use [ApiInfo::read] to read from different HTTP headers.
    /// Returns [None] if the response does not report any supported or deprecated API versions.
    fn api_info(&self) -> Option<ApiInfo>;
}

impl ResponseExt for Response {
    fn api_versions(&self, name: &str) -> Vec<ApiVersion<'static>> {
        metadata::api_versions(self.headers(), name)
    }

    fn deprecation_policy(&self) -> Option<DeprecationPolicy> {
        metadata::deprecation_policy(self.headers(), self.url())
    }

    fn sunset_policy(&self) -> Option<SunsetPolicy> {
        metadata::sunset_policy(self.headers(), self.url())
    }

    fn openapi_links(&self) -> HashMap<ApiVersion<'static>, Url> {
        metadata::openapi_links(self.headers(), self.url())
    }

    fn api_info(&self) -> Option<ApiInfo> {
        ApiInfo::read(self, &ReportHeaders::default())
    }
}
