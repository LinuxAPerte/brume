//! Removes from addresses the parameters that only serve to follow people from site to site.

use url::Url;

/// Parameters removed whatever the site. Names used by sites for something else are left out.
pub const TRACKING_PARAMETERS: &[&str] = &[
    "__hsfp",
    "__hssc",
    "__hstc",
    "__s",
    "_ga",
    "_gl",
    "_hsenc",
    "_hsmi",
    "_kx",
    "_openstat",
    "dclid",
    "epik",
    "fb_action_ids",
    "fb_action_types",
    "fb_comment_id",
    "fb_ref",
    "fb_source",
    "fbclid",
    "gad_source",
    "gbraid",
    "gclid",
    "gclsrc",
    "guce_referrer",
    "guce_referrer_sig",
    "hsCtaTracking",
    "igsh",
    "igshid",
    "li_fat_id",
    "mc_cid",
    "mc_eid",
    "mkt_tok",
    "ml_subscriber",
    "ml_subscriber_hash",
    "msclkid",
    "oly_anon_id",
    "oly_enc_id",
    "rb_clickid",
    "s_cid",
    "ScCid",
    "srsltid",
    "ttclid",
    "twclid",
    "vero_conv",
    "vero_id",
    "wbraid",
    "wickedid",
    "yclid",
    "ysclid",
];

/// Every parameter starting with this is removed.
pub const TRACKING_PREFIX: &str = "utm_";

fn is_tracking(parameter: &str) -> bool {
    let name = parameter.split('=').next().unwrap_or_default();
    name.starts_with(TRACKING_PREFIX) || TRACKING_PARAMETERS.contains(&name)
}

/// Returns the address without its tracking parameters. The rest is kept as it was written.
pub fn clean(url: &Url) -> Url {
    let mut cleaned = url.clone();
    let Some(query) = url.query() else {
        return cleaned;
    };
    if !matches!(url.scheme(), "http" | "https") || !query.split('&').any(is_tracking) {
        return cleaned;
    }
    let kept: Vec<_> = query
        .split('&')
        .filter(|parameter| !is_tracking(parameter))
        .collect();
    let kept = kept.join("&");
    cleaned.set_query((!kept.is_empty()).then_some(&kept));
    cleaned
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cleaned(url: &str) -> String {
        clean(&Url::parse(url).unwrap()).into()
    }

    #[test]
    fn removes_tracking_parameters() {
        assert_eq!(
            cleaned("https://example.com/a?utm_source=x&id=3&fbclid=abc&utm_whatever=1#top"),
            "https://example.com/a?id=3#top"
        );
        assert_eq!(
            cleaned("https://example.com/?gclid=1"),
            "https://example.com/"
        );
        assert_eq!(
            cleaned("https://example.com/?msclkid"),
            "https://example.com/"
        );
    }

    #[test]
    fn keeps_everything_else_untouched() {
        for url in [
            "https://example.com/",
            "https://example.com/?",
            "https://example.com/?q=utm_source%3Dx&b=%20+a&b=&c",
            "https://example.com/?myutm_source=1&gclid2=3",
            "https://example.com/fbclid=1",
        ] {
            assert_eq!(cleaned(url), url);
        }
    }

    #[test]
    fn keeps_the_encoding_of_the_other_parameters() {
        assert_eq!(
            cleaned("https://example.com/?a=%2F&utm_id=1&b=c+d&a=%C3%A9"),
            "https://example.com/?a=%2F&b=c+d&a=%C3%A9"
        );
    }
}
