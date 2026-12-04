<!-- description: Make reqwest clients API version-aware with writers, notifications, and API information. -->

# Versioned Clients

The [api-versioning-reqwest] crate brings client-side extensions that make your [reqwest] clients _API version-aware_.
The extensions are provided as [reqwest-middleware], so they compose with any other middleware your clients use.

```bash
cargo add api-versioning-reqwest
```

## API Version Writer

The reciprocal to the [Reader] trait is the `Writer` trait. As the name implies, a `Writer` is responsible for writing
the configured API version into outgoing requests. The default writer is the `QueryStringWriter` using the query
parameter name **api-version**, which mirrors the default method used by a service.

Adding an API version to a client is configured with the `ClientBuilderExt::api_version` extension in the crate prelude.

```rust
use api_versioning::api_version;
use api_versioning_reqwest::prelude::*;
use reqwest_middleware::ClientBuilder;

#[tokio::main]
async fn main() -> Result<(), reqwest_middleware::Error> {
    let client = ClientBuilder::new(reqwest::Client::new())
        .api_version(api_version!(1.0))
        .build();

    // GET https://my.api.com/data?api-version=1.0
    let response = client.get("https://my.api.com/data").send().await?;
    Ok(())
}
```

`api_version` is shorthand for adding the `ApiVersionMiddleware` with its default configuration. Add the middleware
explicitly to replace the default writer.

```rust
use api_versioning::{api_version, writers::UrlWriter};
use api_versioning_reqwest::ApiVersionMiddleware;
use reqwest_middleware::ClientBuilder;

#[tokio::main]
async fn main() -> Result<(), reqwest_middleware::Error> {
    let client = ClientBuilder::new(reqwest::Client::new())
        .with(ApiVersionMiddleware::new(api_version!(1.0)).writer(UrlWriter::new("{ver}")))
        .build();

    // GET https://my.api.com/v1/data
    let response = client.get("https://my.api.com/v{ver}/data").send().await?;
    Ok(())
}
```

The following implementations are provided out-of-the-box:

| Writer              | Default         | Example                          |
| ------------------- | --------------- | -------------------------------- |
| `QueryStringWriter` | `api-version`   | `?api-version=1.0`               |
| `HeaderWriter`      | _none_          | `x-api-version: 1.0`             |
| `MediaTypeWriter`   | `v`             | `accept: application/json;v=1.0` |
| `UrlWriter`         | `{api_version}` | `/v1/data`                       |

A few behaviors are worth noting:

- A writer never replaces an API version that is already in a request, which allows the API version of an individual
  request to be specified explicitly
- The `MediaTypeWriter` adds a media type parameter to the existing `accept` and `content-type` headers; it does not add
  the headers. A custom media type, such as `application/vnd.my.company.v1+json`, is specific to a request and should be
  specified by the request itself
- The `UrlWriter` substitutes a token in the request URL, which may appear literally or percent-encoded. The default
  token mirrors the default route parameter of a service. The API version is written in its alternate form, which omits
  a minor version of 0 so that `1.0` is written as `v1`

```rust
use api_versioning::api_version;
use api_versioning_reqwest::prelude::*;
use reqwest_middleware::ClientBuilder;

#[tokio::main]
async fn main() -> Result<(), reqwest_middleware::Error> {
    let client = ClientBuilder::new(reqwest::Client::new())
        .api_version(api_version!(1.0))
        .build();

    // GET https://my.api.com/data?api-version=2.0
    let response = client.get("https://my.api.com/data?api-version=2.0").send().await?;
    Ok(())
}
```

Specifying multiple API versions is typically unnecessary; however, if this is a capability you need or want, multiple
writers can be composed together with the same `Combine` trait used to compose readers.

```rust
use api_versioning::{prelude::*, writers::{HeaderWriter, QueryStringWriter}};

let writer = QueryStringWriter::default().combine(HeaderWriter::new("x-ms-api-version"));
```

Your application might have multiple clients that communicate with services which use different API versioning methods.
To accommodate these differences, configure a writer per client.

```rust
use api_versioning::api_version;
use api_versioning::writers::{QueryStringWriter, UrlWriter};
use api_versioning_reqwest::ApiVersionMiddleware;
use reqwest_middleware::ClientBuilder;

let some_api = ClientBuilder::new(reqwest::Client::new())
    .with(ApiVersionMiddleware::new(api_version!(1.0)).writer(QueryStringWriter::default()))
    .build();

let other_api = ClientBuilder::new(reqwest::Client::new())
    .with(ApiVersionMiddleware::new(api_version!(2.0)).writer(UrlWriter::new("{ver}")))
    .build();
```

