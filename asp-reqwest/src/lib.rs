//! # Overview
//!
//! This crate provides API Versioning support for HTTP clients built with [reqwest] and [reqwest_middleware].
//!
//! An API version [writer] is the reciprocal of an API version [reader]. A service reads the API version from each
//! incoming request, whereas a client writes the API version to each outgoing request. The [ApiVersionMiddleware]
//! writes a single API version to every request sent by a client so that the API version does not have to be specified
//! for each request. It also signals a [Notification] when a response indicates that the API version is deprecated or
//! that a newer API version is available.
//!
//! # Features
//!
//! | Feature     | Default | Description                                                           |
//! | ----------- | ------- | --------------------------------------------------------------------- |
//! | **tracing** | yes     | the default [Notification] emits [tracing] events; otherwise, a no-op |
//!
//! ## Getting Started
//!
//! The simplest way to get started is to install the crate using the default features.
//!
//! ```bash
//! cargo add api-versioning-reqwest
//! ```
//!
//! ## Versioning by Query String
//!
//! Versioning by query string is the default, which mirrors the default method used by a service.
//!
//! ```rust,no_run
//! use api_versioning::api_version;
//! use api_versioning_reqwest::prelude::*;
//! use reqwest_middleware::ClientBuilder;
//!
//! # async fn run() -> Result<(), reqwest_middleware::Error> {
//! let client = ClientBuilder::new(reqwest::Client::new()).api_version(api_version!(1.0)).build();
//!
//! // GET https://localhost/orders?api-version=1.0
//! let response = client.get("https://localhost/orders").send().await?;
//! # Ok(())
//! # }
//! ```
//!
//! ## Other Methods of Versioning
//!
//! Any API version writer, or combination of writers, can be used to write the API version.
//!
//! ```rust,no_run
//! use api_versioning::{api_version, prelude::*, writers::*};
//! use api_versioning_reqwest::ApiVersionMiddleware;
//! use reqwest_middleware::ClientBuilder;
//!
//! # async fn run() -> Result<(), reqwest_middleware::Error> {
//! let client = ClientBuilder::new(reqwest::Client::new())
//!     .with(ApiVersionMiddleware::new(api_version!(2.0)).writer(HeaderWriter::new("x-api-version")))
//!     .build();
//!
//! // GET https://localhost/orders
//! // x-api-version: 2.0
//! let response = client.get("https://localhost/orders").send().await?;
//!
//! let client = ClientBuilder::new(reqwest::Client::new())
//!     .with(ApiVersionMiddleware::new(api_version!(2.0)).writer(MediaTypeWriter::default()))
//!     .build();
//!
//! // GET https://localhost/orders
//! // accept: application/json;v=2.0
//! let response = client
//!     .get("https://localhost/orders")
//!     .header("accept", "application/json")
//!     .send()
//!     .await?;
//! # Ok(())
//! # }
//! ```
//!
//! ## Versioning by URL
//!
//! A request URL contains a token, which is a placeholder that is substituted with the API version before the request
//! is sent. The default token is `{api_version}`, which mirrors the route template of a service.
//!
//! ```rust,no_run
//! use api_versioning::{api_version, writers::UrlWriter};
//! use api_versioning_reqwest::ApiVersionMiddleware;
//! use reqwest_middleware::ClientBuilder;
//!
//! # async fn run() -> Result<(), reqwest_middleware::Error> {
//! let client = ClientBuilder::new(reqwest::Client::new())
//!     .with(ApiVersionMiddleware::new(api_version!(1.0)).writer(UrlWriter::default()))
//!     .build();
//!
//! // GET https://localhost/v1/orders
//! let response = client.get("https://localhost/v{api_version}/orders").send().await?;
//! # Ok(())
//! # }
//! ```
//!
//! ## API Version Discovery
//!
//! A service can report the API versions it supports and deprecates, its deprecation and sunset policies, and links to
//! its OpenAPI documents. The [ResponseExt] trait reads this information from any response. The [ClientExt] trait
//! sends an `OPTIONS` request and collates all of the information into a single [ApiInfo].
//!
//! ```rust,no_run
//! use api_versioning::api_version;
//! use api_versioning_reqwest::prelude::*;
//! use reqwest_middleware::ClientBuilder;
//! use std::time::SystemTime;
//!
//! # async fn run() -> Result<(), reqwest_middleware::Error> {
//! let version = api_version!(1.0);
//! let client = ClientBuilder::new(reqwest::Client::new()).api_version(version.clone()).build();
//!
//! if let Some(info) = client.api_info("https://localhost/orders").await? {
//!     if info.deprecated_api_versions().contains(&version) {
//!         println!("API version {version} is deprecated");
//!     }
//!
//!     if let Some(sunset) = info.sunset_policy()
//!         && sunset.in_effect(SystemTime::now())
//!     {
//!         println!("the API has been sunset");
//!     }
//! }
//!
//! let response = client.get("https://localhost/orders").send().await?;
//!
//! if let Some(newest) = response.supported_api_versions().last() {
//!     println!("the newest API version is {newest}");
//! }
//! # Ok(())
//! # }
//! ```
//!
//! ## Notifications
//!
//! The [ApiVersionMiddleware] inspects every response and signals at most one [Notification]. The API version is
//! deprecated when the date of the deprecation policy has passed or the service reports the API version as deprecated.
//! Otherwise, a newer API version is available when the service reports a supported API version that is newer than
//! the one requested.
//!
//! The default notification emits a `WARN` [tracing] event for a deprecated API version and an `INFO` event for a new
//! API version. When the `tracing` feature is disabled, the default notification does nothing. A custom notification
//! can be used instead.
//!
//! ```rust,no_run
//! use api_versioning::api_version;
//! use api_versioning_reqwest::ApiVersionMiddleware;
//! use api_versioning_reqwest::notification::{Context, Notification};
//! use reqwest_middleware::ClientBuilder;
//!
//! #[derive(Debug)]
//! struct Console;
//!
//! #[async_trait::async_trait]
//! impl Notification for Console {
//!     async fn on_deprecated(&self, context: &Context<'_>) {
//!         println!("API version {} is deprecated", context.api_version());
//!     }
//!
//!     async fn on_new_version(&self, context: &Context<'_>) {
//!         if let Some(newest) = context.newest_api_version() {
//!             println!("API version {newest} is available");
//!         }
//!     }
//! }
//!
//! let client = ClientBuilder::new(reqwest::Client::new())
//!     .with(ApiVersionMiddleware::new(api_version!(1.0)).notification(Console))
//!     .build();
//! ```
//!
//! [Notification]: https://docs.rs/api-versioning-reqwest/latest/api_versioning_reqwest/notification/trait.Notification.html
//! [tracing]: https://crates.io/crates/tracing
//! [ResponseExt]: https://docs.rs/api-versioning-reqwest/latest/api_versioning_reqwest/prelude/trait.ResponseExt.html
//! [ClientExt]: https://docs.rs/api-versioning-reqwest/latest/api_versioning_reqwest/prelude/trait.ClientExt.html
//! [ApiInfo]: https://docs.rs/api-versioning-reqwest/latest/api_versioning_reqwest/struct.ApiInfo.html
//! [reqwest]: https://crates.io/crates/reqwest
//! [reqwest_middleware]: https://crates.io/crates/reqwest-middleware
//! [writer]: https://docs.rs/api-versioning/latest/api_versioning/writers/trait.Writer.html
//! [reader]: https://docs.rs/api-versioning/latest/api_versioning/readers/trait.Reader.html
//! [ApiVersionMiddleware]: https://docs.rs/api-versioning-reqwest/latest/api_versioning_reqwest/struct.ApiVersionMiddleware.html

#![cfg_attr(docsrs, feature(doc_cfg))]

mod error;
mod info;
mod metadata;
mod middleware;
mod request;

/// Contains functionality related to notifications that are signaled when a change to an API is detected.
pub mod notification;

/// Contains the API versioning prelude for [reqwest] clients.
pub mod prelude;

pub use error::Error;
pub use info::ApiInfo;
pub use middleware::ApiVersionMiddleware;
