use std::collections::HashMap;

use yukon_state::{ProfileId, TabId, WindowId};
use yukon_ui::i18n::t;

use super::{Origin, Panel, Row, Tool, shot, timeline, valid};
use crate::coordinator::AppCoordinator;
use crate::counted::prepare_in_background;
use pixels::{Difference, Image};

mod capture;
mod panel;
mod pixels;
#[cfg(test)]
mod tests;

const MEMORY: usize = 64 * 1024 * 1024;
const PROFILES: usize = 4;

#[derive(Clone)]
struct Sample {
    tab: TabId,
    host: String,
    image: Image,
}

#[derive(Clone)]
struct Comparison {
    after: Sample,
    changes: Difference,
}

#[derive(Clone)]
struct Record {
    revision: u64,
    before: Sample,
    comparison: Option<Comparison>,
}

impl Record {
    fn bytes(&self) -> usize {
        self.before.image.bgra.len()
            + self.comparison.as_ref().map_or(0, |pair| {
                pair.after.image.bgra.len() + pair.changes.image.bgra.len()
            })
    }

    fn exact(&self) -> bool {
        self.comparison
            .as_ref()
            .is_some_and(|pair| pair.changes.exact)
    }
}

struct Return {
    origin: Origin,
    id: u64,
    error: Option<Error>,
}

impl Return {
    fn matches(&self, origin: &Origin) -> bool {
        self.origin.tab == origin.tab
            && self.origin.window == origin.window
            && self.origin.profile == origin.profile
    }
}

#[derive(Default)]
pub(super) struct State {
    records: HashMap<ProfileId, Record>,
    serial: u64,
    busy: Option<(ProfileId, u64)>,
    pending: Option<Return>,
}

impl State {
    fn save(&mut self, profile: &ProfileId, item: Record) {
        self.records.insert(profile.clone(), item);
        while self.records.len() > PROFILES
            || self.records.values().map(Record::bytes).sum::<usize>() > MEMORY
        {
            let Some(oldest) = self
                .records
                .iter()
                .min_by_key(|(_, r)| r.revision)
                .map(|(id, _)| id.clone())
            else {
                break;
            };
            self.records.remove(&oldest);
        }
    }

    fn acknowledge(&mut self, origin: &Origin) -> Option<Error> {
        self.pending
            .take_if(|pending| pending.matches(origin))?
            .error
    }
}

pub(super) fn clear(state: &mut State, remove: impl Fn(&ProfileId) -> bool) {
    state.records.retain(|profile, _| !remove(profile));
    state
        .pending
        .take_if(|pending| remove(&pending.origin.profile));
    state.busy.take_if(|(profile, _)| remove(profile));
}

