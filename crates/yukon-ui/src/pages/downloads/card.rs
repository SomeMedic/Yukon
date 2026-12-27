use super::*;
use crate::popovers::downloads::byte_parts as library_bytes;

pub(super) fn library_file(
    p: &Palette,
    position: FileRow,
    download: &Download,
    first: bool,
    row: AnyElement,
) -> AnyElement {
    let top = position.heading.is_some();
    let bottom = position.last;
    let radius = px(library::panel_radius(p.browser_theme));
    let height = if download.state == DownloadState::Downloading {
        library::FILE_ACTIVE
    } else {
        library::FILE_ROW
    };
    div()
        .w_full()
        .when_some(position.heading, |container, group| {
            container.child(
                div()
                    .h(px(if first {
                        library::FILE_SECTION
                    } else {
                        library::FILE_SECTION + library::FILE_GROUP_SPACE
                    }))
                    .flex()
                    .flex_col()
                    .justify_end()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .text_size(px(library::MAIN_TEXT))
                    .line_height(px(library::FILE_SECTION - library::FILE_FOOTER))
                    .text_color(p.text)
                    .pb(px(library::FILE_FOOTER))
                    .child(group.label(yukon_state::store::now_ms())),
            )
        })
        .child(
            div()
                .w_full()
                .relative()
                .h(px(height))
                .bg(p.panel)
                .border_color(p.divider)
                .border_l_1()
                .border_r_1()
                .when(top, |frame| frame.rounded_t(radius).border_t_1())
                .when(bottom, |frame| frame.rounded_b(radius).border_b_1())
                .flex()
                .items_center()
                .child(row)
                .when(!bottom, |frame| {
                    frame.child(
                        list::divider(p, true, library::FILE_RULE)
                            .mr_0()
                            .absolute()
                            .left_0()
                            .right_0()
                            .bottom_0(),
                    )
                }),
        )
        .into_any_element()
}

pub(super) fn library_status(download: &Download, exists: bool) -> String {
    use crate::i18n::{t, tf};
    if download.state == DownloadState::Finished && exists {
        let (value, unit) = library_bytes(if download.total > 0. {
            download.total
        } else {
            download.received
        });
        let mut status = format!("{value} {unit}");
        if let Some(ms) = download.start_time.filter(|v| v.is_finite() && *v > 0.) {
            let time = crate::pages::history_model::library_time(ms as i64);
            if !time.is_empty() {
                status.push_str(&format!("   ·   {time}"));
            }
        }
        return status;
    }
    if download.state != DownloadState::Downloading || awaits_keep(download) {
        return download_status(download, exists);
    }
    let (received, unit) = library_bytes(download.received);
    let progress = if download.total > 0. {
        let (total, total_unit) = library_bytes(download.total);
        let current = if unit == total_unit {
            received
        } else {
            format!("{received} {unit}")
        };
        tf(
            "{current} of {total}",
            &[
                ("current", &current),
                ("total", &format!("{total} {total_unit}")),
            ],
        )
    } else {
        format!("{received} {unit}")
    };
    if download.paused {
        return format!("{}   ·   {progress}", t("Paused"));
    }
    if download.speed > 0. && download.total > download.received {
        let seconds = (download.total - download.received) / download.speed;
        return format!("{progress}   ·   {}", format_duration(seconds));
    }
    progress
}

