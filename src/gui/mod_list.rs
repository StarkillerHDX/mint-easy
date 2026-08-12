// Mod list rendering: the per-profile mod table and its sorting.

use super::*;

impl App {
    pub(super) fn ui_profile(&mut self, ui: &mut Ui, profile: &str) {
        let sorting_config = self.get_sorting_config();
        let tag_filter = self.tag_filter.clone();
        let filter_active = !tag_filter.is_empty();

        let ModData {
            profiles, groups, ..
        } = self.state.mod_data.deref_mut().deref_mut();

        struct Ctx {
            needs_save: bool,
            scroll_to_match: bool,
            btn_remove: Option<usize>,
            add_deps: Option<Vec<ModSpecification>>,
            /// The mod's own file, its display name, and whether to unpack the assets.
            extract: Option<(PathBuf, String, bool)>,
        }
        let mut ctx = Ctx {
            needs_save: false,
            scroll_to_match: self.scroll_to_match,
            btn_remove: None,
            add_deps: None,
            extract: None,
        };

        let ui_profile = |ui: &mut Ui, profile: &mut ModProfile| {
            if profile.mods.is_empty() {
                empty_profile_notice(ui);
                return;
            }
            let enabled_specs = profile
                .mods
                .iter()
                .enumerate()
                .flat_map(|(i, m)| -> Box<dyn Iterator<Item = _>> {
                    match m {
                        ModOrGroup::Individual(mc) => {
                            Box::new(mc.enabled.then_some((Some(i), mc.spec.clone())).into_iter())
                        }
                        ModOrGroup::Group {
                            group_name,
                            enabled,
                        } => Box::new(
                            enabled
                                .then(|| groups.get(group_name))
                                .flatten()
                                .into_iter()
                                .flat_map(|g| {
                                    g.mods
                                        .iter()
                                        .filter_map(|m| m.enabled.then_some((None, m.spec.clone())))
                                }),
                        ),
                    }
                })
                .collect::<Vec<_>>();

            let ui_mod_tags = |ctx: &mut Ctx, ui: &mut Ui, info: &ModInfo| {
                if let Some(ModioTags {
                    qol,
                    gameplay,
                    audio,
                    visual,
                    framework,
                    required_status,
                    approval_status,
                    versions: _,
                }) = info.modio_tags.as_ref()
                {
                    let mut mk_chip = |tag_str: &str, ui: &mut Ui| {
                        let font_id = egui::FontId::proportional(theme::metrics().chip_size);
                        let mut job = LayoutJob::default();
                        let mut is_match = false;
                        if !self.search_string.is_empty() {
                            for (m, chunk) in
                                find_string::FindString::new(tag_str, &self.search_string)
                            {
                                let format = if m {
                                    is_match = true;
                                    TextFormat {
                                        font_id: font_id.clone(),
                                        background: theme::pal().accent,
                                        color: Color32::BLACK,
                                        ..Default::default()
                                    }
                                } else {
                                    TextFormat {
                                        font_id: font_id.clone(),
                                        color: theme::pal().text_dim,
                                        ..Default::default()
                                    }
                                };
                                job.append(chunk, 0.0, format);
                            }
                        } else {
                            job.append(
                                tag_str,
                                0.0,
                                TextFormat {
                                    font_id: font_id.clone(),
                                    color: theme::pal().text_dim,
                                    ..Default::default()
                                },
                            );
                        }

                        let m = theme::metrics();
                        let res = egui::Frame::none()
                            .stroke(egui::Stroke::new(1.0, theme::pal().border_light))
                            .inner_margin(egui::Margin::symmetric(m.chip_pad_x, m.chip_pad_y))
                            .show(ui, |ui| {
                                ui.label(job);
                            })
                            .response;

                        if is_match && self.scroll_to_match {
                            res.scroll_to_me(None);
                            ctx.scroll_to_match = false;
                        }
                    };

                    let mk_badge = |ui: &mut Ui,
                                    letter: &str,
                                    text: Color32,
                                    border: Color32,
                                    lead: &str,
                                    body: &str| {
                        let res = category_badge(ui, letter, text, border);
                        res.on_hover_ui(|ui| {
                            ui.set_max_width(260.);
                            ui.label(RichText::new(lead).strong().color(theme::pal().text_bright));
                            ui.label(RichText::new(body).color(theme::pal().text));
                        });
                    };

                    match approval_status {
                        ApprovalStatus::Verified => mk_badge(
                            ui,
                            "V",
                            theme::pal().ok,
                            theme::pal().ok,
                            "Verified.",
                            "No gameplay changes. Safe for normal progression.",
                        ),
                        ApprovalStatus::Approved => mk_badge(
                            ui,
                            "A",
                            theme::pal().warn,
                            theme::pal().warn,
                            "Approved.",
                            "Changes gameplay. Progression still counts.",
                        ),
                        ApprovalStatus::Sandbox => mk_badge(
                            ui,
                            "S",
                            theme::pal().err,
                            theme::pal().err,
                            "Sandbox.",
                            "With the official mod manager this category disables progression. Loaded through this app it has no such effect.",
                        ),
                    }

                    match required_status {
                        RequiredStatus::RequiredByAll => mk_badge(
                            ui,
                            "R",
                            theme::pal().text,
                            theme::pal().text_faint,
                            "Required by all.",
                            "Everyone in the lobby needs this mod for it to work correctly.",
                        ),
                        RequiredStatus::Optional => {}
                    }

                    if *qol {
                        mk_chip("QOL", ui);
                    }
                    if *gameplay {
                        mk_chip("GAMEPLAY", ui);
                    }
                    if *audio {
                        mk_chip("AUDIO", ui);
                    }
                    if *visual {
                        mk_chip("VISUAL", ui);
                    }
                    if *framework {
                        mk_chip("FRAMEWORK", ui);
                    }
                }
            };

            let mut ui_mod = |ctx: &mut Ctx,
                              ui: &mut Ui,
                              _group: Option<&str>,
                              row_index: usize,
                              mc: &mut ModConfig| {
                if !mc.enabled {
                    let vis = ui.visuals_mut();
                    vis.override_text_color = Some(vis.text_color());
                    vis.hyperlink_color = vis.text_color();
                }

                if ui
                    .add(toggle_switch_keyed(
                        egui::Id::new(("toggle-anim", &mc.spec.url)),
                        &mut mc.enabled,
                    ))
                    .on_hover_text_at_pointer("Enabled?")
                    .changed()
                {
                    ctx.needs_save = true;
                }

                /*
                if ui
                    .add(egui::Checkbox::without_text(&mut mc.required))
                    .changed()
                {
                    needs_save = true;
                }
                */

                let info = self.state.store.get_mod_info(&mc.spec);

                if let Some(info) = &info {
                    let mut drew_thumb = false;
                    if let Some(modio_id) = info.modio_id {
                        if let Some(texture) = self.thumbnail_textures.get(&modio_id) {
                            ui.add(
                                egui::Image::new(texture).fit_to_exact_size(thumb_size()),
                            )
                            .on_hover_text("From mod.io");
                            drew_thumb = true;
                        } else if let Some(bytes) = self.thumbnail_bytes.remove(&modio_id) {
                            if let Ok(image) = image::load_from_memory(&bytes) {
                                let size = [image.width() as _, image.height() as _];
                                let rgba = image.to_rgba8();
                                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                                    size,
                                    rgba.as_flat_samples().as_slice(),
                                );
                                let texture = ui.ctx().load_texture(
                                    format!("thumb-{modio_id}"),
                                    color_image,
                                    Default::default(),
                                );
                                ui.add(
                                    egui::Image::new(&texture).fit_to_exact_size(thumb_size()),
                                )
                                .on_hover_text("From mod.io");
                                self.thumbnail_textures.insert(modio_id, texture);
                                drew_thumb = true;
                            } else {
                                self.thumbnail_failed.insert(modio_id);
                            }
                        } else if !self.thumbnail_failed.contains(&modio_id)
                            && !self.fetch_thumbnail_rid.contains_key(&modio_id)
                        {
                            if let Some(url) = &info.modio_logo_thumb {
                                self.fetch_thumbnail_rid.insert(
                                    modio_id,
                                    message::FetchThumbnail::send(
                                        &mut self.request_counter,
                                        ui.ctx(),
                                        self.tx.clone(),
                                        self.state.dirs.cache_dir.clone(),
                                        modio_id,
                                        url.clone(),
                                    ),
                                );
                            }
                        }
                    }
                    if !drew_thumb {
                        let (tile_label, tile_hover) = match info.provider {
                            "modio" => ("IMG", "From mod.io"),
                            "http" => ("WEB", "Direct download from a website"),
                            "file" => ("PAK", "Local file"),
                            _ => ("?", "Unknown source"),
                        };
                        thumb_tile(ui, tile_label, tile_hover);
                    }

                    if mc.enabled {
                        let is_duplicate = enabled_specs.iter().any(|(i, spec)| {
                            Some(row_index) != *i && info.spec.satisfies_dependency(spec)
                        });
                        if is_duplicate
                            && ui
                                .button(
                                    egui::RichText::new("\u{26A0}")
                                        .color(ui.visuals().warn_fg_color),
                                )
                                .on_hover_text_at_pointer("Remove duplicate")
                                .clicked()
                        {
                            ctx.btn_remove = Some(row_index);
                        }

                        let missing_deps = info
                            .suggested_dependencies
                            .iter()
                            .filter(|d| {
                                !enabled_specs.iter().any(|(_, s)| s.satisfies_dependency(d))
                            })
                            .collect::<Vec<_>>();

                        if !missing_deps.is_empty() {
                            let mut msg = "Add missing dependencies:".to_string();
                            for dep in &missing_deps {
                                msg.push('\n');
                                msg.push_str(&dep.url);
                            }
                            if ui
                                .button(
                                    egui::RichText::new("\u{26A0}")
                                        .color(ui.visuals().warn_fg_color),
                                )
                                .on_hover_text(msg)
                                .clicked()
                            {
                                ctx.add_deps = Some(missing_deps.into_iter().cloned().collect());
                            }
                        }
                    }

                    let mut job = LayoutJob::default();
                    let mut is_match = false;
                    let default = TextFormat {
                        font_id: egui::FontId::proportional(theme::metrics().name_size),
                        color: if mc.enabled {
                            theme::pal().text_bright
                        } else {
                            theme::pal().text_by
                        },
                        ..Default::default()
                    };
                    if !self.search_string.is_empty() {
                        for (m, chunk) in FindString::new(&info.name, &self.search_string) {
                            let background = if m {
                                is_match = true;
                                TextFormat {
                                    background: theme::pal().accent,
                                    color: Color32::BLACK,
                                    ..default.clone()
                                }
                            } else {
                                default.clone()
                            };
                            job.append(chunk, 0.0, background);
                        }
                    } else {
                        job.append(&info.name, 0.0, default);
                    }

                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 1.0;
                        ui.horizontal(|ui| {
                            let res = ui
                                .hyperlink_to(job, &mc.spec.url)
                                .on_hover_text_at_pointer("Open the mod page in your browser");
                            res.context_menu(|ui| {
                                if ui.button("Copy link").clicked() {
                                    ui.output_mut(|o| o.copied_text = mc.spec.url.to_owned());
                                    ui.close_menu();
                                }
                            });

                            if is_match && self.scroll_to_match {
                                res.scroll_to_me(None);
                                ctx.scroll_to_match = false;
                            }

                            if let Some(version) = self.state.store.get_version_name(&mc.spec) {
                                ui.label(
                                    RichText::new(version)
                                        .color(theme::pal().text_faint)
                                        .size(theme::metrics().small_size),
                                );
                            }

                            if mc.priority != 0 {
                                let color = if mc.priority > 0 { theme::pal().ok } else { theme::pal().err };
                                ui.label(
                                    RichText::new(format!("P{}", mc.priority))
                                        .color(color)
                                        .small(),
                                )
                                .on_hover_text(
                                    "Load priority: in an asset conflict, the mod with the higher value wins. Change it in the row menu.",
                                );
                            }

                            let note_key = ModNotes::get_note_key(info);
                            if let Some(note) = self.state.mod_notes.notes.get(&note_key) {
                                let max_chars = ((ui.available_width() / (ui.text_style_height(&egui::TextStyle::Body) * 0.6)) as usize).saturating_sub(3).max(5);
                                let note_sum = note.chars().take(max_chars).collect::<String>();
                                let note_str = if note.len() > max_chars {
                                    format!("{}...", note_sum)
                                } else {
                                    note_sum
                                };

                                ui.label(
                                    egui::RichText::new(note_str)
                                        .color(theme::pal().text_faint)
                                        .size(theme::metrics().small_size)
                                        .italics(),
                                )
                                .on_hover_text(note);
                            }
                        });

                        if let Some(author) = &info.author {
                            ui.label(
                                RichText::new(format!("By: {author}"))
                                    .color(theme::pal().text_by)
                                    .size(theme::metrics().small_size),
                            );
                        } else if info.provider == "file" {
                            let file_name = std::path::Path::new(&mc.spec.url)
                                .file_name()
                                .map(|f| f.to_string_lossy().into_owned())
                                .unwrap_or_default();
                            ui.label(
                                RichText::new(file_name)
                                    .color(theme::pal().text_by)
                                    .size(theme::metrics().small_size),
                            );
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        row_menu_button(ui, |ui| {
                            // click-only: a hover-opened submenu covered the entries below it
                            egui::CollapsingHeader::new("Pin version")
                                .id_source(("pin version", row_index))
                                .default_open(false)
                                .show(ui, |ui| {
                                    if ui
                                        .selectable_value(
                                            &mut mc.spec.url,
                                            info.spec.url.to_string(),
                                            self.state
                                                .store
                                                .get_version_name(&info.spec)
                                                .unwrap_or_default(),
                                        )
                                        .clicked()
                                    {
                                        ctx.needs_save = true;
                                        ui.close_menu();
                                    }
                                    for version in info.versions.iter().rev() {
                                        if ui
                                            .selectable_value(
                                                &mut mc.spec.url,
                                                version.url.to_string(),
                                                self.state
                                                    .store
                                                    .get_version_name(version)
                                                    .unwrap_or_default(),
                                            )
                                            .clicked()
                                        {
                                            ctx.needs_save = true;
                                            ui.close_menu();
                                        }
                                    }
                                })
                                .header_response
                                .on_hover_text("Use a specific version instead of the newest one");

                            ui.horizontal(|ui| {
                                ui.label("Load priority");
                                if ui
                                    .add(
                                        egui::DragValue::new(&mut mc.priority)
                                            .custom_formatter(|n, _| {
                                                if n == 0. {
                                                    "-".to_string()
                                                } else {
                                                    format!("{n}")
                                                }
                                            })
                                            .speed(0.05)
                                            .clamp_range(RangeInclusive::new(-999, 999)),
                                    )
                                    .on_hover_text(
                                        "In an asset conflict, the mod with the higher value wins",
                                    )
                                    .changed()
                                {
                                    ctx.needs_save = true;
                                }
                            });

                            if ui.button("Copy link").clicked() {
                                ui.output_mut(|o| o.copied_text = mc.spec.url.to_owned());
                                ui.close_menu();
                            }

                            // the app already holds the file, so no browser or account is needed
                            let file = self.state.store.cached_file(&mc.spec);
                            let stem = crate::extract::file_stem(&info.name);
                            for (label, hover, assets) in [
                                (
                                    "Save mod file...",
                                    "Write this mod's .pak somewhere you choose",
                                    false,
                                ),
                                (
                                    "Unpack mod assets...",
                                    "Write everything inside the .pak into a folder you choose",
                                    true,
                                ),
                            ] {
                                let mut button = ui.add_enabled(file.is_some(), egui::Button::new(label));
                                button = if file.is_some() {
                                    button.on_hover_text(hover)
                                } else {
                                    button.on_disabled_hover_text(
                                        "This mod has not been downloaded yet. Apply your changes once, then it is here.",
                                    )
                                };
                                if button.clicked() {
                                    if let Some(source) = file.clone() {
                                        ctx.extract = Some((source, stem.clone(), assets));
                                    }
                                    ui.close_menu();
                                }
                            }

                            if ui
                                .button(RichText::new("Remove from profile").color(theme::pal().err))
                                .clicked()
                            {
                                ctx.btn_remove = Some(row_index);
                                ui.close_menu();
                            }
                        });

                        if note_icon_button(ui, "Your private note for this mod").clicked() {
                            let note_key = ModNotes::get_note_key(info);
                            let current_note = self
                                .state
                                .mod_notes
                                .notes
                                .get(&note_key)
                                .cloned()
                                .unwrap_or_default();

                            self.notes_window.insert(note_key.clone(), WindowNotes {
                                mod_url: mc.spec.url.clone(),
                                note_key,
                                note_text: current_note,
                            });
                        }

                        if let Some(modio_id) = info.modio_id
                            && let Some(modio_provider_params) = self.state.config.provider_parameters.get("modio")
                            && let Some(oauth_token) = modio_provider_params.get("oauth")
                            && icon_button(ui, "i", "Description, changelog and versions")
                                .clicked()
                        {
                            self.detailed_mod_info_windows.insert(modio_id, WindowDetailedModInfo { info: info.clone() });
                            self.fetch_mod_details_rid.insert(modio_id, message::FetchModDetails::send(
                                &mut self.request_counter,
                                ui.ctx(),
                                self.tx.clone(),
                                oauth_token,
                                modio_id
                            ));
                        }

                        ui_mod_tags(ctx, ui, info);

                        if let Some(mark) = self.overlap_marks.get(&mc.spec.url) {
                            overlap_chip(ui, mark);
                        }
                    });
                } else {
                    thumb_tile(ui, "?", "Not resolved yet. Check updates or your connection.");
                    let res = ui.hyperlink(&mc.spec.url);
                    res.context_menu(|ui| {
                        if ui.button("Copy link").clicked() {
                            ui.output_mut(|o| o.copied_text = mc.spec.url.to_owned());
                            ui.close_menu();
                        }
                    });
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        row_menu_button(ui, |ui| {
                            if ui.button("Copy link").clicked() {
                                ui.output_mut(|o| o.copied_text = mc.spec.url.to_owned());
                                ui.close_menu();
                            }
                            if ui
                                .button(RichText::new("Remove from profile").color(theme::pal().err))
                                .clicked()
                            {
                                ctx.btn_remove = Some(row_index);
                                ui.close_menu();
                            }
                        });
                    });
                }
            };

            let mut ui_item =
                |ctx: &mut Ctx, ui: &mut Ui, mc: &mut ModOrGroup, row_index: usize| {
                    let enabled = match &*mc {
                        ModOrGroup::Individual(m) => m.enabled,
                        ModOrGroup::Group { enabled, .. } => *enabled,
                    };
                    let m = theme::metrics();
                    let (accent_rect, _) = ui
                        .allocate_exact_size(egui::vec2(m.bar_width, m.row_height), egui::Sense::hover());
                    if enabled {
                        ui.painter().rect_filled(accent_rect, 0.0, theme::pal().accent_fg);
                    }
                    match mc {
                        ModOrGroup::Individual(mc) => {
                            ui_mod(ctx, ui, None, row_index, mc);
                        }
                        ModOrGroup::Group {
                            ref group_name,
                            enabled,
                        } => {
                            if ui
                                .add(toggle_switch_keyed(
                                    egui::Id::new(("toggle-anim", &group_name)),
                                    enabled,
                                ))
                                .on_hover_text_at_pointer("Enabled?")
                                .changed()
                            {
                                ctx.needs_save = true;
                            }
                            ui.collapsing(group_name, |ui| {
                                for (index, m) in groups
                                    .get_mut(group_name)
                                    .unwrap()
                                    .mods
                                    .iter_mut()
                                    .enumerate()
                                {
                                    ui.horizontal(|ui| ui_mod(ctx, ui, Some(group_name), index, m));
                                }
                            });
                        }
                    }
                };

            // dragging only makes sense while every row is shown in profile order
            if sorting_config.is_some() || filter_active {
                // fetch ModInfo up front because doing it in the comparator is slow
                let mut items = profile
                    .mods
                    .iter_mut()
                    .enumerate()
                    .map(|(store_index, m)| {
                        let info = match &*m {
                            ModOrGroup::Individual(mc) => self.state.store.get_mod_info(&mc.spec),
                            ModOrGroup::Group { .. } => None,
                        };
                        (store_index, m, info)
                    })
                    .filter(|(_, m, info)| {
                        matches!(m, ModOrGroup::Group { .. })
                            || filters::matches(&tag_filter, info.as_ref())
                    })
                    .collect::<Vec<_>>();
                if let Some(sorting_config) = sorting_config {
                    let comp = sort_mods(sorting_config);
                    items.sort_by(|a, b| comp((a.1, a.2.as_ref()), (b.1, b.2.as_ref())));
                }
                if items.is_empty() {
                    no_matches_notice(ui);
                }
                for (store_index, item, _) in items {
                    let m = theme::metrics();
                    let mut frame = egui::Frame::none();
                    frame.inner_margin = egui::Margin::symmetric(12.0, m.row_margin_y);
                    let hover_rect = egui::Rect::from_min_size(
                        ui.cursor().min,
                        egui::vec2(ui.available_width(), m.row_height + 2.0 * m.row_margin_y),
                    );
                    if ui.rect_contains_pointer(hover_rect) {
                        frame.fill = theme::pal().row_hover;
                    }
                    let res = frame.show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.set_min_height(m.row_height);
                            ui.spacing_mut().item_spacing.x = m.row_spacing_x;
                            ui_item(&mut ctx, ui, item, store_index);
                        });
                    });
                    let rect = res.response.rect;
                    ui.painter().hline(
                        rect.min.x..=rect.max.x,
                        rect.max.y,
                        egui::Stroke::new(1.0, theme::pal().row_line),
                    );
                }
            } else {
                let res = egui_dnd::dnd(ui, ui.id())
                    .with_mouse_config(egui_dnd::DragDropConfig::mouse())
                    .show(
                        profile.mods.iter_mut().enumerate(),
                        |ui, (_index, item), handle, state| {
                            let m = theme::metrics();
                            let mut frame = egui::Frame::none();
                            frame.inner_margin = egui::Margin::symmetric(12.0, m.row_margin_y);
                            let hover_rect = egui::Rect::from_min_size(
                                ui.cursor().min,
                                egui::vec2(ui.available_width(), m.row_height + 2.0 * m.row_margin_y),
                            );
                            if state.dragged {
                                frame.fill = theme::pal().control;
                            } else if ui.rect_contains_pointer(hover_rect) {
                                frame.fill = theme::pal().row_hover;
                            }
                            let res = frame.show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.set_min_height(m.row_height);
                                    ui.spacing_mut().item_spacing.x = m.row_spacing_x;
                                    handle.ui(ui, |ui| {
                                        drag_handle_dots(ui);
                                    });

                                    ui_item(&mut ctx, ui, item, state.index);
                                });
                            });
                            let rect = res.response.rect;
                            ui.painter().hline(
                                rect.min.x..=rect.max.x,
                                rect.max.y,
                                egui::Stroke::new(1.0, theme::pal().row_line),
                            );
                        },
                    );

                if res.final_update().is_some() {
                    res.update_vec(&mut profile.mods);
                    ctx.needs_save = true;
                }
            }

            if let Some(index) = self.pending_delete {
                if self.state.config.confirm_deletion {
                    let name = match profile.mods.get(index) {
                        Some(ModOrGroup::Individual(mc)) => self
                            .state
                            .store
                            .get_mod_info(&mc.spec)
                            .map(|i| i.name)
                            .unwrap_or_else(|| mc.spec.url.clone()),
                        _ => "this mod".to_string(),
                    };
                    egui::Window::new("Remove mod")
                        .collapsible(false)
                        .resizable(false)
                        // centred on the screen: available_rect is already shrunk by the bottom bar
                        .pivot(Align2::CENTER_CENTER)
                        .current_pos(ui.ctx().screen_rect().center())
                        .show(ui.ctx(), |ui| {
                            ui.add_space(10.);
                            // the name is authored elsewhere, so it must wrap inside a pinned width
                            ui.set_max_width(420.0);
                            ui.add(
                                Label::new(
                                    RichText::new(&name).color(theme::pal().text_bright).size(13.0),
                                )
                                .wrap(true),
                            );
                            ui.add(Label::new("Remove it from this profile? The mod itself is not deleted, and you can add it again.").wrap(true));
                            ui.add_space(10.);

                            // fixed-height slot so the layout does not take all remaining height
                            ui.allocate_ui_with_layout(
                                egui::vec2(ui.available_width(), 24.0),
                                egui::Layout::right_to_left(Align::Center),
                                |ui| {
                                    if ui
                                        .add(egui::Button::new(RichText::new("Remove").color(Color32::WHITE)).fill(Color32::DARK_RED))
                                        .clicked()
                                    {
                                        profile.mods.remove(index);
                                        ctx.needs_save = true;
                                        self.pending_delete = None;
                                    }

                                    if ui.button("Cancel").clicked() {
                                        self.pending_delete = None;
                                    }
                                },
                            );
                        });
                } else {
                    profile.mods.remove(index);
                    ctx.needs_save = true;
                    self.pending_delete = None;
                }
            }
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            ui.style_mut().spacing.item_spacing.y = 0.0;
            if let Some(profile) = profiles.get_mut(profile) {
                ui_profile(ui, profile);
            } else {
                ui.label("No such profile");
            }
        });

        if let Some(index) = ctx.btn_remove {
            self.pending_delete = Some(index);
        }

        // the folder picker blocks, so it runs after the list is drawn, not inside a row
        if let Some((source, stem, assets)) = ctx.extract {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                self.extract_rid = Some(message::ExtractMod::send(
                    self,
                    ui.ctx(),
                    source,
                    dir,
                    stem,
                    assets,
                ));
            }
        }

        if let Some(add_deps) = ctx.add_deps {
            message::ResolveMods::send(self, ui.ctx(), add_deps, true);
        }

        self.scroll_to_match = ctx.scroll_to_match;

        if ctx.needs_save {
            self.state.mod_data.save().unwrap();
        }
    }
}

