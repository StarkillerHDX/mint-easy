// The "Updates found" card: what an update check changed for the mods in the
// active profile, with one action that installs the new versions.

use super::dialogs::{dialog_header, divider, progress_bar};
use super::*;
use crate::providers::UpdateProgress;

/// One mod whose newest version changed during the update check.
pub(super) struct UpdateRow {
    name: String,
    modio_id: Option<u32>,
    from: String,
    to: String,
}

pub(super) struct UpdatesFound {
    pub(super) rows: Vec<UpdateRow>,
}

pub(super) enum UpdatesAction {
    ApplyNow,
    Dismiss,
}

/// mod.io version strings vary in shape, so only a bare number gets the "v".
fn version_label(v: &LatestVersion) -> String {
    match &v.name {
        Some(n) if n.starts_with(|c: char| c.is_ascii_digit()) => format!("v{n}"),
        Some(n) => n.clone(),
        None => format!("file {}", v.id),
    }
}

impl App {
    /// Newest known version of every enabled mod in the active profile that follows
    /// the latest release. Pinned mods report none, because they never move.
    pub(super) fn profile_versions(&self) -> HashMap<ModSpecification, LatestVersion> {
        let mut out = HashMap::new();
        let profile = self.state.mod_data.active_profile.clone();
        self.state.mod_data.for_each_enabled_mod(&profile, |mc| {
            if let Some(version) = self.state.store.get_latest_version(&mc.spec) {
                out.insert(mc.spec.clone(), version);
            }
        });
        out
    }

    /// Mods whose newest version differs from the snapshot taken before the check.
    pub(super) fn updates_since(
        &self,
        before: &HashMap<ModSpecification, LatestVersion>,
    ) -> Vec<UpdateRow> {
        let after = self.profile_versions();
        let mut rows = Vec::new();
        for (spec, old) in before {
            let Some(new) = after.get(spec) else {
                continue;
            };
            if new.id == old.id {
                continue;
            }
            let info = self.state.store.get_mod_info(spec);
            rows.push(UpdateRow {
                name: info
                    .as_ref()
                    .map(|i| i.name.clone())
                    .unwrap_or_else(|| spec.url.clone()),
                modio_id: info.and_then(|i| i.modio_id),
                from: version_label(old),
                to: version_label(new),
            });
        }
        rows.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
        rows
    }

    /// Progress of a running check. A check that answers at once stays silent; a
    /// longer one shows the question first and the count as soon as it exists.
    pub(super) fn show_update_progress(&mut self, ctx: &egui::Context) {
        let Some(handle) = &self.update_rid else {
            return;
        };
        let counted = handle.state.progress.filter(|p| p.total > 0);
        let waited = handle.state.started.elapsed().as_millis();
        let show = if counted.is_some() { waited >= 600 } else { waited >= 1500 };
        if !show {
            return;
        }

        let full = handle.state.full;
        let mut cancel = false;
        // nothing sends messages during a rate-limit wait, so drive the countdown
        ctx.request_repaint_after(std::time::Duration::from_secs(1));
        egui::Window::new("update-progress")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                ui.set_width(520.0);
                let subtitle = counted.map(|p| format!("{} of {} mods", p.done, p.total));
                dialog_header(ui, "Checking for updates", subtitle.as_deref(), false);

                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(16.0, 14.0))
                    .show(ui, |ui| {
                        ui.set_width(ui.available_width());
                        match counted {
                            Some(p) => progress_bar(ui, p.done as f32 / p.total as f32),
                            None => {
                                ui.horizontal(|ui| {
                                    ui.spinner();
                                    ui.label(
                                        RichText::new(if full {
                                            "Asking mod.io about every mod in your list."
                                        } else {
                                            "Asking mod.io what changed since the last check."
                                        })
                                        .size(12.0)
                                        .color(theme::pal().text_dim),
                                    );
                                });
                            }
                        }
                        ui.add_space(8.0);
                        let waiting = crate::providers::modio::rate_limit_wait();
                        if waiting > 0 {
                            // the bar cannot move during the wait, so say who is holding it up
                            ui.label(
                                RichText::new(format!(
                                    "mod.io only allows so many requests at once. Waiting {waiting} seconds."
                                ))
                                .size(11.0)
                                .color(theme::pal().accent_fg),
                            );
                        } else {
                            ui.label(
                                RichText::new(if full {
                                    "Every mod is read again, so this takes a few minutes."
                                } else {
                                    "Only mods with something new are read, so the number can still grow."
                                })
                                .size(11.0)
                                .color(theme::pal().text_faint),
                            );
                        }
                    });
                divider(ui);

                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 30.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                if ui.button("CANCEL").clicked() {
                                    cancel = true;
                                }
                            },
                        );
                    });
            });

        if cancel {
            if let Some(handle) = self.update_rid.take() {
                handle.handle.abort();
            }
        }
    }

    pub(super) fn show_updates_found(&mut self, ui: &mut Ui) -> Option<UpdatesAction> {
        let Some(found) = &self.updates_found else {
            return None;
        };
        if found.rows.is_empty() {
            return None;
        }
        let mut action = None;

        egui::Frame::none()
            .fill(theme::pal().panel)
            .stroke(Stroke::new(1.0, theme::pal().border))
            .inner_margin(egui::Margin::symmetric(16.0, 14.0))
            .show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(
                    RichText::new(format!("{} found.", plural_updates(found.rows.len())))
                        .color(theme::pal().text_bright)
                        .strong(),
                );
                ui.add_space(6.0);

                // scrolls instead of growing: after a long break, everything updates at once
                egui::ScrollArea::vertical()
                    .max_height(super::panel_list_height(ui, 200.0))
                    .auto_shrink([false, true])
                    .id_source("updates-found")
                    .show(ui, |ui| {
                        // leave the scroll bar its own lane, or it covers the first version
                        ui.set_max_width(ui.available_width() - 14.0);
                        let last = found.rows.len() - 1;
                        for (i, row) in found.rows.iter().enumerate() {
                            let thumb = row
                                .modio_id
                                .and_then(|id| self.thumbnail_textures.get(&id));
                            update_row(ui, row, thumb);
                            if i != last {
                                row_separator(ui);
                            }
                        }
                    });

                ui.add_space(10.0);
                ui.horizontal(|ui| {
                    if ui
                        .add(
                            egui::Button::new(
                                RichText::new("UPDATE ALL AND APPLY")
                                    .color(Color32::BLACK)
                                    .strong(),
                            )
                            .fill(theme::pal().accent),
                        )
                        .on_hover_text("Download the new versions and write them into the game")
                        .clicked()
                    {
                        action = Some(UpdatesAction::ApplyNow);
                    }
                    if ui.button("NOT NOW").clicked() {
                        action = Some(UpdatesAction::Dismiss);
                    }
                });
            });
        ui.add_space(6.0);

        action
    }
}

