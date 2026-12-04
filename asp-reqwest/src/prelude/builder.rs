use crate::ApiVersionMiddleware;
use api_versioning::ApiVersion;
use reqwest_middleware::ClientBuilder;

/// Provides API versioning extension methods for a [ClientBuilder].
pub trait ClientBuilderExt: Sized {
    /// Adds the [ApiVersionMiddleware] with the default configuration for the specified API version.
    ///
    /// # Arguments
    ///
    /// * `api_version` - the [API version](ApiVersion) written to each outgoing request
    ///
    /// # Remarks
    ///
    /// This is shorthand for `with(ApiVersionMiddleware::new(api_version))`.
    fn api_version(self, api_version: ApiVersion<'static>) -> Self;
}

impl ClientBuilderExt for ClientBuilder {
    fn api_version(self, api_version: ApiVersion<'static>) -> Self {
        self.with(ApiVersionMiddleware::new(api_version))
    }
}
