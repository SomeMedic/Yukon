use super::catalog::Project;
use super::*;
use std::collections::HashSet;
use yukon_ui::fieldkit::Prompt;

fn retry_command(action: &str) -> Option<String> {
    let parts = action.split(':').collect::<Vec<_>>();
    match parts.as_slice() {
        ["create"] => Some("new".to_owned()),
        ["name", id] => Some(format!("rename:{id}")),
        ["save", id, slot] => Some(format!("bind:{id}:{slot}")),
        _ => None,
    }
}

pub(super) fn retry(
    book: &Book,
    pages: &[Page],
    action: &str,
    input: &str,
    message: &'static str,
) -> Result<Panel, &'static str> {
    let command = retry_command(action).ok_or(message)?;
    let mut panel = show(book, pages, &command.split(':').collect::<Vec<_>>())?;
    let address = action.starts_with("save:");
    if route::editable_draft(input, address) {
        panel.prompt.as_mut().ok_or(message)?.value = input.to_owned();
    }
    panel.message = if address {
        format!("{} · {message}", panel.message)
    } else {
        message.to_owned()
    };
    Ok(panel)
}

pub(super) fn failure(action: &str, message: &str) -> Panel {
    let mut panel = Panel::new(message);
    let mut row = Row::new("", "");
    if let Some(retry) = retry_command(action) {
        row = row.button(t("Try again"), retry);
    }
    panel.rows.push(row.button(t("Projects"), ""));
    panel
}

fn name(project: Option<&Project>) -> Panel {
    let mut panel = Panel::new(t(
        "Project names and addresses stay in this profile on this Mac.",
    ));
    let (submit, button, back) = match project {
        Some(p) => (
            format!("name:{}", p.revision),
            t("Save"),
            format!("edit:{}", p.revision),
        ),
        None => ("create".to_owned(), t("Create project"), String::new()),
    };
    panel.prompt = Some(Prompt {
        placeholder: t("Project name").to_owned(),
        value: project.map(|p| p.name.clone()).unwrap_or_default(),
        submit,
        button: button.to_owned(),
    });
    panel.rows.push(Row::new("", "").button(t("Cancel"), back));
    panel
}

fn choose(project: &Project, page: &Page) -> Option<Row> {
    let from = project.slot(&page.origin)?;
    let mut row = Row::new(
        format!("#{} · {} · {}", page.position, project.name, from.label()),
        format!("{}{}", page.origin, page.path),
    );
    for slot in Slot::ALL {
        if project.get(slot).is_some() && slot != from {
            row = row.button(
                slot.label(),
                format!(
                    "review:{}:{}:{}",
                    project.revision, page.token, slot as usize
                ),
            );
        }
    }
    (!row.buttons.is_empty()).then_some(row)
}

fn list(book: &Book, pages: &[Page]) -> Panel {
    if book.projects.is_empty() {
        let mut panel = name(None);
        panel.rows.clear();
        panel.rows.push(Row::new(
            t("Start with a project"),
            t("Add at least two addresses, then choose a matching tab in this window."),
        ));
        return panel;
    }
    let mut panel = Panel::new(t(
        "Switch an open tab between environments. Review the destination before you go.",
    ));
    panel.rows.extend(
        pages
            .iter()
            .flat_map(|page| {
                book.projects
                    .iter()
                    .filter_map(|project| choose(project, page))
            })
            .take(3),
    );
    panel
        .rows
        .push(Row::new(t("Projects"), "").button(t("New project"), "new"));
    for project in &book.projects {
        let id = project.revision;
        let mut row = Row::new(
            &project.name,
            project.sites().collect::<Vec<_>>().join(" · "),
        );
        if project.sites().count() >= 2 {
            row = row.button(t("Choose tab"), format!("tabs:{id}:0"));
        }
        panel
            .rows
            .push(row.button(t("Configure"), format!("edit:{id}")));
    }
    panel
}

fn tabs(project: &Project, pages: &[Page], index: usize) -> Panel {
    const COUNT: usize = 8;
    let id = project.revision;
    let mut panel = Panel::new(t("Choose a destination for a tab in this window."));
    let mut rows = pages
        .iter()
        .filter_map(|page| choose(project, page))
        .skip(index);
    panel.rows.extend(rows.by_ref().take(COUNT));
    if panel.rows.is_empty() {
        panel.rows.push(Row::new(t("No matching tabs"), t("Open a page at a saved address. Private tabs, pages still loading and sensitive paths are excluded.")));
    }
    let mut row = Row::new(&project.name, "");
    if index > 0 {
        row = row.button(
            t("Previous"),
            format!("tabs:{id}:{}", index.saturating_sub(COUNT)),
        );
    }
    if rows.next().is_some() {
        row = row.button(t("Next"), format!("tabs:{id}:{}", index + COUNT));
    }
    if !row.buttons.is_empty() {
        panel.rows.push(row);
    }
    panel.rows.push(
        Row::new("", "")
            .button(t("Configure"), format!("edit:{id}"))
            .button(t("Projects"), ""),
    );
    panel
}

