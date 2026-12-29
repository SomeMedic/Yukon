use std::sync::Arc;

use gpui::RenderImage;
use yukon_state::ProfileId;

use super::MockUiHost;
use crate::primitives::favicon::SiteIcons;

impl MockUiHost {
    pub fn set_pinned_backdrop(&self, image: Option<Arc<RenderImage>>) {
        self.recorded.lock().backdrop = image;
    }

    pub fn retire_backdrop(&self, image: Arc<RenderImage>) {
        self.recorded.lock().retired_backdrops.push(image);
    }

    pub fn retired_backdrops_left(&self) -> usize {
        self.recorded.lock().retired_backdrops.len()
    }

    pub fn pinned_backdrop_warms(&self) -> Vec<(crate::primitives::favicon::Favicon, bool)> {
        self.recorded.lock().backdrop_warms.clone()
    }

    pub fn pinned_backdrop_asks(
        &self,
    ) -> Vec<(
        crate::primitives::favicon::Favicon,
        crate::host::PinnedBackdrop,
    )> {
        self.recorded.lock().backdrop_asks.clone()
    }

    pub fn set_favicon_inker(&self, url: &str, inker: crate::primitives::favicon::FaviconInker) {
        self.recorded.lock().inkers.insert(url.to_owned(), inker);
    }

    pub fn set_favicon_image(&self, url: &str, image: Arc<RenderImage>) {
        self.recorded.lock().favicons.insert(url.to_owned(), image);
    }

    pub fn set_page_favicon(&self, page: &str, image: Arc<RenderImage>) {
        self.recorded
            .lock()
            .page_favicons
            .insert(page.to_owned(), image);
    }

    pub fn set_page_favicon_address(&self, page: &str, icon: &str) {
        let (page, icon) = (page.to_owned(), icon.to_owned());
        let mut recorded = self.recorded.lock();
        recorded.page_favicon_addresses.insert(page, icon);
    }
}

impl SiteIcons for MockUiHost {
    fn page_favicon_at(&self, _: &ProfileId, page: &str, icon: &str) -> Option<Arc<RenderImage>> {
        let recorded = self.recorded.lock();
        let address = recorded.page_favicon_addresses.get(page);
        let image = recorded.page_favicons.get(page)?;
        address
            .is_none_or(|address| address == icon)
            .then(|| Arc::clone(image))
    }
}
