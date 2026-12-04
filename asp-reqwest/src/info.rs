use crate::metadata;
use api_versioning::policy::{DeprecationPolicy, SunsetPolicy};
use api_versioning::{ApiVersion, ReportHeaders};
use reqwest::{Response, Url};
use std::collections::HashMap;

/// Represents the API versioning information reported by an API.
///
/// # Remarks
///
/// API versioning information is typically retrieved by sending an `OPTIONS` request with
/// [api_info](crate::prelude::ClientExt::api_info), but it can be read from any [Response].
#[derive(Clone, Debug, Default)]
pub struct ApiInfo {
    supported: Vec<ApiVersion<'static>>,
    deprecated: Vec<ApiVersion<'static>>,
    deprecation: Option<DeprecationPolicy>,
    sunset: Option<SunsetPolicy>,
    openapi: HashMap<ApiVersion<'static>, Url>,
}

impl ApiInfo {
    /// Reads the API versioning information from the specified response.
    ///
    /// # Arguments
    ///
    /// * `response` - the [response](Response) to read from
    /// * `headers` - the names of the HTTP [headers](ReportHeaders) that report the API versions
    ///
    /// # Remarks
    ///
    /// Returns [None] if the response does not report any supported or deprecated API versions.
    pub fn read(response: &Response, headers: &ReportHeaders) -> Option<Self> {
        let map = response.headers();
        let supported = metadata::api_versions(map, headers.supported);
        let deprecated = metadata::api_versions(map, headers.deprecated);

        if supported.is_empty() && deprecated.is_empty() {
            return None;
        }

        Some(Self {
            supported,
            deprecated,
            deprecation: metadata::deprecation_policy(map, response.url()),
            sunset: metadata::sunset_policy(map, response.url()),
            openapi: metadata::openapi_links(map, response.url()),
        })
    }

    /// Gets the supported [API versions](ApiVersion), in ascending order.
    #[inline]
    pub fn supported_api_versions(&self) -> &[ApiVersion<'static>] {
        &self.supported
    }

    /// Gets the deprecated [API versions](ApiVersion), in ascending order.
    #[inline]
    pub fn deprecated_api_versions(&self) -> &[ApiVersion<'static>] {
        &self.deprecated
    }

    /// Gets the [deprecation policy](DeprecationPolicy), if any.
    #[inline]
    pub fn deprecation_policy(&self) -> Option<&DeprecationPolicy> {
        self.deprecation.as_ref()
    }

    /// Gets the [sunset policy](SunsetPolicy), if any.
    #[inline]
    pub fn sunset_policy(&self) -> Option<&SunsetPolicy> {
        self.sunset.as_ref()
    }

    /// Gets the URLs of the OpenAPI documents by [API version](ApiVersion).
    ///
    /// # Remarks
    ///
    /// A document without an API version is mapped to the [neutral](ApiVersion::NEUTRAL) API version.
    #[inline]
    pub fn openapi_links(&self) -> &HashMap<ApiVersion<'static>, Url> {
        &self.openapi
    }
}
