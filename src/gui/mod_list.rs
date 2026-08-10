// Mod list rendering: the per-profile mod table and its sorting.

use super::*;

impl App {
    pub(super) fn ui_profile(&mut self, ui: &mut Ui, profile: &str) {
        let sorting_config = self.get_sorting_config();

        let ModData {
            profiles, groups, ..
        } = self.state.mod_data.deref_mut().deref_mut();

        struct Ctx {
            needs_save: bool,
            scroll_to_match: bool,
            btn_remove: Option<usize>,
            add_deps: Option<Vec<ModSpecification>>,
        }
        let mut ctx = Ctx {
            needs_save: false,
            scroll_to_match: self.scroll_to_match,
            btn_remove: None,
            add_deps: None,
        };

        let ui_profile = |ui: &mut Ui, profile: &mut ModProfile| {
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
                    let mut mk_searchable_modio_tag =
                        |tag_str: &str,
                         ui: &mut Ui,
                         color: Option<egui::Color32>,
                         hover_str: Option<&str>| {
                            let text_color = if color.is_some() {
                                Color32::BLACK
                            } else {
                                Color32::GRAY
                            };
                            let mut job = LayoutJob::default();
                            let mut is_match = false;
                            if !self.search_string.is_empty() {
                                for (m, chunk) in
                                    find_string::FindString::new(tag_str, &self.search_string)
                                {
                                    let background = if m {
                                        is_match = true;
                                        TextFormat {
                                            background: Color32::YELLOW,
                                            color: text_color,
                                            ..Default::default()
                                        }
                                    } else {
                                        TextFormat {
                                            color: text_color,
                                            ..Default::default()
                                        }
                                    };
                                    job.append(chunk, 0.0, background);
                                }
                            } else {
                                job.append(
                                    tag_str,
                                    0.0,
                                    TextFormat {
                                        color: text_color,
                                        ..Default::default()
                                    },
                                );
                            }

                            let button = if let Some(color) = color {
                                egui::Button::new(job)
                                    .small()
                                    .fill(color)
                                    .stroke(egui::Stroke::NONE)
                            } else {
                                egui::Button::new(job).small().stroke(egui::Stroke::NONE)
                            };

                            let res = if let Some(hover_str) = hover_str {
                                ui.add_enabled(false, button)
                                    .on_disabled_hover_text(hover_str)
                            } else {
                                ui.add_enabled(false, button)
                            };

                            if is_match && self.scroll_to_match {
                                res.scroll_to_me(None);
                                ctx.scroll_to_match = false;
                            }
                        };

                    match approval_status {
                        ApprovalStatus::Verified => {
                            mk_searchable_modio_tag(
                                "V",
                                ui,
                                Some(egui::Color32::LIGHT_GREEN),
                                Some("Does not change gameplay elements"),
                            );
                        }
                        ApprovalStatus::Approved => {
                            mk_searchable_modio_tag(
                                "A",
                                ui,
                                Some(egui::Color32::LIGHT_BLUE),
                                Some("Changes gameplay elements"),
                            );
                        }
                        ApprovalStatus::Sandbox => {
                            mk_searchable_modio_tag(
                                "S",
                                ui,
                                Some(egui::Color32::LIGHT_YELLOW),
                                Some("Dramatically changes gameplay elements, awaiting approval or manually added"),
                            );
                        }
                    }

                    match required_status {
                        RequiredStatus::RequiredByAll => {
                            mk_searchable_modio_tag(
                                "R",
                                ui,
                                Some(egui::Color32::LIGHT_RED),
                                Some("All lobby members must use this mod for it to work correctly"),
                            );
                        }
                        RequiredStatus::Optional => {}
                    }

                    if *qol {
                        mk_searchable_modio_tag("QoL", ui, None, None);
                    }
                    if *gameplay {
                        mk_searchable_modio_tag("Gameplay", ui, None, None);
                    }
                    if *audio {
                        mk_searchable_modio_tag("Audio", ui, None, None);
                    }
                    if *visual {
                        mk_searchable_modio_tag("Visual", ui, None, None);
                    }
                    if *framework {
                        mk_searchable_modio_tag("Framework", ui, None, None);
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
                    .add(toggle_switch(&mut mc.enabled))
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

                if mc.enabled {
                    if let Some(req) = &self.integrate_rid {
                        match req.state.get(&mc.spec) {
                            Some(SpecFetchProgress::Progress { progress, size }) => {
                                ui.add(
                                    egui::ProgressBar::new(*progress as f32 / *size as f32)
                                        .show_percentage()
                                        .desired_width(100.0),
                                );
                            }
                            Some(SpecFetchProgress::Complete) => {
                                ui.add(egui::ProgressBar::new(1.0).desired_width(100.0));
                            }
                            None => {
                                ui.spinner();
                            }
                        }
                    }
                }

                if let Some(info) = &info {
                    egui::ComboBox::from_id_source(row_index)
                        .selected_text(
                            self.state
                                .store
                                .get_version_name(&mc.spec)
                                .unwrap_or_default(),
                        )
                        .show_ui(ui, |ui| {
                            ui.selectable_value(
                                &mut mc.spec.url,
                                info.spec.url.to_string(),
                                self.state
                                    .store
                                    .get_version_name(&info.spec)
                                    .unwrap_or_default(),
                            );
                            for version in info.versions.iter().rev() {
                                ui.selectable_value(
                                    &mut mc.spec.url,
                                    version.url.to_string(),
                                    self.state
                                        .store
                                        .get_version_name(version)
                                        .unwrap_or_default(),
                                );
                            }
                        });

                    ui.scope(|ui| {
                        ui.style_mut().spacing.interact_size.x = 30.;
                        let dark = ui.visuals().dark_mode;
                        match mc.priority.cmp(&0) {
                            std::cmp::Ordering::Less => {
                                ui.visuals_mut().override_text_color = Some(if dark {
                                    Color32::LIGHT_RED
                                } else {
                                    Color32::DARK_RED
                                });
                            }
                            std::cmp::Ordering::Greater => {
                                ui.visuals_mut().override_text_color = Some(if dark {
                                    Color32::LIGHT_GREEN
                                } else {
                                    Color32::DARK_GREEN
                                });
                            }
                            _ => {}
                        }
                        ui.add(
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
                        .on_hover_text_at_pointer("Load Priority\nIn case of asset conflict, mods with higher priority take precedence.\nCan have duplicate values.",);
                    });

                    if let Some(modio_id) = info.modio_id
                        && let Some(modio_provider_params) = self.state.config.provider_parameters.get("modio")
                        && let Some(oauth_token) = modio_provider_params.get("oauth")
                        && ui
                            .button("\u{2139}")
                            .on_hover_text_at_pointer("View details")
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

                    if ui
                        .button("\u{1F4DD}")
                        .on_hover_text_at_pointer("Notes")
                        .clicked()
                    {
                        let note_key = ModNotes::get_note_key(info);
                        let current_note = self.state.mod_notes.notes.get(&note_key).cloned().unwrap_or_default();

                        self.notes_window.insert(note_key.clone(), WindowNotes {
                            mod_url: mc.spec.url.clone(),
                            note_key,
                            note_text: current_note,
                        });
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

                    let vis = ui.visuals();
                    let mut job = LayoutJob::default();
                    let mut is_match = false;
                    let default = TextFormat {
                        color: vis.hyperlink_color,
                        ..Default::default()
                    };
                    if !self.search_string.is_empty() {
                        for (m, chunk) in FindString::new(&info.name, &self.search_string) {
                            let background = if m {
                                is_match = true;
                                TextFormat {
                                    background: Color32::YELLOW,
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

                    match info.provider {
                        "modio" => {
                            let texture: &egui::TextureHandle =
                                self.modio_texture_handle.get_or_insert_with(|| {
                                    let image = image::load_from_memory(MODIO_LOGO_PNG).unwrap();
                                    let size = [image.width() as _, image.height() as _];
                                    let image_buffer = image.to_rgba8();
                                    let pixels = image_buffer.as_flat_samples();
                                    let image = egui::ColorImage::from_rgba_unmultiplied(
                                        size,
                                        pixels.as_slice(),
                                    );

                                    ui.ctx().load_texture("modio-logo", image, Default::default())
                                });
                            let mut img = egui::Image::new(texture).fit_to_exact_size([16.0, 16.0].into());
                            if !mc.enabled {
                                img = img.tint(Color32::LIGHT_RED);
                            }
                            ui.add(img);
                        }
                        "http" => {
                            let texture: &egui::TextureHandle =
                                self.http_texture_handle.get_or_insert_with(|| {
                                    let image = image::load_from_memory(HTTP_LOGO_PNG).unwrap();
                                    let size = [image.width() as _, image.height() as _];
                                    let image_buffer = image.to_rgba8();
                                    let pixels = image_buffer.as_flat_samples();
                                    let image = egui::ColorImage::from_rgba_unmultiplied(
                                        size,
                                        pixels.as_slice(),
                                    );

                                    ui.ctx().load_texture("http-logo", image, Default::default())
                                });
                            let mut img = egui::Image::new(texture).fit_to_exact_size([16.0, 16.0].into());
                            if !mc.enabled {
                                img = img.tint(Color32::LIGHT_RED);
                            }
                            ui.add(img);
                        }
                        "file" => {
                            let texture: &egui::TextureHandle =
                                self.folder_texture_handle.get_or_insert_with(|| {
                                    let image = image::load_from_memory(FOLDER_LOGO_PNG).unwrap();
                                    let size = [image.width() as _, image.height() as _];
                                    let image_buffer = image.to_rgba8();
                                    let pixels = image_buffer.as_flat_samples();
                                    let image = egui::ColorImage::from_rgba_unmultiplied(
                                        size,
                                        pixels.as_slice(),
                                    );

                                    ui.ctx().load_texture("folder-logo", image, Default::default())
                                });
                            let mut img = egui::Image::new(texture).fit_to_exact_size([16.0, 16.0].into());
                            if !mc.enabled {
                                img = img.tint(Color32::LIGHT_RED);
                            }
                            ui.add(img);
                        }
                        _ => unimplemented!("unimplemented provider kind"),
                    }

                    let res = ui.hyperlink_to(job, &mc.spec.url);
                    res.context_menu(|ui| {
                        if ui.button("Copy URL").clicked() {
                            ui.output_mut(|o| o.copied_text = mc.spec.url.to_owned());
                            ui.close_menu();
                        }
                    });

                    if is_match && self.scroll_to_match {
                        res.scroll_to_me(None);
                        ctx.scroll_to_match = false;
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
                                .color(Color32::GRAY),
                        )
                        .on_hover_text(note);
                    }

                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui_mod_tags(ctx, ui, info);
                    });
                } else {
                    let res = ui.hyperlink(&mc.spec.url);
                    res.context_menu(|ui| {
                        if ui.button("Copy URL").clicked() {
                            ui.output_mut(|o| o.copied_text = mc.spec.url.to_owned());
                            ui.close_menu();
                        }
                    });
                }
            };

            let mut ui_item =
                |ctx: &mut Ctx, ui: &mut Ui, mc: &mut ModOrGroup, row_index: usize| {
                    ui.scope(|ui| {
                        ui.visuals_mut().widgets.hovered.weak_bg_fill = colors::DARK_RED;
                        ui.visuals_mut().widgets.hovered.fg_stroke.color = Color32::WHITE;
                        ui.visuals_mut().widgets.active.weak_bg_fill = colors::DARKER_RED;
                        ui.visuals_mut().widgets.active.fg_stroke.color = Color32::WHITE;
                        if ui
                            .add(Button::new("\u{1F5D1}"))
                            .on_hover_text_at_pointer("Delete mod")
                            .clicked()
                        {
                            ctx.btn_remove = Some(row_index);
                        };
                    });

                    match mc {
                        ModOrGroup::Individual(mc) => {
                            ui_mod(ctx, ui, None, row_index, mc);
                        }
                        ModOrGroup::Group {
                            ref group_name,
                            enabled,
                        } => {
                            if ui
                                .add(toggle_switch(enabled))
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

            if let Some(sorting_config) = sorting_config {
                let comp = sort_mods(sorting_config);
                profile
                    .mods
                    .iter_mut()
                    .map(|m| {
                        // fetch ModInfo up front because doing it in the comparator is slow
                        let ModOrGroup::Individual(mc) = m else {
                            unimplemented!("Item is not Individual \n{:?}", m);
                        };
                        let info = self.state.store.get_mod_info(&mc.spec);
                        (m, info)
                    })
                    .enumerate()
                    .sorted_by(|a, b| comp((a.1 .0, a.1 .1.as_ref()), (b.1 .0, b.1 .1.as_ref())))
                    .enumerate()
                    .for_each(|(visual_index, (store_index, item))| {
                        let mut frame = egui::Frame::none();
                        if visual_index % 2 == 1 {
                            frame.fill = ui.visuals().faint_bg_color
                        }
                        frame.show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui_item(&mut ctx, ui, item.0, store_index);
                            });
                        });
                    });
            } else {
                let res = egui_dnd::dnd(ui, ui.id())
                    .with_mouse_config(egui_dnd::DragDropConfig::mouse())
                    .show(
                        profile.mods.iter_mut().enumerate(),
                        |ui, (_index, item), handle, state| {
                            let mut frame = egui::Frame::none();
                            if state.dragged {
                                frame.fill = ui.visuals().extreme_bg_color
                            } else if state.index % 2 == 1 {
                                frame.fill = ui.visuals().faint_bg_color
                            }
                            frame.show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    handle.ui(ui, |ui| {
                                        ui.label("\u{2630}");
                                    });

                                    ui_item(&mut ctx, ui, item, state.index);
                                });
                            });
                        },
                    );

                if res.final_update().is_some() {
                    res.update_vec(&mut profile.mods);
                    ctx.needs_save = true;
                }
            }

            if let Some(index) = self.pending_delete {
                if self.state.config.confirm_deletion {
                    egui::Window::new("Delete Mod")
                        .collapsible(false)
                        .resizable(false)
                        .show(ui.ctx(), |ui| {
                            ui.add_space(10.);
                            ui.label("Are you sure you want to delete this mod from the current profile? This cannot be undone.");
                            ui.add_space(10.);

                            ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                                if ui
                                    .add(egui::Button::new(RichText::new("Delete").color(Color32::WHITE)).fill(Color32::DARK_RED))
                                    .clicked()
                                {
                                    profile.mods.remove(index);
                                    ctx.needs_save = true;
                                    self.pending_delete = None;
                                }

                                if ui.button("Cancel").clicked() {
                                    self.pending_delete = None;
                                }
                            });
                        });
                } else {
                    profile.mods.remove(index);
                    ctx.needs_save = true;
                    self.pending_delete = None;
                }
            }
        };

        egui::ScrollArea::vertical().show(ui, |ui| {
            if let Some(profile) = profiles.get_mut(profile) {
                ui_profile(ui, profile);
            } else {
                ui.label("No such profile");
            }
        });

        if let Some(index) = ctx.btn_remove {
            self.pending_delete = Some(index);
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
