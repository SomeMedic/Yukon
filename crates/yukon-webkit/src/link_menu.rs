#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LinkCopy {
    pub url: String,
    pub removed_tracker: bool,
}

pub fn link_copy(address: &str) -> Option<LinkCopy> {
    if address.is_empty() {
        return None;
    }
    let report = yukon_state::omnibox::url::clean_url_report(address);
    Some(LinkCopy {
        url: report.url,
        removed_tracker: report.removed > 0,
    })
}

pub fn note_copied(copy: &LinkCopy) {
    yukon_telemetry::counts::count("url_copies_from_webkit_menu");
    if copy.removed_tracker {
        yukon_telemetry::counts::count("url_copies_cleaned");
    }
}

pub fn page_menu_link_copy(address: &str) -> Option<String> {
    let copy = link_copy(address)?;
    if copy.removed_tracker {
        yukon_telemetry::counts::count("url_copies_cleaned");
    }
    Some(copy.url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn copy_link_address_removes_trackers_and_says_so() {
        let copy = link_copy("https://shop.example/item?utm_source=news&id=7").expect("copy");
        assert!(!copy.url.contains("utm_source"), "{}", copy.url);
        assert!(copy.url.contains("id=7"));
        assert!(copy.removed_tracker);
        let plain = link_copy("https://shop.example/item?id=7").expect("copy");
        assert_eq!(plain.url, "https://shop.example/item?id=7");
        assert!(!plain.removed_tracker);
        assert_eq!(link_copy(""), None);
    }

    #[test]
    fn signed_links_and_cosmetic_changes_do_not_count_as_tracker_removals() {
        let signed = "https://shop.example/?utm_source=news&X-Amz-Signature=a%2Bb";
        let copy = link_copy(signed).unwrap();
        assert_eq!(copy.url, signed);
        assert!(!copy.removed_tracker);
        assert!(
            !link_copy("https://shop.example/?id=7&")
                .unwrap()
                .removed_tracker
        );
    }
}
