use super::ResponseExt;
use crate::ApiInfo;
use http::{Method, StatusCode};
use reqwest::{IntoUrl, Response};
use reqwest_middleware::ClientWithMiddleware;
use std::future::Future;

/// Provides API versioning extension methods for a HTTP client.
pub trait ClientExt {
    /// The type of error returned when a request fails.
    type Error;

    /// Retrieves the [API versioning information](ApiInfo) for the specified URL, if any.
    ///
    /// # Arguments
    ///
    /// * `url` - the URL of the API
    ///
    /// # Remarks
    ///
    /// An `OPTIONS` request is sent to the URL and all of the API versioning information in the response is collated.
    /// Returns [None] if the response status is `404` (Not Found) or `405` (Method Not Allowed), or if the response
    /// does not report any supported or deprecated API versions.
    ///
    /// # Errors
    ///
    /// Returns an error if the request cannot be sent.
    fn api_info<U: IntoUrl>(&self, url: U) -> impl Future<Output = Result<Option<ApiInfo>, Self::Error>> + Send;
}

fn collate(response: &Response) -> Option<ApiInfo> {
    match response.status() {
        StatusCode::NOT_FOUND | StatusCode::METHOD_NOT_ALLOWED => None,
        _ => response.api_info(),
    }
}

impl ClientExt for reqwest::Client {
    type Error = reqwest::Error;

    fn api_info<U: IntoUrl>(&self, url: U) -> impl Future<Output = Result<Option<ApiInfo>, Self::Error>> + Send {
        let request = self.request(Method::OPTIONS, url);
        async move { Ok(collate(&request.send().await?)) }
    }
}

impl ClientExt for ClientWithMiddleware {
    type Error = reqwest_middleware::Error;

    fn api_info<U: IntoUrl>(&self, url: U) -> impl Future<Output = Result<Option<ApiInfo>, Self::Error>> + Send {
        let request = self.request(Method::OPTIONS, url);
        async move { Ok(collate(&request.send().await?)) }
    }
}