fn edit(project: &Project) -> Panel {
    let id = project.revision;
    let mut panel = Panel::new(t(
        "Add at least two addresses, then choose a matching tab in this window.",
    ));
    panel.rows.push(
        Row::new(&project.name, "")
            .button(t("Rename"), format!("rename:{id}"))
            .button(t("Delete"), format!("forget:{id}")),
    );
    for slot in Slot::ALL {
        let key = slot as usize;
        let site = project.get(slot);
        let mut row = Row::new(slot.label(), site.unwrap_or_else(|| t("Not configured"))).button(
            if site.is_some() { t("Edit") } else { t("Add") },
            format!("bind:{id}:{key}"),
        );
        if site.is_some() {
            row = row.button(t("Remove"), format!("forget:{id}:{key}"));
        }
        panel.rows.push(row);
    }
    let mut row = Row::new("", "");
    if project.sites().count() >= 2 {
        row = row.button(t("Choose tab"), format!("tabs:{id}:0"));
    }
    panel.rows.push(row.button(t("Projects"), ""));
    panel
}

fn bind(
    project: &Project,
    pages: &[Page],
    slot: Slot,
    chosen: Option<&str>,
) -> Result<Panel, &'static str> {
    let id = project.revision;
    let key = slot as usize;
    let local = slot == Slot::Local;
    let mut panel = Panel::new(format!("{} · {}", project.name, slot.label()));
    let mut seen = HashSet::new();
    let options = pages
        .iter()
        .filter(|page| {
            slot.origin(&page.origin).is_some()
                && project.slot(&page.origin).is_none()
                && seen.insert(&page.origin)
        })
        .take(6)
        .collect::<Vec<_>>();
    let value = match chosen {
        Some(source) => {
            let token = source.parse::<u64>().map_err(|_| stale())?;
            options
                .iter()
                .find(|page| page.token == token)
                .ok_or_else(stale)?
                .origin
                .clone()
        }
        None => project.get(slot).unwrap_or_default().to_owned(),
    };
    panel.prompt = Some(Prompt {
        placeholder: match slot {
            Slot::Local => "http://localhost:3000",
            Slot::Staging => "https://staging.example.com",
            Slot::Production => "https://example.com",
        }
        .to_owned(),
        value,
        submit: format!("save:{id}:{key}"),
        button: t("Save").to_owned(),
    });
    panel.rows.push(
        Row::new(
            if local {
                t("Localhost or loopback IP · HTTP or HTTPS")
            } else {
                t("HTTPS only")
            },
            t("Enter a host and optional port. Omit the path, query and fragment."),
        )
        .button(t("Back"), format!("edit:{id}")),
    );
    if !options.is_empty() {
        panel
            .rows
            .push(Row::new(t("Open in this window"), "").section());
        for page in options {
            panel.rows.push(
                Row::new(&page.origin, "")
                    .button(t("Use address"), format!("fill:{id}:{key}:{}", page.token)),
            );
        }
    }
    Ok(panel)
}

fn forget(project: &Project, slot: Option<Slot>) -> Result<Panel, &'static str> {
    let id = project.revision;
    let (heading, row) = if let Some(slot) = slot {
        let site = project.get(slot).ok_or_else(stale)?;
        (
            t("Remove this address from the project?"),
            Row::new(slot.label(), site)
                .button(t("Remove"), format!("remove:{id}:{}", slot as usize)),
        )
    } else {
        (
            t("Delete this project and all its addresses?"),
            Row::new(
                &project.name,
                project.sites().collect::<Vec<_>>().join(" · "),
            )
            .button(t("Delete"), format!("delete:{id}")),
        )
    };
    let mut panel = Panel::new(heading);
    panel
        .rows
        .push(row.button(t("Cancel"), format!("edit:{id}")));
    Ok(panel)
}

pub(super) fn review(
    project: &Project,
    page: &Page,
    slot: Slot,
    target: &str,
    nonce: Uuid,
) -> Panel {
    let mut panel = Panel::new(t(
        "Check the full address. Only the path is carried over. Query parameters and fragments are removed.",
    ));
    panel.rows.push(Row::new(
        format!("#{} · {} · {}", page.position, project.name, page.origin),
        page.path.clone(),
    ));
    panel.rows.push(Row::new(slot.label(), target));
    panel.rows.push(
        Row::new(t("Use Back to return to the original page."), "")
            .button(t("Switch in this tab"), format!("open:{nonce}"))
            .button(t("Cancel"), format!("tabs:{}:0", project.revision)),
    );
    panel
}

pub(super) fn show(book: &Book, pages: &[Page], parts: &[&str]) -> Result<Panel, &'static str> {
    let get = |id: &str| book.project(id).ok_or_else(stale);
    let slot = |id: &str| Slot::from_id(id).ok_or_else(stale);
    match parts {
        [""] => Ok(list(book, pages)),
        ["new"] => Ok(name(None)),
        ["edit", id] => Ok(edit(get(id)?)),
        ["rename", id] => Ok(name(Some(get(id)?))),
        ["tabs", id, offset] => Ok(tabs(
            get(id)?,
            pages,
            offset
                .parse::<usize>()
                .ok()
                .filter(|&n| n <= pages.len())
                .ok_or_else(stale)?,
        )),
        ["forget", id] => forget(get(id)?, None),
        ["forget", id, key] => forget(get(id)?, Some(slot(key)?)),
        ["bind", id, key] => bind(get(id)?, pages, slot(key)?, None),
        ["fill", id, key, source] => bind(get(id)?, pages, slot(key)?, Some(source)),
        _ => Err(stale()),
    }
}