// Bahnschrift's line metrics sit high when anchored by Align2::CENTER_CENTER;
// the offset centers the visible glyphs inside their box.
fn glyph_centered(ui: &Ui, rect: egui::Rect, text: &str, size: f32, color: Color32) {
    ui.painter().text(
        rect.center() + egui::vec2(0.0, size * 0.14),
        Align2::CENTER_CENTER,
        text,
        egui::FontId::proportional(size),
        color,
    );
}

// Shown when the tag filter hides every mod in the profile.
fn no_matches_notice(ui: &mut Ui) {
    ui.add_space(14.0);
    ui.vertical_centered(|ui| {
        ui.label(
            RichText::new("No mod in this profile has the selected tags.")
                .size(12.5)
                .color(theme::pal().text_by),
        );
    });
}

// Dashed drop-target box shown while the profile has no mods yet.
fn empty_profile_notice(ui: &mut Ui) {
    ui.add_space(10.0);
    let (rect, _) = ui.allocate_exact_size(
        egui::vec2(ui.available_width(), 96.0),
        egui::Sense::hover(),
    );
    if ui.is_rect_visible(rect) {
        let stroke = egui::Stroke::new(1.0, theme::pal().border_light);
        for [a, b] in [
            [rect.left_top(), rect.right_top()],
            [rect.right_top(), rect.right_bottom()],
            [rect.left_bottom(), rect.right_bottom()],
            [rect.left_top(), rect.left_bottom()],
        ] {
            ui.painter()
                .extend(egui::Shape::dashed_line(&[a, b], stroke, 5.0, 4.0));
        }
        glyph_centered(
            ui,
            rect,
            "No mods in this profile. Paste a mod.io link above or drop .pak files here.",
            12.5,
            theme::pal().text_by,
        );
    }
}

