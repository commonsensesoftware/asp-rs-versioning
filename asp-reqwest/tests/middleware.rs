use api_versioning::{api_version, prelude::*, writers::*};
use api_versioning_reqwest::{ApiVersionMiddleware, prelude::*};
use http::{Extensions, HeaderMap};
use reqwest::{Client, Request, Response, Url};
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware, Middleware, Next};
use std::sync::{Arc, Mutex};

type Result<T = (), E = anyhow::Error> = std::result::Result<T, E>;

/// Represents the terminal middleware that captures a request instead of sending it.
#[derive(Clone, Default)]
struct Capture(Arc<Mutex<Option<(Url, HeaderMap)>>>);

impl Capture {
    fn take(&self) -> (Url, HeaderMap) {
        self.0.lock().unwrap().take().expect("a request was not sent")
    }
}

#[async_trait::async_trait]
impl Middleware for Capture {
    async fn handle(
        &self,
        request: Request,
        _extensions: &mut Extensions,
        _next: Next<'_>,
    ) -> reqwest_middleware::Result<Response> {
        *self.0.lock().unwrap() = Some((request.url().clone(), request.headers().clone()));
        Ok(http::Response::new("").into())
    }
}

fn new_client(builder: impl FnOnce(ClientBuilder) -> ClientBuilder, capture: &Capture) -> ClientWithMiddleware {
    builder(ClientBuilder::new(Client::new())).with(capture.clone()).build()
}

#[tokio::test]
async fn api_version_should_write_query_string_by_default() -> Result {
    // arrange
    let capture = Capture::default();
    let client = new_client(|b| b.api_version(api_version!(1.0)), &capture);

    // act
    client.get("http://localhost/orders").send().await?;

    // assert
    let (url, _) = capture.take();
    assert_eq!(url.as_str(), "http://localhost/orders?api-version=1.0");
    Ok(())
}

#[tokio::test]
async fn middleware_should_not_replace_explicit_api_version() -> Result {
    // arrange
    let capture = Capture::default();
    let client = new_client(|b| b.with(ApiVersionMiddleware::new(api_version!(1.0))), &capture);

    // act
    client.get("http://localhost/orders?api-version=2.0").send().await?;

    // assert
    let (url, _) = capture.take();
    assert_eq!(url.as_str(), "http://localhost/orders?api-version=2.0");
    Ok(())
}

#[tokio::test]
async fn middleware_should_write_header() -> Result {
    // arrange
    let capture = Capture::default();
    let middleware = ApiVersionMiddleware::new(api_version!(2026-10-25)).writer(HeaderWriter::new("x-api-version"));
    let client = new_client(|b| b.with(middleware), &capture);

    // act
    client.get("http://localhost/orders").send().await?;

    // assert
    let (url, headers) = capture.take();
    assert_eq!(url.as_str(), "http://localhost/orders");
    assert_eq!(headers["x-api-version"], "2026-10-25");
    Ok(())
}

#[tokio::test]
async fn middleware_should_write_media_type_parameter() -> Result {
    // arrange
    let capture = Capture::default();
    let middleware = ApiVersionMiddleware::new(api_version!(2.0)).writer(MediaTypeWriter::default());
    let client = new_client(|b| b.with(middleware), &capture);

    // act
    client
        .post("http://localhost/orders")
        .header("accept", "application/json")
        .header("content-type", "application/json")
        .body("{}")
        .send()
        .await?;

    // assert
    let (_, headers) = capture.take();
    assert_eq!(headers["accept"], "application/json;v=2.0");
    assert_eq!(headers["content-type"], "application/json;v=2.0");
    Ok(())
}

#[tokio::test]
async fn middleware_should_substitute_url_token() -> Result {
    // arrange
    let capture = Capture::default();
    let middleware = ApiVersionMiddleware::new(api_version!(1.0)).writer(UrlWriter::default());
    let client = new_client(|b| b.with(middleware), &capture);

    // act
    client
        .get("http://localhost/v{api_version}/orders?id=42#top")
        .send()
        .await?;

    // assert
    let (url, _) = capture.take();
    assert_eq!(url.as_str(), "http://localhost/v1/orders?id=42#top");
    Ok(())
}

#[tokio::test]
async fn middleware_should_write_with_combined_writer() -> Result {
    // arrange
    let capture = Capture::default();
    let writer = QueryStringWriter::default().combine(HeaderWriter::new("x-api-version"));
    let middleware = ApiVersionMiddleware::new(api_version!(1.0)).writer(writer);
    let client = new_client(|b| b.with(middleware), &capture);

    // act
    client.get("http://localhost/orders").send().await?;

    // assert
    let (url, headers) = capture.take();
    assert_eq!(url.as_str(), "http://localhost/orders?api-version=1.0");
    assert_eq!(headers["x-api-version"], "1.0");
    Ok(())
}

#[tokio::test]
async fn middleware_should_fail_when_api_version_cannot_be_written() -> Result {
    // arrange
    let capture = Capture::default();
    let middleware = ApiVersionMiddleware::new(api_version!(1.0)).writer(HeaderWriter::new("x api version"));
    let client = new_client(|b| b.with(middleware), &capture);

    // act
    let result = client.get("http://localhost/orders").send().await;

    // assert
    assert!(matches!(result, Err(reqwest_middleware::Error::Middleware(_))));
    Ok(())
}
