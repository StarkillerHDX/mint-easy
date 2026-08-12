// Mod info view opened from the "i" row button: mod.io description, changelog,
// the version list with pinning, the private note, and the link actions.

use std::time::{SystemTime, UNIX_EPOCH};

use super::chrome::{divider, max_body_height};
use super::*;

impl App {
    pub(in crate::gui) fn show_detailed_mod_info(&mut self, ctx: &egui::Context, modio_id: u32) {
        if !self.detailed_mod_info_windows.contains_key(&modio_id) {
            return;
        }

        let mut close = false;
        let mut pin_to: Option<Option<u32>> = None;
        let mut remove = false;
        let mut open_url: Option<String> = None;
        let mut copy: Option<String> = None;
        let mut save_file: Option<PathBuf> = None;
        let mut note_changed = false;

        let details = self.mod_details.get(&modio_id);
        let info = self.detailed_mod_info_windows[&modio_id].info.clone();
        let note_key = ModNotes::get_note_key(&info);
        let mut note = self
            .state
            .mod_notes
            .notes
            .get(&note_key)
            .cloned()
            .unwrap_or_default();
        let pinned_file = pinned_modfile(&info.spec.url);

        egui::Window::new(format!("mod-info-{modio_id}"))
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                ui.set_width(700.0);

                if header_row(ui, &info) {
                    close = true;
                }

                let Some(details) = details else {
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(16.0, 18.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Loading this mod's page from mod.io.")
                                        .color(theme::pal().text_dim),
                                );
                            });
                        });
                    return;
                };
                let m = &details.r#mod;

                egui::ScrollArea::vertical()
                    .max_height(max_body_height(ui, 150.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        egui::Frame::none()
                            .inner_margin(egui::Margin::same(16.0))
                            .show(ui, |ui| {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 16.0;
                                    let texture = self
                                        .mod_details_thumbnail_texture_handle
                                        .entry(modio_id)
                                        .or_insert_with(|| {
                                            let image =
                                                image::load_from_memory(&details.thumbnail)
                                                    .unwrap();
                                            let size =
                                                [image.width() as _, image.height() as _];
                                            let buffer = image.to_rgb8();
                                            ui.ctx().load_texture(
                                                format!("mod-{modio_id}-image"),
                                                egui::ColorImage::from_rgb(
                                                    size,
                                                    buffer.as_flat_samples().as_slice(),
                                                ),
                                                Default::default(),
                                            )
                                        });
                                    ui.add(
                                        egui::Image::new(&*texture)
                                            .fit_to_exact_size(egui::vec2(240.0, 135.0)),
                                    );

                                    // width-bounded, or a long description widens the window
                                    let right = (ui.available_width() - 4.0).max(120.0);
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(right, 135.0),
                                        Layout::top_down(Align::LEFT),
                                        |ui| {
                                            ui.set_max_width(right);
                                            ui.add(
                                                Label::new(
                                                    RichText::new(byline(m))
                                                        .size(12.0)
                                                        .color(theme::pal().text_by),
                                                )
                                                .wrap(true),
                                            );
                                            ui.add_space(6.0);
                                            let desc = m
                                                .description_plaintext
                                                .clone()
                                                .filter(|d| !d.trim().is_empty())
                                                .unwrap_or_else(|| m.summary.clone());
                                            ui.add(
                                                Label::new(
                                                    RichText::new(desc)
                                                        .size(12.5)
                                                        .color(theme::pal().text),
                                                )
                                                .wrap(true),
                                            );
                                        },
                                    );
                                });
                            });

                        let changelogs = details
                            .versions
                            .iter()
                            .filter(|f| {
                                f.changelog.as_ref().is_some_and(|c| !c.trim().is_empty())
                            })
                            .take(6)
                            .collect::<Vec<_>>();
                        if !changelogs.is_empty() {
                            section(ui, "Changelog", |ui| {
                                for f in &changelogs {
                                    ui.horizontal_top(|ui| {
                                        ui.spacing_mut().item_spacing.x = 12.0;
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(86.0, 18.0),
                                            Layout::left_to_right(Align::TOP),
                                            |ui| {
                                                ui.set_min_width(86.0);
                                                ui.label(
                                                    RichText::new(version_label(f))
                                                        .size(12.0)
                                                        .color(theme::pal().text_faint),
                                                );
                                            },
                                        );
                                        // width-bounded, since changelog lines are unbounded
                                        let right = (ui.available_width() - 4.0).max(120.0);
                                        ui.allocate_ui_with_layout(
                                            egui::vec2(right, 18.0),
                                            Layout::top_down(Align::LEFT),
                                            |ui| {
                                                ui.set_max_width(right);
                                                ui.add(
                                                    Label::new(
                                                        RichText::new(
                                                            f.changelog
                                                                .clone()
                                                                .unwrap_or_default()
                                                                .trim(),
                                                        )
                                                        .size(12.0)
                                                        .color(theme::pal().text),
                                                    )
                                                    .wrap(true),
                                                );
                                            },
                                        );
                                    });
                                }
                            });
                        }

                        section(ui, "Version", |ui| {
                            for (i, f) in details.versions.iter().take(10).enumerate() {
                                let is_latest = i == 0;
                                let is_pinned = pinned_file == Some(f.id);
                                ui.horizontal(|ui| {
                                    ui.spacing_mut().item_spacing.x = 10.0;
                                    let label = match (is_latest, f.version.as_deref()) {
                                        (true, Some(v)) => format!("v{}, latest", v.trim_start_matches('v')),
                                        (true, None) => "latest".to_string(),
                                        (false, Some(v)) => format!("v{}", v.trim_start_matches('v')),
                                        (false, None) => format!("file {}", f.id),
                                    };
                                    let mut text = RichText::new(label).size(12.0);
                                    if is_pinned || (is_latest && pinned_file.is_none()) {
                                        text = text.color(theme::pal().accent_fg).strong();
                                    } else {
                                        text = text.color(theme::pal().text);
                                    }
                                    // set_min_width, or the slot shrinks to the label width
                                    ui.allocate_ui_with_layout(
                                        egui::vec2(140.0, 22.0),
                                        Layout::left_to_right(Align::Center),
                                        |ui| {
                                            ui.set_min_width(140.0);
                                            ui.label(text);
                                        },
                                    );

                                    if is_pinned {
                                        if ui
                                            .button("Unpin")
                                            .on_hover_text("Follow the newest version again")
                                            .clicked()
                                        {
                                            pin_to = Some(None);
                                        }
                                    } else if is_latest && pinned_file.is_none() {
                                        ui.label(
                                            RichText::new("in use")
                                                .size(11.0)
                                                .color(theme::pal().text_faint),
                                        );
                                    } else if ui
                                        .button("Pin this version")
                                        .on_hover_text(
                                            "Keep this exact version even when newer ones appear",
                                        )
                                        .clicked()
                                    {
                                        pin_to = Some(Some(f.id));
                                    }
                                });
                            }
                        });

                        section(ui, "Your note", |ui| {
                            let res = ui
                                .add(
                                    egui::TextEdit::singleline(&mut note)
                                        .desired_width(f32::INFINITY)
                                        .char_limit(128)
                                        .margin(egui::Margin::symmetric(11.0, 9.0)),
                                )
                                .on_hover_text("Only you see this. It shows next to the mod in your list.");
                            if res.changed() {
                                note_changed = true;
                            }
                        });
                    });

                divider(ui);
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(16.0, 13.0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 32.0),
                            Layout::left_to_right(Align::Center),
                            |ui| {
                                if ui.button("COPY LINK").clicked() {
                                    copy = Some(info.spec.url.clone());
                                }
                                if ui.button("OPEN IN BROWSER").clicked() {
                                    open_url = Some(m.profile_url.to_string());
                                }
                                // from the copy the app already holds, so no browser is involved
                                let cached = self.state.store.cached_file(&info.spec);
                                let mut button =
                                    ui.add_enabled(cached.is_some(), egui::Button::new("SAVE MOD FILE"));
                                button = if cached.is_some() {
                                    button.on_hover_text("Write this mod's .pak somewhere you choose")
                                } else {
                                    button.on_disabled_hover_text(
                                        "This mod has not been downloaded yet. Apply your changes once, then it is here.",
                                    )
                                };
                                if button.clicked() {
                                    save_file = cached;
                                }
                                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                                    if ui
                                        .add(
                                            egui::Button::new(
                                                RichText::new("REMOVE FROM PROFILE")
                                                    .color(theme::pal().err),
                                            )
                                            .stroke(Stroke::new(1.0, theme::pal().err.gamma_multiply(0.5))),
                                        )
                                        .clicked()
                                    {
                                        remove = true;
                                    }
                                });
                            },
                        );
                    });
            });

        if note_changed {
            if note.is_empty() {
                self.state.mod_notes.notes.remove(&note_key);
            } else {
                self.state.mod_notes.notes.insert(note_key, note);
            }
            self.state.mod_notes.save().unwrap();
        }
        if let Some(url) = copy {
            ctx.output_mut(|o| o.copied_text = url);
        }
        if let Some(url) = open_url {
            opener::open(url).ok();
        }
        // the folder picker blocks, so it runs once the dialog is drawn
        if let Some(source) = save_file {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                let stem = crate::extract::file_stem(&info.name);
                self.extract_rid = Some(message::ExtractMod::send(
                    self, ctx, source, dir, stem, false,
                ));
            }
        }
        if let Some(file) = pin_to {
            self.set_pinned_version(&info, file);
            close = true;
        }
        if remove {
            let profile = self.state.mod_data.active_profile.clone();
            if let Some(p) = self
                .state
                .mod_data
                .deref_mut()
                .deref_mut()
                .profiles
                .get_mut(&profile)
            {
                p.mods.retain(
                    |m| !matches!(m, ModOrGroup::Individual(mc) if same_mod(&mc.spec.url, &info.spec.url)),
                );
            }
            self.state.mod_data.save().unwrap();
            close = true;
        }
        if close {
            self.detailed_mod_info_windows.remove(&modio_id);
            self.mod_details.remove(&modio_id);
            self.fetch_mod_details_rid.remove(&modio_id);
            self.mod_details_thumbnail_texture_handle.remove(&modio_id);
        }
    }

    /// Rewrites the profile entry to a fixed modfile, or back to the newest one.
    fn set_pinned_version(&mut self, info: &ModInfo, file: Option<u32>) {
        let Some(modio_id) = info.modio_id else {
            return;
        };
        let Some(name_id) = name_id_of(&info.spec.url) else {
            return;
        };
        let url = match file {
            Some(file) => format!("https://mod.io/g/drg/m/{name_id}#{modio_id}/{file}"),
            None => format!("https://mod.io/g/drg/m/{name_id}#{modio_id}"),
        };
        let profile = self.state.mod_data.active_profile.clone();
        let old = info.spec.url.clone();
        self.state.mod_data.any_mod_mut(&profile, |mc, _| {
            if same_mod(&mc.spec.url, &old) {
                mc.spec = ModSpecification::new(url.clone());
            }
            false
        });
        self.state.mod_data.save().unwrap();
    }
}