// Drawn directly so no font needs to supply a suitable glyph.
fn drag_handle_dots(ui: &mut Ui) {
    let m = theme::metrics();
    let (rect, _response) =
        ui.allocate_exact_size(egui::vec2(m.handle_w, m.handle_h), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        for row in 0..3 {
            for col in 0..2 {
                let pos = egui::pos2(
                    rect.center().x - m.dot_gap_x / 2.0 + col as f32 * m.dot_gap_x,
                    rect.center().y - m.dot_gap_y + row as f32 * m.dot_gap_y,
                );
                ui.painter()
                    .circle_filled(pos, m.dot_radius, theme::pal().knob_off);
            }
        }
    }
}

/// The thin outlined letter that marks a mod's approval category.
pub(super) fn category_badge(
    ui: &mut Ui,
    letter: &str,
    text: Color32,
    border: Color32,
) -> egui::Response {
    let m = theme::metrics();
    let (rect, res) = ui.allocate_exact_size(egui::vec2(m.badge, m.badge), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter()
            .rect_stroke(rect, 0.0, egui::Stroke::new(1.0, border));
        glyph_centered(ui, rect, letter, m.badge_glyph, text);
    }
    res
}

// Marks a row the last check found sharing files with another mod.
fn overlap_chip(ui: &mut Ui, mark: &OverlapMark) {
    let m = theme::metrics();
    egui::Frame::none()
        .stroke(egui::Stroke::new(1.0, theme::pal().accent_fg))
        .inner_margin(egui::Margin::symmetric(m.chip_pad_x, m.chip_pad_y))
        .show(ui, |ui| {
            ui.label(
                RichText::new("OVERLAP")
                    .size(m.chip_size)
                    .color(theme::pal().accent_fg),
            );
        })
        .response
        .on_hover_text(mark.tooltip());
}

