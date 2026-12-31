//! Package policy after CSS tokenization, distinct from general URL parsing.
use parsec_url::Url;
use std::borrow::Cow;

/// Normalize package-root URL spellings only. Native package keys are already decoded.
#[doc(hidden)]
pub fn asset_name(input: &str) -> Result<Cow<'_, str>, &'static str> {
    let raw = if let Some(path) = input.strip_prefix("/assets/") {
        path
    } else if input
        .get(..6)
        .is_some_and(|s| s.eq_ignore_ascii_case("asset:"))
    {
        input[6..]
            .strip_prefix("///")
            .ok_or("Expected asset:/// with no host")?
    } else {
        return Ok(Cow::Borrowed(input));
    };
    if raw.contains(['\\', '?', '#', ':'])
        || raw.chars().any(char::is_control)
        || raw.trim_end() != raw
        || raw.split('/').any(|x| x.is_empty())
    {
        return Err("Invalid package URL");
    }
    // Reject ambiguous escapes before the URL parser can erase a dot segment.
    for segment in raw.split('/') {
        for (i, _) in segment.match_indices('%') {
            if !segment
                .as_bytes()
                .get(i + 1..i + 3)
                .is_some_and(|s| s.iter().all(u8::is_ascii_hexdigit))
            {
                return Err("Invalid percent escape");
            }
        }
        let name = percent_encoding::percent_decode_str(segment)
            .decode_utf8()
            .map_err(|_| "Expected UTF-8")?;
        if name.ends_with([' ', '.'])
            || name.contains(['/', '\\', ':', '%', '?', '#'])
            || name.chars().any(char::is_control)
        {
            return Err("Unsafe package segment");
        }
    }
    let value = Url::parse(&format!("asset:///{raw}")).map_err(|_| "Invalid asset URL")?;
    let path = percent_encoding::percent_decode_str(&value.pathname()[1..])
        .decode_utf8()
        .map_err(|_| "Expected UTF-8")?;
    Ok(Cow::Owned(format!("@assets/{path}")))
}

/// A failed package lookup must never be retried through the application transport.
#[doc(hidden)]
pub fn external_image_url(input: &str) -> bool {
    let Some((scheme, _)) = input.split_once("://") else {
        return false;
    };
    scheme.len() > 1
        && !input.contains('\\')
        && !input.chars().any(|c| c.is_control() || c.is_whitespace())
        && Url::parse(input).is_ok_and(|u| {
            u.protocol().len() == scheme.len() + 1
                && u.username().is_empty()
                && u.password().is_empty()
                && !matches!(u.protocol(), "file:" | "asset:" | "data:")
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn policy_is_separate_from_url_parsing() {
        for name in [
            "asset:///fonts/A%20B.ttf",
            "/assets/fonts/A B.ttf",
            "ASSET:///fonts/A%20B.ttf",
        ] {
            assert_eq!(asset_name(name).unwrap(), "@assets/fonts/A B.ttf");
        }
        for name in [
            "asset://host/a",
            "asset:////a",
            "asset:///../x",
            "asset:///%2e%2e/x",
            "/assets/%252e/a",
            "/assets/a%2fb",
            "/assets/x%5Cy",
            "/assets/%00a",
            "/assets/a?x",
            "/assets/%zz",
            "/assets/c:/x",
            "/assets/a#x",
        ] {
            assert!(asset_name(name).is_err(), "{name}")
        }
        assert!(Url::parse("asset://other/x").is_ok());
        assert!(!external_image_url("AsSeT://other/x"));
        assert!(!external_image_url(" file:///tmp/file"));
        assert!(external_image_url("custom://host/x"));
    }
}