If none of the provided writers fit, implement the `Writer` trait. A writer receives the outgoing request through the
same `RequestInfo` trait used by readers, which provides mutable access to the URI and headers of an outgoing request.

## Notifications

API clients always have a few common questions:

- _"How do I know when an API version is deprecated?"_
- _"How do I know when an API version will be sunset?"_
- _"How do I know when a new API version is available?"_

These questions are answered by the `Notification` trait:

```rust
use api_versioning_reqwest::notification::Context;
use std::fmt::Debug;

#[async_trait::async_trait]
pub trait Notification: Debug + Send + Sync {
    async fn on_deprecated(&self, _context: &Context<'_>) {}
    async fn on_new_version(&self, _context: &Context<'_>) {}
}
```

The `Context` of a notification provides the response, the requested API version, the supported and deprecated API
versions, the deprecation and sunset policies, and the newest API version that is newer than the one requested.

If the API [reports its versions][discovery], the `ApiVersionMiddleware` detects when these events occur and signals
the appropriate notification. At most one notification is signaled per response:

1. The requested API version is deprecated when the date of the deprecation policy has passed or it is one of the API
   versions reported in the `api-deprecated-versions` HTTP header
2. Otherwise, a newer API version is available when the `api-supported-versions` HTTP header reports an API version that
   is newer than the one requested; only API versions with the same format are compared

If the API reports its versions using different HTTP headers, configure the `ReportHeaders` that match the API.

```rust
use api_versioning::{ReportHeaders, api_version};
use api_versioning_reqwest::ApiVersionMiddleware;
use reqwest_middleware::ClientBuilder;

let middleware = ApiVersionMiddleware::new(api_version!(1.0)).headers(ReportHeaders {
    supported: "x-supported-versions",
    deprecated: "x-deprecated-versions",
});
let client = ClientBuilder::new(reqwest::Client::new()).with(middleware).build();
```

If the API specifies [version policies], the deprecation date is read from the `deprecation` HTTP header and the sunset
date is read from the `sunset` HTTP header. Any `link` HTTP headers where the relation type is `rel="deprecation"` or
`rel="sunset"` are also read and relative links are resolved against the URL of the response.

The most logical action to perform when a notification occurs is to log it. The default notification is
`notification::Tracing`, which emits [tracing] events that will:

1. Log a `WARN` event when an API reports that the version requested is deprecated
2. Log an `INFO` event when an API reports that a newer version than the one requested is available