/// The size a row's thumbnail and its stand-in tile are drawn at.
fn thumb_size() -> egui::Vec2 {
    let m = theme::metrics();
    egui::vec2(m.thumb_w, m.thumb_h)
}

fn thumb_tile(ui: &mut Ui, label: &str, hover: &str) {
    let (rect, response) = ui.allocate_exact_size(thumb_size(), egui::Sense::hover());
    if ui.is_rect_visible(rect) {
        ui.painter().rect_filled(rect, 0.0, theme::pal().tile);
        ui.painter()
            .rect_stroke(rect, 0.0, egui::Stroke::new(1.0, theme::pal().border));
        let m = theme::metrics();
        glyph_centered(ui, rect, label, m.tile_glyph, theme::pal().text_faint);
    }
    response.on_hover_text(hover);
}

fn icon_button(ui: &mut Ui, glyph: &str, hover: &str) -> egui::Response {
    let m = theme::metrics();
    let (rect, response) = ui.allocate_exact_size(egui::vec2(m.icon, m.icon), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let (border, color) = if response.hovered() {
            (theme::pal().accent_fg, theme::pal().accent_fg)
        } else {
            (theme::pal().border_light, theme::pal().text_dim)
        };
        ui.painter()
            .rect_stroke(rect, 0.0, egui::Stroke::new(1.0, border));
        glyph_centered(ui, rect, glyph, m.icon_glyph, color);
    }
    response.on_hover_text_at_pointer(hover)
}