/// A check in mid-run for automated window captures, sized from the profile.
pub(super) fn demo_progress(app: &App, which: &str) -> message::UpdateCheck {
    let mut total = 0;
    let profile = app.state.mod_data.active_profile.clone();
    app.state
        .mod_data
        .for_each_enabled_mod(&profile, |_| total += 1);
    message::UpdateCheck {
        before: HashMap::new(),
        started: std::time::Instant::now() - std::time::Duration::from_secs(5),
        progress: (which != "asking").then_some(UpdateProgress {
            done: total / 3,
            total,
        }),
        full: which == "full",
    }
}

/// Card contents for automated window captures, filled from the active profile.
pub(super) fn demo_found(app: &App) -> UpdatesFound {
    let mut rows = Vec::new();
    let profile = app.state.mod_data.active_profile.clone();
    app.state.mod_data.for_each_enabled_mod(&profile, |mc| {
        let info = app.state.store.get_mod_info(&mc.spec);
        let n = rows.len() + 1;
        rows.push(UpdateRow {
            name: info
                .as_ref()
                .map(|i| i.name.clone())
                .unwrap_or_else(|| mc.spec.url.clone()),
            modio_id: info.and_then(|i| i.modio_id),
            from: format!("v1.{n}"),
            to: format!("v2.{n}"),
        });
    });
    UpdatesFound { rows }
}

fn plural_updates(n: usize) -> String {
    if n == 1 {
        "1 update".to_string()
    } else {
        format!("{n} updates")
    }
}

fn row_separator(ui: &mut Ui) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 1.0), egui::Sense::hover());
    ui.painter().rect_filled(rect, 0.0, theme::pal().row_line);
}

fn update_row(ui: &mut Ui, row: &UpdateRow, thumb: Option<&egui::TextureHandle>) {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        ui.allocate_ui_with_layout(
            egui::vec2(44.0, 25.0),
            Layout::centered_and_justified(egui::Direction::LeftToRight),
            |ui| match thumb {
                Some(texture) => {
                    ui.add(egui::Image::new(texture).fit_to_exact_size(egui::vec2(44.0, 25.0)));
                }
                None => {
                    let rect = ui.available_rect_before_wrap();
                    ui.painter().rect_filled(rect, 0.0, theme::pal().tile);
                    ui.painter()
                        .rect_stroke(rect, 0.0, Stroke::new(1.0, theme::pal().border));
                }
            },
        );
        // truncate, or a long mod name pushes the versions out of the card
        ui.add(
            Label::new(RichText::new(&row.name).size(12.5).color(theme::pal().text))
                .truncate(true),
        )
        .on_hover_text(&row.name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(
                RichText::new(format!("{} \u{2192} {}", row.from, row.to))
                    .size(12.0)
                    .color(theme::pal().accent_fg),
            );
        });
    });
}