Each event has a human-readable message as well as structured fields. Events can be connected to alerts to notify
developers when these events occur in an automated fashion. Using the response in the
[API Information](#api-information) example, the following event is emitted, which is wrapped here for readability:

```text
WARN API version 1.0 for https://my.api.com/ has been deprecated since Sat, 01 Jul 2023 00:00:00 GMT
and will sunset on Mon, 01 Jan 2024 00:00:00 GMT. Additional information:
https://api.docs.com/policies/deprecation.html, https://api.docs.com/policies/sunset.html
```

The request URL in an event is always in a safe format that does not include any credentials, query, or fragment, which
might contain sensitive information. The `UrlExt::to_safe_url` extension in the crate prelude provides the same format
for your own errors and diagnostics.

```rust
use api_versioning_reqwest::prelude::*;
use reqwest::Url;

let url = Url::parse("https://user:secret@my.api.com/data?api-version=1.0&token=secret#top").unwrap();

assert_eq!(url.to_safe_url().as_str(), "https://my.api.com/data");
```

The default notification is provided by the **tracing** feature, which is enabled by default. When the feature is
disabled, the default notification is `notification::Never`, which never does anything.

```toml
[dependencies]
api-versioning-reqwest = { version = "0.1", default-features = false }
```

A custom notification can be used instead of the default.

```rust
use api_versioning::api_version;
use api_versioning_reqwest::ApiVersionMiddleware;
use api_versioning_reqwest::notification::{Context, Notification};
use reqwest_middleware::ClientBuilder;

#[derive(Debug)]
struct Console;

#[async_trait::async_trait]
impl Notification for Console {
    async fn on_deprecated(&self, context: &Context<'_>) {
        println!("API version {} is deprecated", context.api_version());
    }

    async fn on_new_version(&self, context: &Context<'_>) {
        if let Some(newest) = context.newest_api_version() {
            println!("API version {newest} is available");
        }
    }
}

let client = ClientBuilder::new(reqwest::Client::new())
    .with(ApiVersionMiddleware::new(api_version!(1.0)).notification(Console))
    .build();
```

## API Information

Using API information provided in responses is useful, but it is not always provided for every request. Furthermore, if
you're onboarding to an API, how do you know which API versions are available or deprecated? How do you know the
policies around these APIs? Detailed information might be provided by OpenAPI, but how do you know where the OpenAPI
documents are?

The most logical way for an API to expose this information is to provide an `OPTIONS` method, which may be
version-specific or version-neutral, that returns all of the available API information. This information is useful for
automation and client tooling.

The `ClientExt::api_info` extension in the crate prelude provides a prescribed implementation to make the appropriate
`OPTIONS` request and collate its response into an `ApiInfo`. It is available for both a `reqwest::Client` and a
`reqwest_middleware::ClientWithMiddleware`.

```rust
use api_versioning_reqwest::prelude::*;

#[tokio::main]
async fn main() -> Result<(), reqwest::Error> {
    let client = reqwest::Client::new();

    if let Some(info) = client.api_info("https://my.api.com/?api-version=1.0").await? {
        println!("supported: {:?}", info.supported_api_versions());
        println!("deprecated: {:?}", info.deprecated_api_versions());
    }

    Ok(())
}
```
_Request API information_

```http
OPTIONS /?api-version=1.0 HTTP/2
```
_HTTP request sent_

```http
HTTP/2 200
api-supported-versions: 2.0
api-deprecated-versions: 1.0
deprecation: @1688169600
sunset: Mon, 01 Jan 2024 00:00:00 GMT
link: <https://api.docs.com/policies/deprecation.html>; rel="deprecation"; type="text/html"
link: <https://api.docs.com/policies/sunset.html>; rel="sunset"; type="text/html"
link: <openapi/v1.json>; rel="openapi"; type="application/json"; api-version="1.0"
```
_HTTP response received_

```rust,ignore
use api_versioning::ApiVersion;
use api_versioning::policy::{DeprecationPolicy, SunsetPolicy};
use reqwest::Url;
use std::collections::HashMap;

impl ApiInfo {
    pub fn supported_api_versions(&self) -> &[ApiVersion<'static>];
    pub fn deprecated_api_versions(&self) -> &[ApiVersion<'static>];
    pub fn deprecation_policy(&self) -> Option<&DeprecationPolicy>;
    pub fn sunset_policy(&self) -> Option<&SunsetPolicy>;
    pub fn openapi_links(&self) -> &HashMap<ApiVersion<'static>, Url>;
}
```
_Collated API information_

`api_info` returns `None` if the response status is `404` (Not Found) or `405` (Method Not Allowed), or if the response
does not report any supported or deprecated API versions. API versions are distinct and sorted in ascending order.
OpenAPI documents are linked with the `openapi` or `swagger` relation type and keyed by the `api-version` link
extension; a document without an API version is keyed by `ApiVersion::NEUTRAL`. Relative URLs are resolved against the
URL of the response.

> [!NOTE]
> OpenAPI links are not formally part of API Versioning, but they are read if an API happens to advertise them.

The same information can be read from any response using the `ResponseExt` extension in the crate prelude.

```rust
use api_versioning_reqwest::prelude::*;

#[tokio::main]
async fn main() -> Result<(), reqwest::Error> {
    let response = reqwest::get("https://my.api.com/data?api-version=1.0").await?;

    if let Some(newest) = response.supported_api_versions().last() {
        println!("the newest API version is {newest}");
    }

    if let Some(sunset) = response.sunset_policy() {
        println!("the sunset policy has {} link(s)", sunset.links().len());
    }

    Ok(())
}
```

The `api-supported-versions` and `api-deprecated-versions` HTTP headers are read by default. If an API reports its
versions using different HTTP headers, use `ResponseExt::api_versions` to read a single HTTP header or `ApiInfo::read`
with the `ReportHeaders` that match the API.

```rust
use api_versioning::ReportHeaders;
use api_versioning_reqwest::ApiInfo;
use http::Method;

#[tokio::main]
async fn main() -> Result<(), reqwest::Error> {
    let client = reqwest::Client::new();
    let response = client.request(Method::OPTIONS, "https://my.api.com/").send().await?;
    let headers = ReportHeaders {
        supported: "x-supported-versions",
        deprecated: "x-deprecated-versions",
    };
    let info = ApiInfo::read(&response, &headers);

    Ok(())
}
```

[api-versioning-reqwest]: https://crates.io/crates/api-versioning-reqwest
[reqwest]: https://crates.io/crates/reqwest
[reqwest-middleware]: https://crates.io/crates/reqwest-middleware
[tracing]: https://crates.io/crates/tracing
[Reader]: ../config/reader.md
[discovery]: ../version-discovery.md
[version policies]: ../version-policies.md