pub(super) fn resume(app: &AppCoordinator, origin: &Origin) -> u64 {
    app.fieldkit
        .diff
        .lock()
        .pending
        .as_ref()
        .filter(|pending| pending.matches(origin))
        .map_or(0, |pending| pending.id)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Error {
    Busy,
    Changed,
    Failed,
    Size(u32, u32),
}

async fn process(
    app: &AppCoordinator,
    revision: u64,
    saved: Option<Record>,
    capture: Option<(TabId, String, yukon_engine::CaptureFrame)>,
) -> Result<Record, Error> {
    prepare_in_background(app.background_executor.get(), "visual-diff", move || {
        let toggle = capture.is_none();
        let sample = match capture {
            Some((tab, host, frame)) => {
                let image = Image::from_frame(frame.width, frame.height, frame.bgra)
                    .ok_or(Error::Failed)?;
                Sample { tab, host, image }
            }
            None => saved
                .as_ref()
                .and_then(|s| s.comparison.as_ref())
                .map(|c| c.after.clone())
                .ok_or(Error::Changed)?,
        };
        let Some(old) = saved else {
            return Ok(Record {
                revision,
                before: sample,
                comparison: None,
            });
        };
        let exact = old.exact() != toggle;
        let before = old.before;
        let (w, h) = before.image.source;
        let changes = before
            .image
            .compare(&sample.image, exact)
            .ok_or(Error::Size(w, h))?;
        Ok(Record {
            revision,
            before,
            comparison: Some(Comparison {
                after: sample,
                changes,
            }),
        })
    })
    .await
    .unwrap_or(Err(Error::Failed))
}

async fn act(app: &AppCoordinator, origin: &Origin, action: &str) -> Result<(), Error> {
    let (kind, args) = action.split_once('/').ok_or(Error::Changed)?;
    let (revision, key) = args.split_once('/').unwrap_or((args, ""));
    let revision = revision.parse::<u64>().map_err(|_| Error::Changed)?;
    let profile = &origin.profile;
    let (id, saved) = {
        let mut state = app.fieldkit.diff.lock();
        if state.busy.is_some() {
            return Err(Error::Busy);
        }
        let current = state.records.get(profile);
        if revision != current.map_or(0, |item| item.revision) {
            return Err(Error::Changed);
        }
        let saved = current.cloned();
        state.serial = state.serial.wrapping_add(1).max(1);
        let id = state.serial;
        match kind {
            "reset" if saved.is_some() && key.is_empty() => {
                state.records.remove(profile);
                return Ok(());
            }
            "promote" if key.is_empty() => {
                let pair = saved.and_then(|s| s.comparison).ok_or(Error::Changed)?;
                state.save(
                    profile,
                    Record {
                        revision: id,
                        before: pair.after,
                        comparison: None,
                    },
                );
                return Ok(());
            }
            "threshold"
                if key.is_empty() && saved.as_ref().is_some_and(|s| s.comparison.is_some()) => {}
            "baseline" | "compare"
                if !key.is_empty() && (kind == "baseline" || saved.is_some()) => {}
            _ => return Err(Error::Changed),
        }
        state.busy = Some((profile.clone(), id));
        (id, saved)
    };
    let generation = app.fieldkit.generation();
    let flight = key
        .parse()
        .ok()
        .and_then(|key| capture::Flight::start(app, origin, key));
    let result = match &flight {
        Some(page) => match page.take(app).await {
            Ok(frame) => {
                process(
                    app,
                    id,
                    if kind == "compare" { saved } else { None },
                    Some(frame),
                )
                .await
            }
            Err(error) => Err(error),
        },
        None if kind == "threshold" => process(app, id, saved, None).await,
        None => Err(Error::Changed),
    };
    let still_here = flight.as_ref().map_or_else(
        || valid(&app.shown_state(), origin),
        |page| page.current(app),
    );
    let error = result.as_ref().err().copied();
    {
        let mut state = app.fieldkit.diff.lock();
        if state
            .busy
            .take_if(|(_, operation)| *operation == id)
            .is_none()
            || !still_here
            || app.fieldkit.generation() != generation
        {
            return Err(Error::Changed);
        }
        if let Ok(item) = result {
            state.save(profile, item);
        }
        if flight.is_some() {
            state.pending = Some(Return {
                origin: origin.clone(),
                id,
                error,
            });
        }
    }
    if let Some(page) = flight
        && !page.restore(app)
    {
        app.fieldkit
            .diff
            .lock()
            .pending
            .take_if(|pending| pending.id == id);
        return Err(Error::Changed);
    }
    error.map_or(Ok(()), Err)
}

pub(super) async fn run(
    app: &AppCoordinator,
    window: &WindowId,
    profile: &ProfileId,
    tool: Tool,
    action: &str,
    _input: &str,
) -> Panel {
    let browser = app.shown_state();
    let Some(tab) = browser.active_tab(window.as_str()) else {
        return Panel::default();
    };
    let origin = Origin {
        tab: tab.id.clone(),
        window: window.clone(),
        profile: profile.clone(),
    };
    if tool != Tool::Diff || !valid(&browser, &origin) {
        return Panel::default();
    }
    let mut error = app.fieldkit.diff.lock().acknowledge(&origin);
    let start = action.strip_prefix("list/").and_then(|s| s.parse().ok());
    if !action.is_empty() && start.is_none() {
        error = act(app, &origin, action).await.err();
    }
    if !valid(&app.shown_state(), &origin) {
        return Panel::default();
    }
    let saved = app.fieldkit.diff.lock().records.get(profile).cloned();
    panel::render(app, &origin, saved.as_ref(), start.unwrap_or(0), error)
}
