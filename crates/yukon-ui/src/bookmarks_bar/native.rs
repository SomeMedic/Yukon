use crate::host::NativeMenuItem;
use crate::i18n::{t, tf};

fn sections(groups: Vec<Vec<NativeMenuItem>>) -> Vec<NativeMenuItem> {
    let mut out: Vec<NativeMenuItem> = Vec::new();
    for group in groups.into_iter().filter(|g| !g.is_empty()) {
        if !out.is_empty() {
            out.push(NativeMenuItem::separator());
        }
        out.extend(group);
    }
    out
}

pub fn open_link_items(split: bool) -> Vec<NativeMenuItem> {
    let mut items = vec![NativeMenuItem::command(
        "tab",
        "Open in New Tab",
        "plus.app",
    )];
    if split {
        items.push(NativeMenuItem::command(
            "split",
            "Open in Split View",
            "rectangle.split.2x1",
        ));
    }
    items.push(
        NativeMenuItem::command("openIn", "Open in", "macwindow").children(vec![
            NativeMenuItem::command("window", "New Window", "macwindow.badge.plus"),
            NativeMenuItem::command("incognito", "Incognito Window", "eyeglasses"),
        ]),
    );
    items
}

pub fn open_all_items(links: usize, label: Option<usize>, elsewhere: bool) -> Vec<NativeMenuItem> {
    let title = |all: &'static str, numbered: &'static str| match label {
        Some(n) => tf(numbered, &[("count", &n.to_string())]),
        None => t(all).to_owned(),
    };
    let open = if label == Some(1) {
        t("Open 1 in New Tab").to_owned()
    } else {
        title("Open All in New Tabs", "Open {count} in New Tabs")
    };
    let mut items = vec![NativeMenuItem::new("openAll", open, "plus.app").enabled(links > 0)];
    if elsewhere {
        items.push(
            NativeMenuItem::new(
                "openAllWindow",
                title("Open All in New Window", "Open {count} in New Window"),
                "macwindow.badge.plus",
            )
            .enabled(links > 0),
        );
        items.push(
            NativeMenuItem::new(
                "openAllIncognito",
                title(
                    "Open All in Incognito Window",
                    "Open {count} in Incognito Window",
                ),
                "eyeglasses",
            )
            .enabled(links > 0),
        );
    }
    items
}