fn header_row(ui: &mut Ui, info: &ModInfo) -> bool {
    let mut close = false;
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 13.0,
            bottom: 13.0,
        })
        .show(ui, |ui| {
            // close button first, so a long name cannot push it off the edge
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 24.0),
                Layout::right_to_left(Align::Center),
                |ui| {
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new("\u{00d7}").size(16.0).color(theme::pal().text_faint),
                        )
                        .frame(false),
                    )
                    .clicked()
                {
                    close = true;
                }
                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.add(
                        Label::new(
                            RichText::new(&info.name)
                                .size(16.0)
                                .color(theme::pal().title)
                                .strong(),
                        )
                        .truncate(true),
                    )
                    .on_hover_text(&info.name);
                    if let Some(tags) = &info.modio_tags {
                        for (present, label) in [
                            (tags.visual, "VISUAL"),
                            (tags.audio, "AUDIO"),
                            (tags.gameplay, "GAMEPLAY"),
                            (tags.qol, "QOL"),
                            (tags.framework, "FRAMEWORK"),
                        ] {
                            if present {
                                egui::Frame::none()
                                    .stroke(Stroke::new(1.0, theme::pal().border_light))
                                    .inner_margin(egui::Margin::symmetric(7.0, 2.0))
                                    .show(ui, |ui| {
                                        ui.label(
                                            RichText::new(label).size(10.0).color(theme::pal().text_dim),
                                        );
                                    });
                            }
                        }
                    }
                });
                },
            );
        });
    let (line, _) =
        ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
    ui.painter().rect_filled(line, 0.0, theme::pal().accent_fg);
    close
}

