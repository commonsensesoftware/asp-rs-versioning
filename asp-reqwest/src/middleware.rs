use crate::Error;
use crate::notification::{self, Notification};
use crate::request::OutgoingRequest;
use api_versioning::writers::{QueryStringWriter, Writer};
use api_versioning::{ApiVersion, ReportHeaders};
use http::Extensions;
use reqwest::{Request, Response};
use reqwest_middleware::{Middleware, Next};
use std::sync::Arc;

/// Represents the [middleware](Middleware) that writes an API version to each outgoing request and signals a
/// [notification](Notification) when a change to the API is detected in a response.
///
/// # Remarks
///
/// The API version is written using the [QueryStringWriter] by default, which mirrors the default API version reader
/// used by a service. A writer does not replace an API version that is already in a request, which allows the API
/// version of an individual request to be specified explicitly.
///
/// The default notification emits [tracing] events when the `tracing` feature is enabled; otherwise, it does nothing.
/// Changes to the API are always detected relative to the API version of the middleware.
///
/// # Examples
///
/// ```
/// use api_versioning::{api_version, prelude::*, writers::{HeaderWriter, QueryStringWriter}};
/// use api_versioning_reqwest::{ApiVersionMiddleware, notification::Never};
/// use reqwest_middleware::ClientBuilder;
///
/// let writer = QueryStringWriter::default().combine(HeaderWriter::new("x-api-version"));
/// let client = ClientBuilder::new(reqwest::Client::new())
///     .with(
///         ApiVersionMiddleware::new(api_version!(1.0))
///             .writer(writer)
///             .notification(Never),
///     )
///     .build();
/// ```
///
/// [tracing]: https://crates.io/crates/tracing
#[derive(Clone, Debug)]
pub struct ApiVersionMiddleware {
    version: ApiVersion<'static>,
    writer: Box<dyn Writer>,
    notification: Arc<dyn Notification>,
    headers: ReportHeaders,
}

impl ApiVersionMiddleware {
    /// Initializes a new [ApiVersionMiddleware].
    ///
    /// # Arguments
    ///
    /// * `version` - the [API version](ApiVersion) written to each outgoing request
    pub fn new(version: ApiVersion<'static>) -> Self {
        Self {
            version,
            writer: Box::new(QueryStringWriter::default()),
            notification: notification::default(),
            headers: ReportHeaders::default(),
        }
    }

    /// Sets the API version writer used to write the API version to each outgoing request.
    ///
    /// # Arguments
    ///
    /// * `writer` - the API version [writer](Writer) to use
    ///
    /// # Remarks
    ///
    /// Multiple writers can be [combined](api_versioning::prelude::Combine) into a single writer.
    pub fn writer(mut self, writer: impl Writer + 'static) -> Self {
        self.writer = Box::new(writer);
        self
    }

    /// Sets the notification signaled when a change to the API is detected in a response.
    ///
    /// # Arguments
    ///
    /// * `notification` - the [notification](Notification) to signal
    pub fn notification(mut self, notification: impl Notification + 'static) -> Self {
        self.notification = Arc::new(notification);
        self
    }

    /// Sets the names of the HTTP headers that report the API versions in a response.
    ///
    /// # Arguments
    ///
    /// * `headers` - the names of the HTTP [headers](ReportHeaders) that report the API versions
    ///
    /// # Remarks
    ///
    /// The supported and deprecated API versions reported in these headers are used to detect changes to the API. The
    /// default headers are `api-supported-versions` and `api-deprecated-versions`, which match the defaults of a
    /// service.
    pub fn headers(mut self, headers: ReportHeaders) -> Self {
        self.headers = headers;
        self
    }

    /// Writes the API version to the specified request.
    ///
    /// # Arguments
    ///
    /// * `request` - the outgoing [request](Request) to write the API version to
    ///
    /// # Errors
    ///
    /// Returns an error if the API version cannot be written to the request.
    pub fn write(&self, request: &mut Request) -> Result<(), Error> {
        let mut outgoing = OutgoingRequest::new(request)?;
        self.writer.write(&mut outgoing, &self.version)?;
        outgoing.commit()
    }
}

#[async_trait::async_trait]
impl Middleware for ApiVersionMiddleware {
    async fn handle(
        &self,
        mut request: Request,
        extensions: &mut Extensions,
        next: Next<'_>,
    ) -> reqwest_middleware::Result<Response> {
        self.write(&mut request)
            .map_err(reqwest_middleware::Error::middleware)?;

        let response = next.run(request, extensions).await?;

        notification::notify(&*self.notification, &response, &self.version, &self.headers).await;
        Ok(response)
    }
}