pub fn copy_link_items(count: usize) -> Vec<NativeMenuItem> {
    let title = |single: &'static str, multiple: &'static str| {
        if count == 1 {
            t(single).to_owned()
        } else {
            tf(multiple, &[("count", &count.to_string())])
        }
    };
    vec![
        NativeMenuItem::new("copy", title("Copy Link", "Copy {count} Links"), "link")
            .enabled(count > 0),
        NativeMenuItem::new(
            "copyMarkdown",
            title("Copy Link as Markdown", "Copy {count} Links as Markdown"),
            "link",
        )
        .enabled(count > 0)
        .alternate(),
    ]
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RowTarget {
    Url {
        show_path: bool,
    },
    Folder {
        links: usize,
        makes_group: bool,
        restores_arc: bool,
        show_path: bool,
    },
    Several {
        links: usize,
        items: usize,
        noun: &'static str,
    },
}

fn show_in_folder(show_path: bool) -> Option<NativeMenuItem> {
    show_path.then(|| NativeMenuItem::command("show", "Show in Folder", "folder"))
}

pub fn page_row_menu(target: &RowTarget, split: bool) -> Vec<NativeMenuItem> {
    match target {
        RowTarget::Url { show_path } => {
            let mut open = open_link_items(split);
            open.extend(show_in_folder(*show_path));
            sections(vec![
                open,
                copy_link_items(1),
                vec![NativeMenuItem::command("edit", "Edit…", "pencil")],
                vec![NativeMenuItem::command("delete", "Delete", "trash")],
            ])
        }
        RowTarget::Folder {
            links,
            makes_group,
            restores_arc,
            show_path,
        } => {
            let mut open = open_all_items(*links, None, false);
            open.push(
                NativeMenuItem::command("addGroup", "Add to Sidebar as Group", "sidebar.left")
                    .enabled(*makes_group),
            );
            if *restores_arc {
                open.push(NativeMenuItem::command(
                    "restoreArc",
                    "Restore Arc Folders as Groups",
                    "arrow.uturn.backward",
                ));
            }
            open.extend(show_in_folder(*show_path));
            sections(vec![
                open,
                vec![NativeMenuItem::command("edit", "Rename…", "pencil")],
                vec![NativeMenuItem::command("delete", "Delete Folder", "trash")],
            ])
        }
        RowTarget::Several { links, items, noun } => sections(vec![
            open_all_items(*links, Some(*links), true),
            copy_link_items(*links),
            vec![NativeMenuItem::new(
                "delete",
                tf(
                    match *noun {
                        "Folders" => "Delete {count} Folders",
                        "Bookmarks" => "Delete {count} Bookmarks",
                        _ => "Delete {count} Items",
                    },
                    &[("count", &items.to_string())],
                ),
                "trash",
            )],
        ]),
    }
}

pub fn organize_menu(exports: bool) -> Vec<NativeMenuItem> {
    let mut io = vec![NativeMenuItem::command(
        "import",
        "Import Bookmarks…",
        "square.and.arrow.down",
    )];
    if exports {
        io.push(NativeMenuItem::command(
            "export",
            "Export Bookmarks…",
            "square.and.arrow.up",
        ));
    }
    sections(vec![
        vec![
            NativeMenuItem::command("bookmark", "Add Page…", "bookmark"),
            NativeMenuItem::command("folder", "New Folder…", "folder.badge.plus"),
        ],
        io,
    ])
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BarTarget {
    Url,
    Folder {
        links: usize,
        makes_group: bool,
        restores_arc: bool,
    },
    Bar,
}

pub fn bar_menu(target: &BarTarget, bar_shown: bool, split: bool) -> Vec<NativeMenuItem> {
    match target {
        BarTarget::Url => sections(vec![
            open_link_items(split),
            copy_link_items(1),
            vec![NativeMenuItem::command("edit", "Edit…", "pencil")],
            vec![NativeMenuItem::command("delete", "Delete", "trash")],
        ]),
        BarTarget::Folder {
            links,
            makes_group,
            restores_arc,
        } => {
            let mut open = open_all_items(*links, None, false);
            open.push(
                NativeMenuItem::command("addGroup", "Add to Sidebar as Group", "sidebar.left")
                    .enabled(*makes_group),
            );
            if *restores_arc {
                open.push(NativeMenuItem::command(
                    "restoreArc",
                    "Restore Arc Folders as Groups",
                    "arrow.uturn.backward",
                ));
            }
            sections(vec![
                open,
                vec![NativeMenuItem::command("rename", "Rename…", "pencil")],
                vec![NativeMenuItem::command("delete", "Delete Folder", "trash")],
            ])
        }
        BarTarget::Bar => sections(vec![
            vec![
                NativeMenuItem::command("addPage", "Add Page…", "bookmark"),
                NativeMenuItem::command("addFolder", "New Folder…", "folder.badge.plus"),
            ],
            vec![
                NativeMenuItem::command("manage", "Manage Bookmarks", "book"),
                NativeMenuItem::command("toggleBar", "Show Bookmarks Bar", "menubar.rectangle")
                    .checked(bar_shown),
            ],
        ]),
    }
}

pub fn import_button_menu() -> Vec<NativeMenuItem> {
    vec![NativeMenuItem::command(
        "hide",
        "Hide Import Bookmarks Button",
        "",
    )]
}

pub fn titles(items: &[NativeMenuItem]) -> Vec<String> {
    items
        .iter()
        .map(|item| {
            if item.separator {
                "—".to_owned()
            } else if item.alternate {
                format!("⌥ {}", item.title)
            } else {
                item.title.clone()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn translated_menu_titles_preserve_action_ids_and_user_text() {
        crate::i18n::with_locale(crate::i18n::Locale::Russian, || {
            let links = open_link_items(true);
            assert_eq!(links[0].id, "tab");
            assert_eq!(links[0].title, "Открыть в новой вкладке");
            assert_eq!(links[2].children[0].title, crate::i18n::t("New Window"));
            assert_eq!(copy_link_items(4)[0].title, "Скопировать ссылки (4)");
            assert_eq!(
                open_all_items(4, Some(4), true)[0].title,
                "Открыть в новых вкладках (4)"
            );
            assert_eq!(
                NativeMenuItem::new("bookmark", "New Window", "").title,
                "New Window"
            );
        });
    }

    #[test]
    fn page_and_bar_menus_read_like_the_old_app() {
        assert_eq!(
            titles(&page_row_menu(&RowTarget::Url { show_path: true }, true)),
            [
                "Open in New Tab",
                "Open in Split View",
                "Open in",
                "Show in Folder",
                "—",
                "Copy Link",
                "⌥ Copy Link as Markdown",
                "—",
                "Edit…",
                "—",
                "Delete"
            ]
        );
        let folder = page_row_menu(
            &RowTarget::Folder {
                links: 2,
                makes_group: true,
                restores_arc: true,
                show_path: false,
            },
            true,
        );
        assert_eq!(
            titles(&folder),
            [
                "Open All in New Tabs",
                "Add to Sidebar as Group",
                "Restore Arc Folders as Groups",
                "—",
                "Rename…",
                "—",
                "Delete Folder"
            ]
        );
        assert_eq!(
            titles(&page_row_menu(
                &RowTarget::Several {
                    links: 1,
                    items: 2,
                    noun: "Items"
                },
                true
            ))[..2],
            ["Open 1 in New Tab", "Open 1 in New Window"]
        );
        assert_eq!(
            titles(&organize_menu(true)),
            [
                "Add Page…",
                "New Folder…",
                "—",
                "Import Bookmarks…",
                "Export Bookmarks…"
            ]
        );
        let bar = bar_menu(&BarTarget::Bar, true, true);
        assert_eq!(
            titles(&bar),
            [
                "Add Page…",
                "New Folder…",
                "—",
                "Manage Bookmarks",
                "Show Bookmarks Bar"
            ]
        );
        assert!(bar[4].checked);
        let open_in = &open_link_items(true)[2];
        assert_eq!(open_in.children.len(), 2);
    }
}
