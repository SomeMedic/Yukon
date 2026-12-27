use crate::coordinator::AppCoordinator;
use crate::page_world::{PageWorld, evaluate_in_world};
use std::time::Duration;
use yukon_engine::EngineTabId;
use yukon_state::TabId;
use yukon_state::model::PageEngine;
use yukon_ui::i18n;

const PLAYER: &str = include_str!("../../assets/video-document.js");
const WORLD: PageWorld = PageWorld {
    name: "yukon-video-document",
    deadline: Duration::from_secs(4),
};

fn video_path(address: &str) -> bool {
    let path = address.split(['?', '#']).next().unwrap_or_default();
    if !path
        .rsplit('/')
        .next()
        .is_some_and(|file| file.contains('.'))
    {
        return false;
    }
    let Ok(url) = url::Url::parse(address) else {
        return false;
    };
    matches!(url.scheme(), "file" | "http" | "https")
        && url
            .path()
            .rsplit('/')
            .next()
            .and_then(|file| file.rsplit_once('.'))
            .is_some_and(|(_, suffix)| {
                ["mp4", "m4v", "mov", "webm", "ogg", "ogv", "mkv"]
                    .iter()
                    .any(|ext| suffix.eq_ignore_ascii_case(ext))
            })
}

impl AppCoordinator {
    pub(crate) fn video_document_loaded(
        &self,
        tab: &TabId,
        engine_tab: EngineTabId,
        pending_url: Option<&str>,
    ) {
        let state = self.store.snapshot();
        let Some(listed) = state.tab(tab.as_str()) else {
            return;
        };
        if !video_path(pending_url.unwrap_or(&listed.url))
            || yukon_state::engines::tab_engine(&state, tab.as_str()) == PageEngine::Webkit
        {
            return;
        }
        let Some(engine) = self.engine() else {
            return;
        };
        let locale = i18n::resolve(state.settings.language, i18n::system_locale).tag();
        let code = format!("({PLAYER})({})", serde_json::json!(locale));
        self.spawn(async move {
            let _ = evaluate_in_world(engine.as_ref(), engine_tab, None, WORLD, &code).await;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standalone_video_uses_the_last_path_segment_and_an_allowed_scheme() {
        for allowed in [
            "https://example.org/tour.mp4?stream=1",
            "http://localhost:4100/summer.WEBM#t=12",
            "file:///tmp/Trip%202026.mov",
        ] {
            assert!(video_path(allowed), "{allowed}");
        }
        for rejected in [
            "data:video/mp4;base64,AAAA.mp4",
            "https://example.org/play?src=a.mp4",
            "https://example.org/trailer.webm/embed",
            "https://example.org/movie.mp4.html",
            "https://example.org/index.html#a.webm",
            "yukon://profile/movie.webm",
            "blob:https://example.org/file.mp4",
            "http://example.org/video",
            "broken.mov",
        ] {
            assert!(!video_path(rejected), "{rejected}");
        }
    }
}
