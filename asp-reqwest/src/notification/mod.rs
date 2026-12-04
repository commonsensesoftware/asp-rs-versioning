#[cfg(feature = "tracing")]
mod trace;

#[cfg(feature = "tracing")]
pub use trace::Tracing;

use crate::metadata;
use api_versioning::policy::{DeprecationPolicy, SunsetPolicy};
use api_versioning::{ApiVersion, ReportHeaders};
use reqwest::Response;
use std::fmt::Debug;
use std::sync::Arc;
use std::time::SystemTime;

/// Defines the behavior of a notification that is signaled when a change to an API is detected.
///
/// # Remarks
///
/// A notification is signaled by the [ApiVersionMiddleware](crate::ApiVersionMiddleware) after a response is received.
/// At most one notification is signaled per response. The default implementation of each function does nothing.
///
/// # Examples
///
/// ```
/// use api_versioning_reqwest::notification::{Context, Notification};
///
/// #[derive(Debug)]
/// struct Console;
///
/// #[async_trait::async_trait]
/// impl Notification for Console {
///     async fn on_deprecated(&self, context: &Context<'_>) {
///         println!("API version {} is deprecated", context.api_version());
///     }
/// }
/// ```
#[async_trait::async_trait]
pub trait Notification: Debug + Send + Sync {
    /// Occurs when the requested API version is deprecated.
    ///
    /// # Arguments
    ///
    /// * `context` - the [context](Context) of the notification
    ///
    /// # Remarks
    ///
    /// The requested API version is deprecated when the date of the [deprecation policy](DeprecationPolicy) has passed
    /// or the requested API version is one of the reported deprecated API versions.
    async fn on_deprecated(&self, _context: &Context<'_>) {}

    /// Occurs when an API version newer than the requested API version is available.
    ///
    /// # Arguments
    ///
    /// * `context` - the [context](Context) of the notification
    ///
    /// # Remarks
    ///
    /// This notification is not signaled when the requested API version is deprecated.
    async fn on_new_version(&self, _context: &Context<'_>) {}
}

/// Represents a notification that never does anything.
///
/// # Remarks
///
/// This is the default notification when the `tracing` feature is disabled.
#[derive(Clone, Copy, Debug, Default)]
pub struct Never;

impl Notification for Never {}

/// Creates the default notification, which traces notifications when the `tracing` feature is enabled.
pub(crate) fn default() -> Arc<dyn Notification> {
    cfg_select! {
        feature = "tracing" => Arc::new(Tracing),
        _ => Arc::new(Never),
    }
}

/// Represents the context of a [notification](Notification).
#[derive(Debug)]
pub struct Context<'a> {
    response: &'a Response,
    api_version: &'a ApiVersion<'static>,
    supported: Vec<ApiVersion<'static>>,
    deprecated: Vec<ApiVersion<'static>>,
    deprecation_policy: Option<DeprecationPolicy>,
    sunset_policy: Option<SunsetPolicy>,
}

impl<'a> Context<'a> {
    /// Initializes a new [Context].
    ///
    /// # Arguments
    ///
    /// * `response` - the [response](Response) the notification is for
    /// * `api_version` - the requested [API version](ApiVersion)
    /// * `headers` - the names of the HTTP [headers](ReportHeaders) that report the API versions
    pub fn new(response: &'a Response, api_version: &'a ApiVersion<'static>, headers: &ReportHeaders) -> Self {
        let map = response.headers();
        let url = response.url();

        Self {
            response,
            api_version,
            supported: metadata::api_versions(map, headers.supported),
            deprecated: metadata::api_versions(map, headers.deprecated),
            deprecation_policy: metadata::deprecation_policy(map, url),
            sunset_policy: metadata::sunset_policy(map, url),
        }
    }

    /// Gets the [response](Response) the notification is for.
    #[inline]
    pub fn response(&self) -> &Response {
        self.response
    }

    /// Gets the requested [API version](ApiVersion).
    #[inline]
    pub fn api_version(&self) -> &ApiVersion<'static> {
        self.api_version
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
        self.deprecation_policy.as_ref()
    }

    /// Gets the [sunset policy](SunsetPolicy), if any.
    #[inline]
    pub fn sunset_policy(&self) -> Option<&SunsetPolicy> {
        self.sunset_policy.as_ref()
    }

    /// Gets the newest supported [API version](ApiVersion) that is newer than the requested API version, if any.
    ///
    /// # Remarks
    ///
    /// Only API versions with the same [format](api_versioning::Format) as the requested API version are compared.
    pub fn newest_api_version(&self) -> Option<&ApiVersion<'static>> {
        self.supported.iter().rev().find(|version| *version > self.api_version)
    }

    /// Determines whether the requested API version is deprecated as of the specified date and time.
    ///
    /// # Arguments
    ///
    /// * `now` - the current [date and time](SystemTime)
    pub fn is_deprecated(&self, now: SystemTime) -> bool {
        self.deprecation_policy
            .as_ref()
            .and_then(DeprecationPolicy::date)
            .is_some_and(|date| date <= now)
            || self.deprecated.contains(self.api_version)
    }
}

/// Signals the notification for any change to the API detected in the response.
pub(crate) async fn notify(
    notification: &dyn Notification,
    response: &Response,
    api_version: &ApiVersion<'static>,
    headers: &ReportHeaders,
) {
    let context = Context::new(response, api_version, headers);

    if context.is_deprecated(SystemTime::now()) {
        notification.on_deprecated(&context).await;
    } else if context.newest_api_version().is_some() {
        notification.on_new_version(&context).await;
    }
}
