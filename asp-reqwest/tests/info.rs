mod common;

use api_versioning::{ApiVersion, api_version};
use api_versioning_reqwest::prelude::*;
use common::{Respond, Result};
use http::{Method, StatusCode};
use reqwest::{Client, Url};
use reqwest_middleware::ClientBuilder;
use std::time::{Duration, UNIX_EPOCH};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

const HEADERS: &[(&str, &str)] = &[
    ("api-supported-versions", "2.0, 1.0"),
    ("api-supported-versions", "3.0"),
    ("api-deprecated-versions", "0.9"),
    ("deprecation", "@1700000000"),
    ("sunset", "Fri, 15 Jan 2027 08:00:00 GMT"),
    ("link", "</policy>; rel=\"deprecation sunset\""),
    ("link", "</openapi/v1.json>; rel=\"openapi\"; api-version=\"1.0\""),
    ("link", "</openapi/v2.json>; rel=\"openapi\"; api-version=\"2.0\""),
];

#[tokio::test]
async fn api_info_should_send_options_request() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::OK, HEADERS);
    let client = respond.client();

    // act
    client.api_info("https://localhost/api/orders").await?;

    // assert
    let (method, url) = respond.take();
    assert_eq!(method, Method::OPTIONS);
    assert_eq!(url.as_str(), "https://localhost/api/orders");
    Ok(())
}

#[tokio::test]
async fn api_info_should_collate_response_metadata() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::OK, HEADERS);
    let client = respond.client();

    // act
    let info = client.api_info("https://localhost/api/orders").await?.unwrap();

    // assert
    let deprecation = info.deprecation_policy().unwrap();
    let sunset = info.sunset_policy().unwrap();
    let urls = info.openapi_links();

    assert_eq!(
        info.supported_api_versions(),
        [api_version!(1.0), api_version!(2.0), api_version!(3.0)]
    );
    assert_eq!(info.deprecated_api_versions(), [api_version!(0.9)]);
    assert_eq!(
        deprecation.date(),
        Some(UNIX_EPOCH + Duration::from_secs(1_700_000_000))
    );
    assert_eq!(deprecation.links()[0].target(), "https://localhost/policy");
    assert_eq!(sunset.date(), Some(UNIX_EPOCH + Duration::from_secs(1_800_000_000)));
    assert_eq!(sunset.links()[0].target(), "https://localhost/policy");
    assert_eq!(urls.len(), 2);
    assert_eq!(urls[&api_version!(1.0)].as_str(), "https://localhost/openapi/v1.json");
    assert_eq!(urls[&api_version!(2.0)].as_str(), "https://localhost/openapi/v2.json");
    Ok(())
}

#[tokio::test]
async fn api_info_should_write_api_version_to_options_request() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::OK, HEADERS);
    let client = ClientBuilder::new(Client::new())
        .api_version(api_version!(1.0))
        .with(respond.clone())
        .build();

    // act
    client.api_info("https://localhost/api/orders").await?;

    // assert
    let (_, url) = respond.take();
    assert_eq!(url.as_str(), "https://localhost/api/orders?api-version=1.0");
    Ok(())
}

#[tokio::test]
async fn api_info_should_return_none_without_api_versions() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::OK, &[("deprecation", "@1700000000")]);
    let client = respond.client();

    // act
    let info = client.api_info("https://localhost/api/orders").await?;

    // assert
    assert!(info.is_none());
    Ok(())
}

#[tokio::test]
async fn api_info_should_return_none_for_not_found() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::NOT_FOUND, HEADERS);
    let client = respond.client();

    // act
    let info = client.api_info("https://localhost/api/orders").await?;

    // assert
    assert!(info.is_none());
    Ok(())
}

#[tokio::test]
async fn api_info_should_return_none_for_method_not_allowed() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::METHOD_NOT_ALLOWED, HEADERS);
    let client = respond.client();

    // act
    let info = client.api_info("https://localhost/api/orders").await?;

    // assert
    assert!(info.is_none());
    Ok(())
}

#[tokio::test]
async fn response_should_read_metadata() -> Result {
    // arrange
    let respond = Respond::new(StatusCode::OK, HEADERS);
    let client = respond.client();

    // act
    let response = client.get("https://localhost/api/orders").send().await?;

    // assert
    assert_eq!(response.supported_api_versions().len(), 3);
    assert_eq!(response.deprecated_api_versions(), [api_version!(0.9)]);
    assert_eq!(response.api_versions("API-Deprecated-Versions"), [api_version!(0.9)]);
    assert!(response.deprecation_policy().is_some());
    assert!(response.sunset_policy().is_some());
    assert_eq!(response.openapi_links().len(), 2);
    assert!(response.api_info().is_some());
    Ok(())
}

#[tokio::test]
async fn api_info_should_collate_response_from_server() -> Result {
    // arrange
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let url = format!("http://{}/api/orders", listener.local_addr()?);
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await?;
        let mut buffer = vec![0; 4096];
        let mut request = Vec::new();

        while !request.ends_with(b"\r\n\r\n") {
            let read = stream.read(&mut buffer).await?;
            anyhow::ensure!(read > 0, "the connection was closed");
            request.extend_from_slice(&buffer[..read]);
        }

        stream
            .write_all(
                b"HTTP/1.1 200 OK\r\n\
                  content-length: 0\r\n\
                  api-supported-versions: 1.0, 2.0\r\n\
                  link: </openapi/v1.json>; rel=\"openapi\"; api-version=\"1.0\"\r\n\
                  link: </openapi.json>; rel=\"openapi\"\r\n\r\n",
            )
            .await?;

        Ok::<_, anyhow::Error>(String::from_utf8(request)?)
    });

    // act
    let info = Client::new().api_info(&url).await?.unwrap();

    // assert
    let request = server.await??;
    let base = Url::parse(&url)?;

    assert!(request.starts_with("OPTIONS /api/orders HTTP/1.1\r\n"));
    assert_eq!(info.supported_api_versions(), [api_version!(1.0), api_version!(2.0)]);
    assert_eq!(info.openapi_links()[&api_version!(1.0)], base.join("/openapi/v1.json")?);
    assert_eq!(info.openapi_links()[&ApiVersion::NEUTRAL], base.join("/openapi.json")?);
    Ok(())
}
