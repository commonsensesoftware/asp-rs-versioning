use reqwest::Url;

/// Provides extension methods for [Url].
pub trait UrlExt {
    /// Returns the current [URL](Url) in a safe format.
    ///
    /// # Remarks
    ///
    /// A safe URL is suitable for errors and diagnostics, such as tracing, because it does not contain extraneous
    /// information that might be sensitive. The username, password, query, and fragment are removed.
    fn to_safe_url(&self) -> Url;
}

impl UrlExt for Url {
    fn to_safe_url(&self) -> Url {
        // a URL that cannot have credentials, such as 'data:', has none to remove
        let mut url = self.clone();
        let _ = url.set_username("");
        let _ = url.set_password(None);

        url.set_query(None);
        url.set_fragment(None);
        url
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rstest::rstest;

    #[rstest]
    #[case("https://localhost/api/orders", "https://localhost/api/orders")]
    #[case("https://localhost/api/orders?api-version=1.0", "https://localhost/api/orders")]
    #[case("https://localhost/api/orders?token=secret#top", "https://localhost/api/orders")]
    #[case("https://localhost:8443/api/orders#top", "https://localhost:8443/api/orders")]
    #[case("https://user:secret@localhost/api/orders", "https://localhost/api/orders")]
    #[case("https://user@localhost/api/orders", "https://localhost/api/orders")]
    #[case("https://localhost/v1/orders/42", "https://localhost/v1/orders/42")]
    #[case("data:text/plain,hello", "data:text/plain,hello")]
    fn to_safe_url_should_remove_extraneous_information(#[case] url: &str, #[case] expected: &str) {
        // arrange
        let url = Url::parse(url).unwrap();

        // act
        let safe = url.to_safe_url();

        // assert
        assert_eq!(safe.as_str(), expected);
    }
}
