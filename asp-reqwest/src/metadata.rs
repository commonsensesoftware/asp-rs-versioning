use api_versioning::ApiVersion;
use api_versioning::headers::{DEPRECATION, Deprecation, LINK, Link, SUNSET, Sunset};
use api_versioning::policy::{DeprecationPolicy, Policy, SunsetPolicy};
use http::{HeaderMap, Uri};
use reqwest::Url;
use std::collections::HashMap;
use std::time::SystemTime;

/// Reads the distinct API versions in the named HTTP header, in ascending order.
///
/// # Remarks
///
/// The HTTP header may be single-valued, multi-valued, or appear multiple times. Values that are not valid API
/// versions are ignored.
pub(crate) fn api_versions(headers: &HeaderMap, name: &str) -> Vec<ApiVersion<'static>> {
    let mut versions: Vec<_> = headers
        .get_all(name)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .flat_map(|text| text.split(','))
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .filter_map(|text| ApiVersion::parse(text).ok().map(|version| version.to_owned()))
        .collect();

    versions.sort_by(ApiVersion::total_cmp);
    versions.dedup();
    versions
}

/// Reads all of the valid links in all of the `link` HTTP headers.
fn links(headers: &HeaderMap) -> impl Iterator<Item = Link> + '_ {
    headers
        .get_all(LINK)
        .iter()
        .filter_map(|value| value.to_str().ok())
        .filter_map(|text| Link::parse_all(text).ok())
        .flatten()
}

/// Determines whether the link has the relation type, which may be one of several space-separated relation types.
fn has_rel(link: &Link, rel: &str) -> bool {
    link.rel()
        .split_ascii_whitespace()
        .any(|value| value.eq_ignore_ascii_case(rel))
}

/// Resolves a link target against the base URL, which is the target itself when it is already absolute.
fn resolve(base: &Url, target: &Uri) -> Option<Url> {
    base.join(&target.to_string()).ok()
}

/// Creates a policy from its date and links, if there is either.
///
/// # Remarks
///
/// Relative link targets are resolved against the base URL. A link target that cannot be resolved is left unchanged.
fn policy<P: Policy + From<SystemTime>>(
    date: Option<SystemTime>,
    headers: &HeaderMap,
    base: &Url,
    rel: &str,
) -> Option<P> {
    let mut policy = date.map(P::from);

    for mut link in links(headers).filter(|link| has_rel(link, rel)) {
        if let Some(url) = resolve(base, link.target())
            && let Ok(target) = Uri::try_from(url.as_str())
        {
            link.set_target(target);
        }

        policy.get_or_insert_default().add_link(link);
    }

    policy
}

/// Reads the deprecation policy, which uses the earliest date in the `deprecation` HTTP headers.
pub(crate) fn deprecation_policy(headers: &HeaderMap, base: &Url) -> Option<DeprecationPolicy> {
    let date = headers
        .get_all(DEPRECATION)
        .iter()
        .filter_map(|value| Deprecation::try_from(value).ok())
        .map(SystemTime::from)
        .min();

    policy(date, headers, base, "deprecation")
}

/// Reads the sunset policy, which uses the latest date in the `sunset` HTTP headers.
pub(crate) fn sunset_policy(headers: &HeaderMap, base: &Url) -> Option<SunsetPolicy> {
    let date = headers
        .get_all(SUNSET)
        .iter()
        .filter_map(|value| Sunset::try_from(value).ok())
        .map(SystemTime::from)
        .max();

    policy(date, headers, base, "sunset")
}

