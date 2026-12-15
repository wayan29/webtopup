use std::{
    borrow::Cow,
    collections::{HashMap, HashSet},
};

pub fn sanitize_product_description(input: &str) -> String {
    let mut builder = ammonia::Builder::default();
    builder
        .tags(HashSet::from([
            "p", "br", "ul", "ol", "li", "strong", "b", "em", "i", "a",
        ]))
        .tag_attributes(HashMap::from([("a", HashSet::from(["href"]))]))
        .generic_attributes(HashSet::new())
        .url_schemes(HashSet::from(["https"]))
        .url_relative(ammonia::UrlRelative::Deny)
        .link_rel(Some("noopener noreferrer"))
        .attribute_filter(|element, attribute, value| {
            if element != "a" || attribute != "href" {
                return Some(Cow::Borrowed(value));
            }
            if value
                .bytes()
                .any(|byte| byte.is_ascii_control() || byte == b'\\')
            {
                return None;
            }
            let parsed = url::Url::parse(value).ok()?;
            if parsed.scheme() == "https"
                && parsed.host_str().is_some()
                && value.starts_with("https://")
            {
                Some(Cow::Borrowed(value))
            } else {
                None
            }
        });
    builder.clean(input).to_string()
}

#[cfg(test)]
mod tests {
    use super::sanitize_product_description as sanitize;

    #[test]
    fn preserves_only_approved_formatting() {
        assert_eq!(
            sanitize("<p>Text <strong>bold</strong><script>alert(1)</script></p>"),
            "<p>Text <strong>bold</strong></p>"
        );
    }

    #[test]
    fn removes_dangerous_elements_and_attributes() {
        let result=sanitize("<img src=x onerror=alert(1)><svg onload=alert(1)></svg><a href=javascript:alert(1) onclick=x>link</a>");
        assert!(!result.contains("<img"));
        assert!(!result.contains("<svg"));
        assert!(!result.contains("javascript:"));
        assert!(!result.contains("onclick"));
    }

    #[test]
    fn allows_only_absolute_https_links() {
        assert_eq!(
            sanitize("<a href=\"https://example.test/path\">safe</a>"),
            "<a href=\"https://example.test/path\" rel=\"noopener noreferrer\">safe</a>"
        );
        for url in [
            "http://example.test",
            "//example.test",
            "javascript:alert(1)",
            "https:example.test",
            "https://example.test\\\\evil",
        ] {
            let input = format!("<a href=\"{url}\">x</a>");
            assert!(!sanitize(&input).contains("href="));
        }
    }
}
