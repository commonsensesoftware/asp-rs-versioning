mod common;

use api_versioning::{ApiVersion, ReportHeaders, api_version};
use api_versioning_reqwest::ApiVersionMiddleware;
use api_versioning_reqwest::notification::{Context, Notification};
use common::{Respond, Result};
use http::StatusCode;
use reqwest::Client;
use reqwest_middleware::{ClientBuilder, ClientWithMiddleware};
use rstest::rstest;
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[derive(Clone, Debug, PartialEq)]
enum Event {
    Deprecated(ApiVersion<'static>),
    NewVersion(ApiVersion<'static>, ApiVersion<'static>),
}

/// Represents the recorded date and link targets of a sunset policy.
type Sunset = (Option<SystemTime>, Vec<String>);

/// Represents a notification that records the events it is signaled with.
#[derive(Clone, Debug, Default)]
struct Record {
    events: Arc<Mutex<Vec<Event>>>,
    sunset: Arc<Mutex<Option<Sunset>>>,
}

impl Record {
    fn events(&self) -> Vec<Event> {
        self.events.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl Notification for Record {
    async fn on_deprecated(&self, context: &Context<'_>) {
        let sunset = context.sunset_policy().map(|policy| {
            let links = policy.links().iter().map(|link| link.target().to_string()).collect();
            (policy.date(), links)
        });

        *self.sunset.lock().unwrap() = sunset;
        self.events
            .lock()
            .unwrap()
            .push(Event::Deprecated(context.api_version().clone()));
    }

    async fn on_new_version(&self, context: &Context<'_>) {
        let newest = context.newest_api_version().unwrap().clone();
        self.events
            .lock()
            .unwrap()
            .push(Event::NewVersion(context.api_version().clone(), newest));
    }
}

fn new_client(
    version: ApiVersion<'static>,
    notification: impl Notification + 'static,
    respond: &Respond,
) -> ClientWithMiddleware {
    let middleware = ApiVersionMiddleware::new(version).notification(notification);
    ClientBuilder::new(Client::new())
        .with(middleware)
        .with(respond.clone())
        .build()
}

#[rstest]
#[case(&[("api-deprecated-versions", "1.0")], vec![Event::Deprecated(api_version!(1.0))])]
#[case(&[("api-deprecated-versions", "0.9, 1.0")], vec![Event::Deprecated(api_version!(1.0))])]
#[case(&[("deprecation", "@1700000000")], vec![Event::Deprecated(api_version!(1.0))])]
#[case(
    &[("api-supported-versions", "2.0"), ("api-deprecated-versions", "1.0")],
    vec![Event::Deprecated(api_version!(1.0))]
)]
#[case(
    &[("api-supported-versions", "1.0, 2.0"), ("deprecation", "@4102444800")],
    vec![Event::NewVersion(api_version!(1.0), api_version!(2.0))]
)]
#[case(&[("api-supported-versions", "1.0, 2.0")], vec![Event::NewVersion(api_version!(1.0), api_version!(2.0))])]
#[case(
    &[("api-supported-versions", "1.0, 3.0, 2.0, 2026-10-25")],
    vec![Event::NewVersion(api_version!(1.0), api_version!(3.0))]
)]
#[case(&[("api-supported-versions", "1.0-beta, 2.0-beta")], vec![Event::NewVersion(api_version!(1.0), api_version!(2.0-beta))])]
#[case(&[("api-supported-versions", "0.9, 1.0")], vec![])]
#[case(&[("api-supported-versions", "1.0, 2026-10-25")], vec![])]
#[case(&[("api-deprecated-versions", "0.9")], vec![])]
#[case(&[("deprecation", "@4102444800")], vec![])]
#[case(&[], vec![])]
#[tokio::test]
async fn middleware_should_signal_notification(
    #[case] headers: &'static [(&'static str, &'static str)],
    #[case] expected: Vec<Event>,
) -> Result {
    // arrange
    let record = Record::default();
    let respond = Respond::new(StatusCode::OK, headers);
    let client = new_client(api_version!(1.0), record.clone(), &respond);

    // act
    client.get("https://localhost/api/orders").send().await?;

    // assert
    assert_eq!(record.events(), expected);
    Ok(())
}

#[tokio::test]
async fn middleware_should_signal_notification_for_each_response() -> Result {
    // arrange
    let record = Record::default();
    let respond = Respond::new(StatusCode::OK, &[("api-deprecated-versions", "1.0")]);
    let client = new_client(api_version!(1.0), record.clone(), &respond);

    // act
    client.get("https://localhost/api/orders").send().await?;
    client.get("https://localhost/api/orders").send().await?;

    // assert
    assert_eq!(record.events().len(), 2);
    Ok(())
}