// Drawn directly so no font needs to supply a pencil glyph.
fn note_icon_button(ui: &mut Ui, hover: &str) -> egui::Response {
    let m = theme::metrics();
    let k = m.icon / 18.0;
    let (rect, response) = ui.allocate_exact_size(egui::vec2(m.icon, m.icon), egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let (border, color) = if response.hovered() {
            (theme::pal().accent_fg, theme::pal().accent_fg)
        } else {
            (theme::pal().border_light, theme::pal().text_dim)
        };
        ui.painter()
            .rect_stroke(rect, 0.0, egui::Stroke::new(1.0, border));
        let c = rect.center();
        ui.painter().line_segment(
            [c + egui::vec2(-1.0, 1.0) * k, c + egui::vec2(3.5, -3.5) * k],
            egui::Stroke::new(2.0 * k, color),
        );
        ui.painter().add(egui::Shape::convex_polygon(
            vec![
                c + egui::vec2(-3.5, 3.5) * k,
                c + egui::vec2(-2.0, 1.0) * k,
                c + egui::vec2(-1.0, 2.0) * k,
            ],
            color,
            egui::Stroke::NONE,
        ));
    }
    response.on_hover_text_at_pointer(hover)
}

fn row_menu_button(ui: &mut Ui, content: impl FnOnce(&mut Ui)) {
    ui.scope(|ui| {
        let v = ui.visuals_mut();
        v.widgets.inactive.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.inactive.bg_stroke = egui::Stroke::NONE;
        v.widgets.inactive.fg_stroke.color = theme::pal().text_faint;
        v.widgets.hovered.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.hovered.bg_stroke = egui::Stroke::NONE;
        v.widgets.active.weak_bg_fill = Color32::TRANSPARENT;
        v.widgets.active.bg_stroke = egui::Stroke::NONE;
        // no tooltip: it would cover the menu this button opens
        ui.menu_button(
            RichText::new("...").size(theme::metrics().menu_size),
            content,
        );
    });
}

