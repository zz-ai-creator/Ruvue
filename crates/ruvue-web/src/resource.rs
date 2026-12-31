//! Package policy after CSS tokenization, distinct from general URL parsing.
use crate::urls::parse_record;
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
    let value = parse_record(
        input,
        if input.starts_with('/') {
            Some("asset:///")
        } else {
            None
        },
    )
    .map_err(|_| "Invalid asset URL")?;
    let prefix = if input.starts_with('/') {
        "/assets/"
    } else {
        "/"
    };
    let path = percent_encoding::percent_decode_str(
        value
            .pathname()
            .strip_prefix(prefix)
            .ok_or("Invalid asset path")?,
    )
    .decode_utf8()
    .map_err(|_| "Expected UTF-8")?;
    Ok(Cow::Owned(format!("@assets/{path}")))
}

/// Only authorized package keys and explicitly delegated URL schemes can reach a loader.
#[derive(Debug, PartialEq)]
pub enum Resource<'a> {
    Package(Cow<'a, str>),
    External(Cow<'a, str>),
}

pub fn resolve_resource(input: &str) -> Result<Resource<'_>, &'static str> {
    let key = asset_name(input)?;
    if key.is_empty() || key.contains('\\') || key.chars().any(char::is_control) {
        return Err("Invalid resource");
    }
    if !key.contains(':') {
        if key.starts_with('/') {
            return Err("Absolute paths are not resources");
        }
        return Ok(Resource::Package(key));
    }
    let (scheme, rest) = input.split_once("://").ok_or("Expected resource URL")?;
    if scheme.len() <= 1
        || input.chars().any(char::is_whitespace)
        || rest.starts_with(['/', '?', '#'])
        || rest.is_empty()
    {
        return Err("Expected resource authority");
    }
    let u = parse_record(input, None).map_err(|_| "Invalid resource URL")?;
    if u.protocol().len() != scheme.len() + 1
        || !u.username().is_empty()
        || !u.password().is_empty()
        || matches!(
            u.protocol(),
            "file:" | "asset:" | "data:" | "javascript:" | "blob:" | "about:"
        )
    {
        return Err("Unsupported resource URL");
    }
    Ok(Resource::External(if u.href() == input {
        Cow::Borrowed(input)
    } else {
        Cow::Owned(u.href().to_owned())
    }))
}

/// CSS token extraction only. The resulting address still requires resource authorization.
pub fn css_url(value: &str) -> Option<&str> {
    let value = value.trim();
    if !value.get(..4)?.eq_ignore_ascii_case("url(") {
        return None;
    }
    let body = value[4..].strip_suffix(')')?.trim();
    let key = if body.starts_with(['"', '\'']) {
        let q = body.chars().next()?;
        let s = body.strip_prefix(q)?.strip_suffix(q)?;
        if s.contains(q) {
            return None;
        }
        s
    } else {
        if body.contains(char::is_whitespace) || body.contains(['(', ')', '"', '\'']) {
            return None;
        }
        body
    };
    (!key.is_empty() && !key.contains('\\') && !key.chars().any(char::is_control)).then_some(key)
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
        assert!(parse_record("asset://other/x", None).is_ok());
        let external_image_url = |s| matches!(resolve_resource(s), Ok(Resource::External(_)));
        let raw = "HTTPS://EXAMPLE.org:443/a/../logo.png?q=1#part";
        assert_eq!(
            resolve_resource(raw).unwrap(),
            Resource::External(crate::Url::new(raw, None).unwrap().href().into())
        );
        for bad in [
            "https://a:b@host/x",
            "javascript://host/x",
            "data://host/x",
            "file:///a",
            "C://a",
            "https:///x",
            "//host/x",
            "asset:///../x",
        ] {
            assert!(resolve_resource(bad).is_err(), "{bad}");
        }
        assert_eq!(
            css_url("URL( 'asset:///a b.svg' )"),
            Some("asset:///a b.svg")
        );
        assert_eq!(css_url("url(a),url(b)"), None);
        assert!(!external_image_url("AsSeT://other/x"));
        assert!(!external_image_url(" file:///tmp/file"));
        assert!(external_image_url("custom://host/x"));
    }
}