/// Reads the URLs of the OpenAPI documents by API version.
///
/// # Remarks
///
/// An OpenAPI document is linked with the `openapi` or `swagger` relation type. The API version of the document is the
/// value of the `api-version` link extension. A document without a valid API version uses the
/// [neutral](ApiVersion::NEUTRAL) API version. Relative URLs are resolved against the base URL.
pub(crate) fn openapi_links(headers: &HeaderMap, base: &Url) -> HashMap<ApiVersion<'static>, Url> {
    let mut urls = HashMap::new();

    for link in links(headers).filter(|link| has_rel(link, "openapi") || has_rel(link, "swagger")) {
        let Some(url) = resolve(base, link.target()) else {
            continue;
        };
        let version = link
            .extensions()
            .get("api-version")
            .and_then(|value| ApiVersion::parse(value).ok())
            .map_or(ApiVersion::NEUTRAL, |version| version.to_owned());

        urls.insert(version, url);
    }

    urls
}

#[cfg(test)]
mod tests {
    use super::*;
    use api_versioning::api_version;
    use http::HeaderValue;
    use rstest::rstest;
    use std::time::{Duration, UNIX_EPOCH};

    fn new_headers(headers: &[(&'static str, &'static str)]) -> HeaderMap {
        let mut map = HeaderMap::new();

        for (name, value) in headers {
            map.append(*name, HeaderValue::from_static(value));
        }

        map
    }

