use super::*;

#[test]
fn retained_pieces_are_never_decoded_reserialized_or_sorted() {
    let source = "https://EXAMPLE.com:443/a%2fb?%55tM%5FSource=a+%2B&id=7&%66bclid=ad&id=%2f&v=rock+%20&flag&empty=&v=1=2&utm_source=x#review?utm_source=keep";
    let report = clean_url_report(source);
    assert_eq!(
        report.url,
        "https://EXAMPLE.com:443/a%2fb?id=7&id=%2f&v=rock+%20&flag&empty=&v=1=2#review?utm_source=keep"
    );
    assert_eq!(report.tags, ["utm_source", "fbclid"]);
    assert_eq!(report.removed, 3);
    assert!(!report.signed);
    assert_eq!(clean_url(&report.url), report.url);
}

#[test]
fn signature_names_protect_the_complete_original_in_any_position() {
    for name in [
        "SIG",
        "sign",
        "Signature",
        "oauth_signature",
        "x-amz-signature",
        "%58-Goog-Signature",
        "X-OSS-Signature",
        "hmac",
        "Key-Pair-Id",
        "q-signature",
        "hdnts",
        "midsig",
        "x-signature",
    ] {
        for query in [
            format!("utm_source=n&&{name}=abc%2F123&fbclid=1&"),
            format!("{name}=abc&gad_source=1#notes"),
            format!("gclid=9&{name}"),
        ] {
            let url = format!("https://files.example/archive.zip?{query}");
            let report = clean_url_report(&url);
            assert_eq!(report.url, url);
            assert!(report.signed);
            assert_eq!(report.removed, 0);
            assert!(report.tags.is_empty());
        }
    }
}

#[test]
fn preserve_content_selectors_and_ambiguous_names() {
    for (host, keep) in [
        ("instagram.com", "img_index=2"),
        ("open.spotify.com", "context=playlist"),
        ("amazon.de", "psc=1&_encoding=UTF8&content-id=67"),
        ("linkedin.com", "midtoken=token"),
        ("facebook.com", "share_url=https%3A%2F%2Ffb.example"),
        (
            "docs.example",
            "utm_easting=33&pk_id=3&pk_public=4&hsa_code=5",
        ),
        (
            "docs.example",
            "source=maps&ref=home&from=a&campaign=summer&tracking=number",
        ),
        ("youtu.be.example", "si=important"),
        ("exampleyoutube.com", "si=important"),
        ("x.com.invalid", "t=token"),
        ("example.test", "next=https%3A%2F%2Fexample%2F%3Fgclid%3Dx"),
    ] {
        let link = format!("https://{host}/?{keep}");
        assert_eq!(clean_url(&format!("{link}&utm_medium=ads")), link);
    }
}

#[test]
fn navigation_retains_its_separate_rules() {
    let url = "https://www.instagram.com/post/?img_index=3&igsh=abc&pk_object=sample";
    assert_eq!(navigation_url(url), "https://www.instagram.com/post/");
    assert_eq!(
        clean_url(url),
        "https://www.instagram.com/post/?img_index=3&pk_object=sample"
    );
    let new_tag = "https://news.example/read?ymclid=123";
    assert_eq!(clean_url(new_tag), "https://news.example/read");
    assert_eq!(navigation_url(new_tag), new_tag);
}

#[test]
fn campaign_tags_and_site_specific_rules_have_bounded_reports() {
    for tag in [
        "utm_source_platform",
        "pk_campaign",
        "mtm_kwd",
        "piwik_campaign",
        "matomo_medium",
        "hsa_acc",
        "stm_content",
        "gad_adgroupid",
    ] {
        let link = format!("https://news.example/story?{tag}=test#article");
        assert_eq!(clean_url(&link), "https://news.example/story#article");
    }
    for host in [
        "youtube.com",
        "www.youtube.com",
        "m.youtube.com.",
        "youtu.be",
    ] {
        let url = format!("https://{host}/watch?v=7&t=23");
        assert_eq!(clean_url(&format!("{url}&si=private")), url);
    }
    let report = clean_url_report("https://amazon.com/?pd_rd_personal=foo&pf_rd_name=hidden");
    assert_eq!(report.tags, ["pd_rd_*", "pf_rd_*"]);
    let query = TRACKING_PARAMS.join("&");
    let report = clean_url_report(&format!("https://example.test/?{query}"));
    assert_eq!(report.removed, TRACKING_PARAMS.len());
    assert_eq!(report.tags.len(), 12);
}

#[test]
fn leave_non_web_links_and_query_lookalikes_alone() {
    for url in [
        "file:///a?utm_source=keep",
        "chrome://settings/?utm_source=keep",
        "https://ok.example/path#fragment?utm_source=keep",
        "not a link?utm_source=keep",
        "https://ok.example/?q=gclid%3D1&name=fbclid&ut%ffm_source=y",
    ] {
        assert_eq!(clean_url(url), url);
    }
}