fn file_badge(ctx: &Ctx, download: &Download) -> Option<AnyElement> {
    let p = ctx.p;
    let extension = std::path::Path::new(&download.filename)
        .extension()?
        .to_str()?
        .to_ascii_lowercase();
    let (symbol, color) = match extension.as_str() {
        "mov" | "mp4" | "m4v" | "avi" | "mkv" | "webm" => ("film", p.accent),
        "zip" | "gz" | "tgz" | "7z" | "rar" | "tar" => ("doc.zipper", p.text_secondary),
        "pdf" => ("doc.richtext", p.destructive),
        "jpg" | "jpeg" | "png" | "webp" | "gif" | "heic" | "avif" => ("photo", p.accent),
        "gpx" | "kml" | "kmz" => ("map", p.success),
        _ => return None,
    };
    let badge = div()
        .size(px(library::FILE_ICON))
        .rounded(px(library::FILE_BADGE_RADIUS))
        .bg(color.opacity(library::FILE_BADGE_OPACITY))
        .flex()
        .items_center()
        .justify_center()
        .child(crate::icon_picker::symbols::symbol(
            ctx.host.as_ref(),
            symbol,
            library::FILE_GLYPH,
            library::FILE_ICON,
            crate::icon_picker::symbols::SymbolWeight::Medium,
            color,
        ))
        .into_any_element();
    #[cfg(unix)]
    if matches!(extension.as_str(), "jpg" | "jpeg" | "png" | "webp")
        && let Some(preview) = thumbnail::Preview::new(ctx, download)
    {
        return Some(preview.or_badge(badge));
    }
    Some(badge)
}