    fn seconds(value: u64) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(value)
    }

    fn base() -> Url {
        Url::parse("https://localhost/api/orders").unwrap()
    }

    #[rstest]
    #[case("</policies/sunset>", "https://localhost/policies/sunset")]
    #[case("<policy>", "https://localhost/api/policy")]
    #[case("<https://example.com/policy>", "https://example.com/policy")]
    fn sunset_policy_should_resolve_link_targets(#[case] target: &str, #[case] expected: &str) {
        // arrange
        let link = format!("{target}; rel=\"sunset\"; title=\"Policy\"; type=\"text/html\"");
        let mut headers = HeaderMap::new();

        headers.append(LINK, HeaderValue::try_from(link).unwrap());

        // act
        let policy = sunset_policy(&headers, &base()).unwrap();

        // assert
        let link = &policy.links()[0];
        assert_eq!(link.target(), expected);
        assert_eq!(link.title, "Policy");
        assert_eq!(link.media_type, "text/html");
    }

    #[rstest]
    #[case(&[], &[])]
    #[case(&[("api-supported-versions", "1.0")], &[api_version!(1.0)])]
    #[case(&[("api-supported-versions", "2.0, 1.0")], &[api_version!(1.0), api_version!(2.0)])]
    #[case(&[("api-supported-versions", "2.0"), ("api-supported-versions", "1.0")], &[api_version!(1.0), api_version!(2.0)])]
    #[case(&[("api-supported-versions", "1.0, 1.0,2.0")], &[api_version!(1.0), api_version!(2.0)])]
    #[case(&[("api-supported-versions", "1.0, ,invalid, 2026-10-25")], &[api_version!(1.0), api_version!(2026-10-25)])]
    #[case(&[("api-deprecated-versions", "1.0")], &[])]
    fn api_versions_should_return_distinct_sorted_versions(
        #[case] headers: &[(&'static str, &'static str)],
        #[case] expected: &[ApiVersion<'static>],
    ) {
        // arrange
        let headers = new_headers(headers);

        // act
        let versions = api_versions(&headers, "api-supported-versions");

        // assert
        assert_eq!(versions, expected);
    }

    #[test]
    fn deprecation_policy_should_use_earliest_date() {
        // arrange
        let headers = new_headers(&[("deprecation", "@1800000000"), ("deprecation", "@1700000000")]);

        // act
        let policy = deprecation_policy(&headers, &base()).unwrap();

        // assert
        assert_eq!(policy.date(), Some(seconds(1_700_000_000)));
        assert!(policy.links().is_empty());
    }

    #[test]
    fn deprecation_policy_should_include_links() {
        // arrange
        let headers = new_headers(&[
            ("deprecation", "@1700000000"),
            (
                "link",
                "<https://example.com/deprecation>; rel=\"deprecation\", <https://example.com/sunset>; rel=\"sunset\"",
            ),
            ("link", "<https://example.com/policy>; rel=\"Deprecation sunset\""),
        ]);

        // act
        let policy = deprecation_policy(&headers, &base()).unwrap();

        // assert
        let targets: Vec<_> = policy.links().iter().map(|link| link.target().to_string()).collect();
        assert_eq!(
            targets,
            ["https://example.com/deprecation", "https://example.com/policy"]
        );
    }

    #[test]
    fn deprecation_policy_should_be_created_from_links_only() {
        // arrange
        let headers = new_headers(&[("link", "<https://example.com/deprecation>; rel=\"deprecation\"")]);

        // act
        let policy = deprecation_policy(&headers, &base()).unwrap();

        // assert
        assert_eq!(policy.date(), None);
        assert_eq!(policy.links().len(), 1);
    }

    #[rstest]
    #[case(&[])]
    #[case(&[("deprecation", "invalid")])]
    #[case(&[("link", "<https://example.com/sunset>; rel=\"sunset\"")])]
    fn deprecation_policy_should_return_none_without_date_or_links(#[case] headers: &[(&'static str, &'static str)]) {
        // arrange
        let headers = new_headers(headers);

        // act
        let policy = deprecation_policy(&headers, &base());

        // assert
        assert!(policy.is_none());
    }

    #[test]
    fn sunset_policy_should_use_latest_date() {
        // arrange
        let headers = new_headers(&[
            ("sunset", "Tue, 14 Nov 2023 22:13:20 GMT"),
            ("sunset", "Fri, 15 Jan 2027 08:00:00 GMT"),
            ("link", "<https://example.com/sunset>; rel=\"sunset\""),
        ]);

        // act
        let policy = sunset_policy(&headers, &base()).unwrap();

        // assert
        assert_eq!(policy.date(), Some(seconds(1_800_000_000)));
        assert_eq!(policy.links()[0].target(), "https://example.com/sunset");
    }

    #[test]
    fn sunset_policy_should_return_none_without_date_or_links() {
        // arrange
        let headers = new_headers(&[("deprecation", "@1700000000")]);

        // act
        let policy = sunset_policy(&headers, &base());

        // assert
        assert!(policy.is_none());
    }

    #[test]
    fn openapi_links_should_map_urls_by_api_version() {
        // arrange
        let base = Url::parse("https://localhost/api/orders").unwrap();
        let headers = new_headers(&[
            (
                "link",
                "</openapi/v1.json>; rel=\"openapi\"; type=\"application/json\"; api-version=\"1.0\", \
                 <https://example.com/v2.json>; rel=\"swagger\"; api-version=\"2.0\"",
            ),
            ("link", "<https://example.com/policy>; rel=\"sunset\""),
            ("link", "<v3.json>; rel=\"OpenAPI\"; Api-Version=\"3.0\""),
        ]);

        // act
        let urls = openapi_links(&headers, &base);

        // assert
        assert_eq!(urls.len(), 3);
        assert_eq!(urls[&api_version!(1.0)].as_str(), "https://localhost/openapi/v1.json");
        assert_eq!(urls[&api_version!(2.0)].as_str(), "https://example.com/v2.json");
        assert_eq!(urls[&api_version!(3.0)].as_str(), "https://localhost/api/v3.json");
    }

    #[rstest]
    #[case("</openapi.json>; rel=\"openapi\"")]
    #[case("</openapi.json>; rel=\"openapi\"; api-version=\"invalid\"")]
    fn openapi_links_should_use_neutral_version_without_valid_api_version(#[case] link: &'static str) {
        // arrange
        let base = Url::parse("https://localhost/").unwrap();
        let headers = new_headers(&[("link", link)]);

        // act
        let urls = openapi_links(&headers, &base);

        // assert
        assert_eq!(urls[&ApiVersion::NEUTRAL].as_str(), "https://localhost/openapi.json");
    }
}
