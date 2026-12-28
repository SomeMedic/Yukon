#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AboutInfo {
    pub app_version: String,
    pub chromium_version: Option<String>,
    pub manual_build: Option<String>,
}

impl AboutInfo {
    const REPOSITORY: &'static str = "https://github.com/SomeMedic/Yukon";

    pub fn manual_status(build: &str) -> String {
        crate::i18n::tf(
            "Local build {build}. Install updates manually.",
            &[("build", build)],
        )
    }

    pub fn source_url(&self) -> String {
        if self.manual_build.is_some() {
            Self::REPOSITORY.to_owned()
        } else {
            format!("{}/tree/v{}", Self::REPOSITORY, self.app_version)
        }
    }

    pub fn links(&self) -> [(&'static str, String); 3] {
        let revision = if self.manual_build.is_some() {
            "main".to_owned()
        } else {
            format!("v{}", self.app_version)
        };
        let files = format!("{}/blob/{revision}", Self::REPOSITORY);
        [
            ("Source code", self.source_url()),
            ("License", format!("{files}/LICENSE")),
            ("Credits", format!("{files}/NOTICE")),
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateChannel {
    Stable,
    Nightly,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwitchPhase {
    Waiting,
    Checking,
    Found,
    UpToDate,
    NewerThanLatest,
    Failed,
    Downloading,
    Installing,
    Ready,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UpdaterReport {
    pub phase: SwitchPhase,
    pub channel: UpdateChannel,
    pub version: Option<String>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum UpdateStage {
    #[default]
    Available,
    Downloading {
        received: u64,
        total: Option<u64>,
    },
    Extracting {
        progress: Option<f32>,
    },
    Ready,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PendingUpdate {
    pub version: String,
    pub downloaded: bool,
    pub stage: UpdateStage,
}

impl PendingUpdate {
    pub fn available(version: impl Into<String>) -> Self {
        Self {
            version: version.into(),
            downloaded: false,
            stage: UpdateStage::Available,
        }
    }

    pub fn downloading(version: impl Into<String>, received: u64, total: Option<u64>) -> Self {
        Self {
            version: version.into(),
            downloaded: false,
            stage: UpdateStage::Downloading { received, total },
        }
    }

    pub fn extracting(version: impl Into<String>, progress: Option<f32>) -> Self {
        Self {
            version: version.into(),
            downloaded: false,
            stage: UpdateStage::Extracting {
                progress: progress
                    .filter(|p| p.is_finite())
                    .map(|p| p.clamp(0.0, 1.0)),
            },
        }
    }

    pub fn ready(version: impl Into<String>) -> Self {
        Self {
            version: version.into(),
            downloaded: true,
            stage: UpdateStage::Ready,
        }
    }

    pub fn progress(&self) -> Option<f32> {
        match self.stage {
            UpdateStage::Downloading {
                received,
                total: Some(total),
            } if total > 0 => Some((received as f32 / total as f32).clamp(0.0, 1.0)),
            UpdateStage::Extracting { progress } => progress
                .filter(|p| p.is_finite())
                .map(|p| p.clamp(0.0, 1.0)),
            _ => None,
        }
    }

    pub fn in_progress(&self) -> bool {
        matches!(
            self.stage,
            UpdateStage::Downloading { .. } | UpdateStage::Extracting { .. }
        )
    }
}