fn download_button(
    id: SharedString,
    title: String,
    glyph: Icon,
    toggle: bool,
    themed: bool,
    ctx: &Ctx,
    handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> AnyElement {
    let p = &ctx.p;
    if !themed {
        return PushButton::new(id, title, p)
            .on_click(handler)
            .into_any_element();
    }
    let (symbol, points) = match glyph {
        Icon::Play => ("play.fill", library::ACTION_ICON),
        Icon::Pause => ("pause.fill", library::ACTION_ICON),
        Icon::XMark => ("xmark", library::ACTION_ICON),
        _ => ("magnifyingglass", library::MAIN_TEXT),
    };
    let side = if toggle {
        library::FILE_BUTTON
    } else {
        icon_button::L.box_size
    };
    IconButton::new(id.clone(), glyph, p)
        .selector(id)
        .square(side, side / 2.)
        .symbol(ctx.host.clone(), symbol)
        .glyph(points)
        .color(if toggle { p.accent } else { p.text_secondary })
        .toggled(toggle.then_some(p.row_selected))
        .tooltip(crate::i18n::text(&title), p)
        .on_click(handler)
        .into_any_element()
}

pub(super) fn download_card(ctx: &Ctx, download: &Download, themed: bool) -> AnyElement {
    let p = ctx.p;
    let exists = file_exists(download);
    let done = download.state == DownloadState::Finished && exists;
    let blocked = awaits_keep(download);
    let downloading = download.state == DownloadState::Downloading;
    let progress = download
        .progress()
        .unwrap_or(0.0)
        .max(if themed { 0. } else { PROGRESS_MIN });
    let icon_size = if themed {
        library::FILE_ICON
    } else {
        CARD_ICON
    };
    let track = if themed {
        library::PROGRESS
    } else {
        PROGRESS_HEIGHT
    };
    let id = download.id.to_string();
    let name = if download.filename.is_empty() {
        SharedString::new_static("Preparing…")
    } else {
        SharedString::from(download.filename.clone())
    };
    let source_id = SharedString::from(format!("download-source:{id}"));
    let source = site_link(
        source_id,
        &download.url,
        &p,
        &ctx.host,
        &ctx.window,
        &ctx.tab,
    );
    let artwork = themed
        .then(|| file_badge(ctx, download))
        .flatten()
        .unwrap_or_else(|| {
            let file_icon = ctx.host.file_icon(
                if download.path.is_empty() {
                    if download.filename.is_empty() {
                        "file.bin"
                    } else {
                        &download.filename
                    }
                } else {
                    &download.path
                },
                icon_size,
            );
            match file_icon {
                Some(image) => img(image)
                    .size(px(icon_size))
                    .object_fit(ObjectFit::Contain)
                    .into_any_element(),
                None => icon(Icon::Download, icon_size * FILE_ICON_GLYPH_SHARE, p.icon)
                    .into_any_element(),
            }
        });
    let menu_download = download.clone();
    let menu = ctx.clone();
    let mut buttons: Vec<AnyElement> = Vec::new();
    if blocked {
        let keep = ctx.clone();
        let keep_id = id.clone();
        let discard = ctx.clone();
        let discard_id = id.clone();
        buttons.push(
            PushButton::new(
                SharedString::from(format!("download-keep:{id}")),
                "Keep",
                &p,
            )
            .on_click(move |_, _, _| keep.command(&keep_id, DownloadCommand::Keep))
            .into_any_element(),
        );
        buttons.push(
            PushButton::new(
                SharedString::from(format!("download-discard:{id}")),
                "Discard",
                &p,
            )
            .kind(ButtonKind::Destructive)
            .on_click(move |_, _, _| discard.command(&discard_id, DownloadCommand::Cancel))
            .into_any_element(),
        );
    } else if downloading {
        let toggle = ctx.clone();
        let toggle_id = id.clone();
        let paused = download.paused;
        let cancel = ctx.clone();
        let cancel_id = id.clone();
        buttons.push(download_button(
            SharedString::from(format!("download-toggle:{id}")),
            (if paused { "Resume" } else { "Pause" }).to_owned(),
            if paused { Icon::Play } else { Icon::Pause },
            true,
            themed,
            ctx,
            move |_, _, _| {
                toggle.command(
                    &toggle_id,
                    if paused {
                        DownloadCommand::Resume
                    } else {
                        DownloadCommand::Pause
                    },
                )
            },
        ));
        buttons.push(download_button(
            SharedString::from(format!("download-cancel:{id}")),
            "Cancel".to_owned(),
            Icon::XMark,
            false,
            themed,
            ctx,
            move |_, _, _| cancel.command(&cancel_id, DownloadCommand::Cancel),
        ));
    } else if done {
        let reveal = ctx.clone();
        let reveal_path = download.path.clone();
        buttons.push(download_button(
            SharedString::from(format!("download-reveal:{id}")),
            crate::i18n::t(crate::platform_copy::SHOW_IN_FILE_MANAGER).to_owned(),
            Icon::Search,
            false,
            themed,
            ctx,
            move |_, _, _| {
                reveal
                    .host
                    .send(HostCommand::RevealPath(reveal_path.clone()))
            },
        ));
    }
    let remove = (!downloading && !themed).then(|| {
        let remove = ctx.clone();
        let remove_id = id.clone();
        IconButton::new(
            SharedString::from(format!("download-remove:{id}")),
            Icon::XMark,
            &p,
        )
        .size(icon_button::L)
        .glyph(icon_button::M.glyph)
        .tooltip("Remove from List", &p)
        .on_click(move |_, _, _| remove.remove(&remove_id))
    });
    let name_id = SharedString::from(format!("download-name:{id}"));
    let filename = if done {
        let path = download.path.clone();
        let host = ctx.host.clone();
        PushButton::link(name_id, name.clone(), move |_, _, _| {
            host.send(HostCommand::OpenDownload(path.clone()))
        })
    } else {
        div().id(name_id).child(name.clone())
    };
    let bar_fill = if themed && download.paused {
        p.text_secondary
    } else if download.paused {
        p.text_tertiary
    } else {
        p.accent
    };
    let bar_track = if themed {
        p.text.opacity(if p.dark {
            library::FILE_PROGRESS_DARK
        } else {
            library::FILE_PROGRESS_LIGHT
        })
    } else {
        p.progress_track
            .opacity(yukon_theme::tokens::opacity::DIMMED)
    };
    let status_ink = if blocked {
        p.destructive
    } else {
        p.text_secondary
    };
    let status = if themed {
        library_status(download, exists)
    } else {
        download_status(download, exists)
    };
    let status_line = TextRole::Supporting
        .apply(div())
        .when(themed, |line| line.text_size(px(library::DETAIL)))
        .min_w_0()
        .truncate()
        .text_color(status_ink)
        .child(status);
    let details = if themed && !blocked {
        div()
            .w_full()
            .min_w_0()
            .flex()
            .items_center()
            .gap(px(library::CHIP_SPACE))
            .child(status_line)
            .when_some(source, |footer, link| {
                footer.child(link.max_w(gpui::relative(0.3)).min_w_0())
            })
    } else {
        div()
            .flex()
            .flex_col()
            .gap(px(CARD_TEXT_GAP))
            .children(source)
            .child(status_line)
    };
    let row = ListRow::new(SharedString::from(format!("download-card:{id}")), &p)
        .interactive(false)
        .when(!themed, |row| row.padding(CARD_PAD, CARD_PAD))
        .when(themed, |row| {
            row.padding_edges(library::FILE_PAD, library::FILE_TRAILING_PAD, 0.)
                .w_full()
        })
        .corner(yukon_theme::tokens::radius::card())
        .a11y(crate::primitives::a11y::Role::Group, name)
        .debug_selector(|| "download-card".into())
        .when(done, |this| {
            let drag_icon = ctx
                .host
                .file_icon(&download.path, crate::primitives::file_drag::FILE_DRAG_ICON);
            crate::primitives::file_drag::drags_file(this, &download.path, download.file, drag_icon)
        })
        .gap(px(if themed {
            library::FILE_SPACE
        } else {
            CARD_GAP
        }))
        .child(
            div()
                .flex_none()
                .size(px(icon_size))
                .flex()
                .items_center()
                .justify_center()
                .when(!exists, |this| {
                    this.opacity(yukon_theme::tokens::opacity::DIMMED)
                })
                .child(artwork),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .flex()
                .flex_col()
                .gap(px(if themed && !blocked {
                    yukon_theme::tokens::space::M
                } else {
                    CARD_TEXT_GAP
                }))
                .child(
                    TextRole::BodyEmphasis
                        .apply(div())
                        .when(themed, |label| {
                            label
                                .text_size(px(library::FILE_TITLE))
                                .font_weight(gpui::FontWeight::SEMIBOLD)
                        })
                        .text_color(if exists { p.text } else { p.text_secondary })
                        .when(!exists, |this| this.line_through())
                        .child(filename.truncate()),
                )
                .when(downloading && !blocked, |this| {
                    this.child(
                        div()
                            .when(!themed, |meter| meter.mt(px(PROGRESS_TOP)))
                            .when(themed, |meter| meter.mr(px(library::FILE_PROGRESS_INSET)))
                            .h(px(track))
                            .child(
                                progress_bar(progress as f32, bar_track, bar_fill)
                                    .height(track)
                                    .fill_selector(format!("download-progress-{id}")),
                            ),
                    )
                })
                .child(details),
        );
    let more = div()
        .flex_none()
        .flex()
        .items_center()
        .gap(px(yukon_theme::tokens::space::XS))
        .child(
            div()
                .debug_selector({
                    let id = id.clone();
                    move || format!("download-more-{id}")
                })
                .child(
                    IconButton::new(
                        SharedString::from(format!("download-more:{id}")),
                        Icon::Ellipsis,
                        &p,
                    )
                    .size(icon_button::L)
                    .glyph(crate::primitives::controls::ROW_GLYPH)
                    .when(themed, |button| {
                        button
                            .glyph(library::FILE_TITLE)
                            .color(p.text_secondary)
                            .weight(crate::icon_picker::symbols::SymbolWeight::Semibold)
                    })
                    .tooltip("More actions", &p)
                    .on_click(move |event: &ClickEvent, window, cx| {
                        let at = event
                            .mouse_position()
                            .unwrap_or_else(|| window.mouse_position());
                        open_download_menu(&menu, &menu_download, at, cx);
                    }),
                ),
        )
        .children(remove)
        .into_any_element();
    let row = if themed {
        if downloading && !blocked {
            buttons.insert(0, more);
        } else {
            buttons.push(more);
        }
        row.child(
            div()
                .flex_none()
                .flex()
                .items_center()
                .gap(px(library::FILE_ACTION_GAP))
                .children(buttons),
        )
    } else {
        row.children(buttons).child(more)
    };
    if themed {
        return row.into_any_element();
    }
    group_frame(&p, true, true)
        .w_full()
        .child(row)
        .into_any_element()
}