fn section(ui: &mut Ui, title: &str, content: impl FnOnce(&mut Ui)) {
    divider(ui);
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 12.0,
            bottom: 14.0,
        })
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(
                RichText::new(title.to_uppercase())
                    .size(11.0)
                    .color(theme::pal().text_dim),
            );
            ui.add_space(8.0);
            content(ui);
        });
}

fn byline(m: &modio::mods::Mod) -> String {
    format!(
        "By {}, {} downloads, updated {}",
        m.submitted_by.username,
        thousands(m.stats.downloads_total),
        ago(m.date_updated)
    )
}

fn version_label(f: &modio::files::File) -> String {
    match &f.version {
        Some(v) => format!("v{}", v.trim_start_matches('v')),
        None => format!("file {}", f.id),
    }
}

fn thousands(n: u32) -> String {
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i) % 3 == 0 {
            out.push(' ');
        }
        out.push(c);
    }
    out
}

fn ago(timestamp: u64) -> String {
    let now = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(timestamp);
    let secs = now.saturating_sub(timestamp);
    let days = secs / 86_400;
    match days {
        0 => "today".to_string(),
        1 => "yesterday".to_string(),
        2..=30 => format!("{days} days ago"),
        31..=364 => format!("{} months ago", days / 30),
        _ => format!("{} years ago", days / 365),
    }
}

/// mod.io urls carry the numeric id after "#", optionally with a modfile id.
fn pinned_modfile(url: &str) -> Option<u32> {
    url.split_once('#')?.1.split_once('/')?.1.parse().ok()
}

fn name_id_of(url: &str) -> Option<String> {
    let rest = url.strip_prefix("https://mod.io/g/drg/m/")?;
    Some(rest.split(['#', '/']).next()?.to_string())
}

/// Same mod regardless of which version the entry is pinned to.
fn same_mod(a: &str, b: &str) -> bool {
    let base = |u: &str| u.split('#').next().unwrap_or(u).to_string();
    base(a) == base(b)
}