#[rstest]
#[case(&[("x-deprecated-versions", "1.0")], vec![Event::Deprecated(api_version!(1.0))])]
#[case(&[("x-supported-versions", "1.0, 2.0")], vec![Event::NewVersion(api_version!(1.0), api_version!(2.0))])]
#[case(&[("api-deprecated-versions", "1.0"), ("api-supported-versions", "1.0, 2.0")], vec![])]
#[tokio::test]
async fn middleware_should_signal_notification_using_configured_headers(
    #[case] headers: &'static [(&'static str, &'static str)],
    #[case] expected: Vec<Event>,
) -> Result {
    // arrange
    let record = Record::default();
    let respond = Respond::new(StatusCode::OK, headers);
    let middleware = ApiVersionMiddleware::new(api_version!(1.0))
        .notification(record.clone())
        .headers(ReportHeaders {
            supported: "x-supported-versions",
            deprecated: "x-deprecated-versions",
        });
    let client = ClientBuilder::new(Client::new()).with(middleware).with(respond).build();

    // act
    client.get("https://localhost/api/orders").send().await?;

    // assert
    assert_eq!(record.events(), expected);
    Ok(())
}

#[tokio::test]
async fn notification_context_should_provide_policies() -> Result {
    // arrange
    let record = Record::default();
    let respond = Respond::new(
        StatusCode::OK,
        &[
            ("api-deprecated-versions", "1.0"),
            ("sunset", "Fri, 15 Jan 2027 08:00:00 GMT"),
            ("link", "</policies/sunset>; rel=\"sunset\""),
        ],
    );
    let client = new_client(api_version!(1.0), record.clone(), &respond);

    // act
    client.get("https://localhost/api/orders").send().await?;

    // assert
    let sunset = record.sunset.lock().unwrap().clone().unwrap();
    assert_eq!(sunset.0, Some(UNIX_EPOCH + Duration::from_secs(1_800_000_000)));
    assert_eq!(sunset.1, ["https://localhost/policies/sunset"]);
    Ok(())
}

#[cfg(feature = "tracing")]
mod tracing {
    use super::*;
    use api_versioning_reqwest::notification::Tracing;
    use std::io::{self, Write};

    /// Represents a buffer that captures the output of a tracing subscriber.
    #[derive(Clone, Default)]
    struct Buffer(Arc<Mutex<Vec<u8>>>);

    impl Write for Buffer {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.0.lock().unwrap().extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Buffer {
        fn text(&self) -> String {
            String::from_utf8(self.0.lock().unwrap().clone()).unwrap()
        }
    }

    async fn trace(headers: &'static [(&'static str, &'static str)], notification: Option<Tracing>) -> Result<String> {
        let buffer = Buffer::default();
        let writer = buffer.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_max_level(::tracing::Level::INFO)
            .finish();
        let _guard = ::tracing::subscriber::set_default(subscriber);
        let respond = Respond::new(StatusCode::OK, headers);
        let middleware = ApiVersionMiddleware::new(api_version!(1.0));
        let middleware = match notification {
            Some(notification) => middleware.notification(notification),
            None => middleware,
        };
        let client = ClientBuilder::new(Client::new()).with(middleware).with(respond).build();

        client.get("https://localhost/api/orders").send().await?;
        Ok(buffer.text())
    }

    #[tokio::test]
    async fn tracing_notification_should_warn_when_deprecated() -> Result {
        // arrange
        let headers = &[
            ("api-deprecated-versions", "1.0"),
            ("deprecation", "@1700000000"),
            ("sunset", "Fri, 15 Jan 2027 08:00:00 GMT"),
            (
                "link",
                "</policy>; rel=\"deprecation sunset\"; title=\"Policy\"; hreflang=\"en\"",
            ),
        ];

        // act
        let output = trace(headers, Some(Tracing)).await?;

        // assert
        assert!(output.contains("WARN"), "{output}");
        assert!(
            output.contains(
                "API version 1.0 for https://localhost/api/orders?api-version=1.0 has been deprecated since Tue, 14 Nov \
                 2023 22:13:20 GMT and will sunset on Fri, 15 Jan 2027 08:00:00 GMT. Additional information: Policy \
                 (en): https://localhost/policy"
            ),
            "{output}"
        );
        Ok(())
    }

    #[tokio::test]
    async fn tracing_notification_should_inform_when_new_version_is_available() -> Result {
        // arrange
        let headers = &[("api-supported-versions", "1.0, 2.0")];

        // act
        let output = trace(headers, Some(Tracing)).await?;

        // assert
        assert!(output.contains("INFO"), "{output}");
        assert!(
            output.contains(
                "API version 2.0 is now available for https://localhost/api/orders?api-version=1.0 (1.0) until \
                 <unspecified>. Additional information: "
            ),
            "{output}"
        );
        Ok(())
    }

    #[tokio::test]
    async fn middleware_should_trace_by_default() -> Result {
        // arrange
        let headers = &[("api-deprecated-versions", "1.0")];

        // act
        let output = trace(headers, None).await?;

        // assert
        assert!(
            output.contains("API version 1.0 for https://localhost/api/orders?api-version=1.0 has been deprecated")
        );
        Ok(())
    }

    #[tokio::test]
    async fn tracing_notification_should_not_trace_without_changes() -> Result {
        // arrange
        let headers = &[("api-supported-versions", "1.0")];

        // act
        let output = trace(headers, Some(Tracing)).await?;

        // assert
        assert!(output.is_empty(), "{output}");
        Ok(())
    }
}
