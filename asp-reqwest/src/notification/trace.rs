use super::{Context, Notification};
use crate::prelude::UrlExt;
use api_versioning::headers::Link;
use std::fmt::Write;
use std::time::SystemTime;
use tracing::{Level, enabled, info, warn};

const UNSPECIFIED: &str = "<unspecified>";

/// Represents a notification that emits [tracing] events.
///
/// # Remarks
///
/// A deprecated API version emits a `WARN` event and a new API version emits an `INFO` event. Each event has a
/// human-readable message as well as structured fields for the URL, the API versions, the policy dates, and the policy
/// links. Policy links are formatted as `<title> (<languages>): <url>`, where the title and languages are optional.
///
/// The URL of the request is always in its [safe format](crate::prelude::UrlExt::to_safe_url), which does not include
/// any credentials, query, or fragment.
#[derive(Clone, Copy, Debug, Default)]
pub struct Tracing;

fn date(date: Option<SystemTime>) -> String {
    date.map_or_else(|| UNSPECIFIED.to_owned(), httpdate::fmt_http_date)
}

fn append(links: &mut Vec<String>, source: &[Link]) {
    for link in source {
        let mut text = link.title.clone();

        if !link.languages().is_empty() {
            if !text.is_empty() {
                text.push(' ');
            }

            text.push('(');
            text.push_str(&link.languages().join(","));
            text.push(')');
        }

        if !text.is_empty() {
            text.push_str(": ");
        }

        // writing to a string never fails
        let _ = write!(text, "{}", link.target());

        // a single link can be shared by multiple policies
        if !links.contains(&text) {
            links.push(text);
        }
    }
}

#[async_trait::async_trait]
impl Notification for Tracing {
    async fn on_deprecated(&self, context: &Context<'_>) {
        if !enabled!(Level::WARN) {
            return;
        }

        let deprecation = context.deprecation_policy();
        let sunset = context.sunset_policy();
        let mut links = Vec::new();

        if let Some(policy) = deprecation {
            append(&mut links, policy.links());
        }

        if let Some(policy) = sunset {
            append(&mut links, policy.links());
        }

        let api_version = context.api_version();
        let url = context.response().url().to_safe_url();
        let deprecation_date = date(deprecation.and_then(|policy| policy.date()));
        let sunset_date = date(sunset.and_then(|policy| policy.date()));
        let links = links.join(", ");

        warn!(
            %api_version,
            %url,
            %deprecation_date,
            %sunset_date,
            %links,
            "API version {api_version} for {url} has been deprecated since {deprecation_date} and will sunset on \
             {sunset_date}. Additional information: {links}"
        );
    }

    async fn on_new_version(&self, context: &Context<'_>) {
        if !enabled!(Level::INFO) {
            return;
        }

        let sunset = context.sunset_policy();
        let mut links = Vec::new();

        if let Some(policy) = sunset {
            append(&mut links, policy.links());
        }

        let api_version = context.api_version();
        let new_api_version = context.newest_api_version().unwrap_or(api_version);
        let url = context.response().url().to_safe_url();
        let sunset_date = date(sunset.and_then(|policy| policy.date()));
        let links = links.join(", ");

        info!(
            %new_api_version,
            %api_version,
            %url,
            %sunset_date,
            %links,
            "API version {new_api_version} is now available for {url} ({api_version}) until {sunset_date}. Additional \
             information: {links}"
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;
    use std::time::{Duration, UNIX_EPOCH};

    #[rstest]
    #[case("<https://example.com/policy>; rel=\"sunset\"", "https://example.com/policy")]
    #[case(
        "<https://example.com/policy>; rel=\"sunset\"; title=\"Policy\"",
        "Policy: https://example.com/policy"
    )]
    #[case(
        "<https://example.com/policy>; rel=\"sunset\"; hreflang=\"en\"",
        "(en): https://example.com/policy"
    )]
    #[case(
        "<https://example.com/policy>; rel=\"sunset\"; title=\"Policy\"; hreflang=\"en\"; hreflang=\"es\"",
        "Policy (en,es): https://example.com/policy"
    )]
    fn append_should_format_link(#[case] link: &str, #[case] expected: &str) {
        // arrange
        let link: Link = link.parse().unwrap();
        let mut links = Vec::new();

        // act
        append(&mut links, &[link]);

        // assert
        assert_eq!(links, [expected]);
    }

    #[test]
    fn append_should_not_duplicate_links() {
        // arrange
        let link: Link = "<https://example.com/policy>; rel=\"deprecation sunset\""
            .parse()
            .unwrap();
        let mut links = Vec::new();

        // act
        append(&mut links, std::slice::from_ref(&link));
        append(&mut links, &[link]);

        // assert
        assert_eq!(links.len(), 1);
    }

    #[rstest]
    #[case(None, UNSPECIFIED)]
    #[case(Some(UNIX_EPOCH + Duration::from_secs(1_800_000_000)), "Fri, 15 Jan 2027 08:00:00 GMT")]
    fn date_should_format_http_date(#[case] value: Option<SystemTime>, #[case] expected: &str) {
        // arrange

        // act
        let text = date(value);

        // assert
        assert_eq!(text, expected);
    }
}
