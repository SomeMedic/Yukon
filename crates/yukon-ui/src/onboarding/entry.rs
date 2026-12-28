use super::{Flow, Source, Step};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OnboardingRecord {
    pub mode: super::flow::SetupMode,
    pub completed: bool,
    pub step: Option<String>,
    pub source: Option<String>,
    pub preset: Option<String>,
}

pub(super) fn flow(record: Option<&OnboardingRecord>, picker: bool) -> Flow {
    let source = record
        .and_then(|r| r.source.as_deref())
        .and_then(Source::from_key);
    let preset = record
        .and_then(|r| r.preset.as_deref())
        .and_then(Source::from_key);
    let mut flow = match record {
        Some(saved) if saved.completed => Flow::redo(source, preset),
        Some(saved) if saved.step.is_some() => Flow::resume(
            saved.step.as_deref().and_then(Step::from_key),
            source,
            preset,
        ),
        _ => Flow::new(),
    };
    if let Some(saved) = record.filter(|saved| !saved.completed) {
        flow.mode = saved.mode;
    }
    if picker && flow.step == Step::Intro {
        flow.step = Step::Welcome;
    }
    flow
}

impl Step {
    pub const fn key(self) -> &'static str {
        match self {
            Step::Intro => "intro",
            Step::Welcome => "welcome",
            Step::Source => "source",
            Step::Layout => "layout",
            Step::Tabs => "tabs",
            Step::Look => "look",
            Step::SearchPrivacy => "searchPrivacy",
            Step::Pins => "pins",
            Step::Home => "home",
            Step::Plugins => "plugins",
            Step::Outro => "outro",
        }
    }

    pub fn from_key(key: &str) -> Option<Step> {
        Step::ALL.into_iter().find(|step| step.key() == key)
    }
}

#[cfg(test)]
mod tests {
    use super::super::flow::SetupMode;
    use super::*;

    #[test]
    fn the_handoff_opens_the_picker_once_and_preserves_redo_choices() {
        let mut saved = OnboardingRecord {
            completed: true,
            mode: SetupMode::Custom,
            step: Some(Step::Outro.key().into()),
            source: Some(Source::Chrome.key().into()),
            preset: Some(Source::Chrome.key().into()),
        };
        let redo = flow(Some(&saved), true);
        assert_eq!(redo.step, Step::Welcome);
        assert!(redo.redo);
        assert_eq!(redo.mode, SetupMode::Quick);
        assert_eq!(redo.source, Some(Source::Chrome));
        assert_eq!(redo.preset, Source::Chrome);
        assert!(!redo.prefill_preset);
        assert_eq!(flow(None, true).step, Step::Welcome);
        saved.completed = false;
        assert_eq!(flow(Some(&saved), true).mode, SetupMode::Custom);
        saved.step = Some(Step::Pins.key().into());
        assert_eq!(flow(Some(&saved), true).step, Step::Pins);
    }
}