fn sort_mods(
    config: SortingConfig,
) -> impl Fn((&ModOrGroup, Option<&ModInfo>), (&ModOrGroup, Option<&ModInfo>)) -> Ordering {
    move |(a, info_a), (b, info_b)| {
        if matches!(a, ModOrGroup::Group { .. }) || matches!(b, ModOrGroup::Group { .. }) {
            unimplemented!("Groups in sorting not implemented");
        }

        let ModOrGroup::Individual(mc_a) = a else {
            debug!("Item is not Individual \n{:?}", a);
            return Ordering::Equal;
        };
        let ModOrGroup::Individual(mc_b) = b else {
            debug!("Item is not Individual \n{:?}", b);
            return Ordering::Equal;
        };

    fn map_cmp<V, M, F>(a: &V, b: &V, map: F) -> Ordering
        where
            M: Ord,
            F: Fn(&V) -> M,
        {
            map(a).cmp(&map(b))
        }

        let name_order = map_cmp(&(mc_a, info_a), &(mc_b, info_b), |(mc, info)| {
            (info.map(|i| i.name.to_lowercase()), &mc.spec.url)
        });
        let provider_order = map_cmp(&info_a, &info_b, |info| info.map(|i| i.provider));
        let approval_order = map_cmp(&info_a, &info_b, |info| {
            info.and_then(|i| i.modio_tags.as_ref())
                .map(|t| t.approval_status)
        });
        let required_order = map_cmp(&info_a, &info_b, |info| {
            info.and_then(|i| i.modio_tags.as_ref())
                .map(|t| std::cmp::Reverse(t.required_status))
        });
        let mut order = match config.sort_category {
            SortBy::Enabled => mc_b.enabled.cmp(&mc_a.enabled),
            SortBy::Name => name_order,
            SortBy::Priority => mc_a.priority.cmp(&mc_b.priority),
            SortBy::Provider => provider_order,
            SortBy::RequiredStatus => required_order,
            SortBy::ApprovalCategory => approval_order,
        };

        if config.is_ascending {
            order = order.reverse();
        }
        if config.sort_category != SortBy::Name {
            order = order.then(name_order);
        }
        order
    }
}
