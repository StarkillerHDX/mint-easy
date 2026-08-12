// Apply flow: the download and install phases shown while mods are written into
// the game, plus the state the messages feed. The finished run is reported by a
// summary strip instead of this dialog.

use std::collections::{HashMap, HashSet};

use super::chrome::{dialog_header, divider, max_body_height};
use super::*;

#[derive(Debug, Default, PartialEq, Eq, Clone, Copy)]
pub enum ApplyPhase {
    #[default]
    Download,
    Install,
}

/// Live state of one apply run, owned by the integrate message handle.
#[derive(Debug, Default)]
pub struct ApplyProgress {
    pub phase: ApplyPhase,
    pub fetch: HashMap<ModSpecification, SpecFetchProgress>,
    /// Mods that reported real bytes, so they were downloaded rather than reused.
    pub downloading: HashSet<ModSpecification>,
    /// Download order, so the list does not jump around between frames.
    pub download_order: Vec<ModSpecification>,
    /// Total size per download, kept because the Complete event carries none.
    sizes: HashMap<ModSpecification, u64>,
    pub merged: usize,
    pub total: usize,
}

impl ApplyProgress {
    pub fn note_fetch(&mut self, spec: ModSpecification, progress: SpecFetchProgress) {
        if let SpecFetchProgress::Progress { size, .. } = progress {
            if self.downloading.insert(spec.clone()) {
                self.download_order.push(spec.clone());
            }
            self.sizes.insert(spec.clone(), size);
        }
        self.fetch.insert(spec, progress);
    }

    fn download_totals(&self) -> (u64, u64) {
        let mut done = 0;
        let mut total = 0;
        for spec in &self.download_order {
            match self.fetch.get(spec) {
                Some(SpecFetchProgress::Progress { progress, size }) => {
                    done += *progress;
                    total += *size;
                }
                Some(SpecFetchProgress::Complete) => {
                    // finished downloads keep contributing their full size
                    let size = self.completed_size(spec);
                    done += size;
                    total += size;
                }
                None => {}
            }
        }
        (done, total)
    }

    /// Last known size of a finished download; the Complete event carries none.
    fn completed_size(&self, spec: &ModSpecification) -> u64 {
        self.sizes.get(spec).copied().unwrap_or(0)
    }
}

/// What an apply run produced, shown as a summary strip when it finishes.
#[derive(Debug, Clone)]
pub(in crate::gui) struct ApplySummary {
    pub(in crate::gui) installed: usize,
    pub(in crate::gui) updated: usize,
    pub(in crate::gui) unchanged: usize,
    pub(in crate::gui) updated_names: Vec<String>,
    /// One line per mod left out of the pak, as "name: reason".
    pub(in crate::gui) skipped: Vec<String>,
}

impl ApplySummary {
    /// Strip whose counts add up to the number installed. Skipped mods turn it
    /// orange, because part of the profile did not make it into the game.
    pub(in crate::gui) fn banner(&self, can_launch: bool) -> Banner {
        let mut buttons = Vec::new();
        if can_launch {
            buttons.push(BannerButton {
                label: "LAUNCH GAME",
                action: BannerAction::LaunchGame,
                primary: true,
            });
        }
        buttons.push(BannerButton {
            label: "OK",
            action: BannerAction::Dismiss,
            primary: false,
        });

        let mut sub = format!("{} updated, {} unchanged", self.updated, self.unchanged);
        if !self.skipped.is_empty() {
            sub.push_str(&format!(", {} skipped", self.skipped.len()));
        }
        sub.push('.');

        let mut technical = String::new();
        if !self.updated_names.is_empty() {
            technical.push_str(&format!(
                "Updated this time:\n{}",
                self.updated_names.join("\n")
            ));
        }
        if !self.skipped.is_empty() {
            if !technical.is_empty() {
                technical.push_str("\n\n");
            }
            technical.push_str(&format!(
                "Could not be downloaded, so they are not in the game:\n{}",
                self.skipped.join("\n")
            ));
        }

        Banner {
            kind: if self.skipped.is_empty() {
                BannerKind::Success
            } else {
                BannerKind::Attention
            },
            headline: format!("{} installed. Ready to play.", plural_mods(self.installed)),
            sub,
            buttons,
            technical,
            fold_label: "Details",
            mono: false,
        }
    }
}

/// Progress state for automated window captures, filled from the active profile.
pub fn demo_state(app: &App, which: &str) -> ApplyProgress {
    let mut specs = Vec::new();
    let profile = app.state.mod_data.active_profile.clone();
    app.state.mod_data.for_each_enabled_mod(&profile, |mc| {
        specs.push(mc.spec.clone());
    });

    let mut state = ApplyProgress {
        total: specs.len(),
        ..Default::default()
    };
    match which {
        "install" => {
            state.phase = ApplyPhase::Install;
            state.merged = specs.len() * 85 / 100;
        }
        _ => {
            state.phase = ApplyPhase::Download;
            if let Some(s) = specs.first() {
                state.note_fetch(
                    s.clone(),
                    SpecFetchProgress::Progress {
                        progress: 2_202_009,
                        size: 2_202_009,
                    },
                );
                state.note_fetch(s.clone(), SpecFetchProgress::Complete);
            }
            if let Some(s) = specs.get(1) {
                state.note_fetch(
                    s.clone(),
                    SpecFetchProgress::Progress {
                        progress: 4_823_449,
                        size: 7_549_747,
                    },
                );
            }
            if let Some(s) = specs.get(2) {
                state.note_fetch(
                    s.clone(),
                    SpecFetchProgress::Progress {
                        progress: 0,
                        size: 2_726_297,
                    },
                );
                state.fetch.remove(s);
            }
        }
    }
    state
}

impl App {
    pub(in crate::gui) fn show_apply_progress(&mut self, ctx: &egui::Context) {
        let Some(handle) = &self.integrate_rid else {
            return;
        };
        let state = &handle.state;
        let mut cancel = false;

        egui::Window::new("apply-progress")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                ui.set_width(620.0);
                match state.phase {
                    ApplyPhase::Download => download_phase(ui, self, state, &mut cancel),
                    ApplyPhase::Install => install_phase(ui, state),
                }
            });

        if cancel {
            if let Some(handle) = self.integrate_rid.take() {
                handle.handle.abort();
            }
        }
    }
}

fn download_phase(ui: &mut Ui, app: &App, state: &ApplyProgress, cancel: &mut bool) {
    let (done, total) = state.download_totals();
    let count = state.download_order.len();
    let subtitle = if total > 0 {
        format!("{} to download, {} total", plural_mods(count), mb(total))
    } else {
        "checking what needs downloading".to_string()
    };
    dialog_header(ui, "Downloading mods", Some(&subtitle), false);

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let fraction = if total > 0 {
                done as f32 / total as f32
            } else {
                0.0
            };
            progress_bar(ui, fraction);
            ui.add_space(10.0);

            // scrolls instead of growing: a large update lists dozens of mods
            egui::ScrollArea::vertical()
                .max_height(max_body_height(ui, 250.0))
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    for spec in &state.download_order {
                        let name = app
                            .state
                            .store
                            .get_mod_info(spec)
                            .map(|i| i.name)
                            .unwrap_or_else(|| spec.url.clone());
                        let (mark, color, right) = match state.fetch.get(spec) {
                            Some(SpecFetchProgress::Complete) => {
                                (Mark::Done, theme::pal().ok, mb(state.completed_size(spec)))
                            }
                            Some(SpecFetchProgress::Progress { progress, size }) => (
                                Mark::Current,
                                theme::pal().accent_fg,
                                format!("{} of {}", mb(*progress), mb(*size)),
                            ),
                            None => (Mark::Queued, theme::pal().text_faint, "queued".to_string()),
                        };
                        let res = mod_line(ui, mark, color, &name, &right);
                        if mark == Mark::Current {
                            res.scroll_to_me(Some(Align::Center));
                        }
                    }
                });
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
                        *cancel = true;
                    }
                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.label(
                            RichText::new("Everything else is already downloaded.")
                                .size(11.0)
                                .color(theme::pal().text_faint),
                        );
                    });
                },
            );
        });
}

fn install_phase(ui: &mut Ui, state: &ApplyProgress) {
    dialog_header(
        ui,
        "Installing into the game",
        Some(&plural_mods(state.total)),
        false,
    );

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(16.0, 14.0))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            let fraction = if state.total > 0 {
                state.merged as f32 / state.total as f32
            } else {
                0.0
            };
            progress_bar(ui, fraction);
            ui.add_space(10.0);
            mod_line(
                ui,
                Mark::Current,
                theme::pal().accent_fg,
                "Building mods_P.pak",
                &format!("{} of {} mods merged", state.merged, state.total),
            );
        });
    divider(ui);

    egui::Frame::none()
        .inner_margin(egui::Margin::symmetric(16.0, 12.0))
        .show(ui, |ui| {
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 30.0),
                Layout::left_to_right(Align::Center),
                |ui| {
                    ui.label(
                        RichText::new("This takes a few seconds. Do not launch the game yet.")
                            .size(11.0)
                            .color(theme::pal().text_faint),
                    );
                },
            );
        });
}

// Flat bar with the percentage inside its right end.
pub(in crate::gui) fn progress_bar(ui: &mut Ui, fraction: f32) {
    let (rect, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 16.0), egui::Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let painter = ui.painter();
    painter.rect_filled(rect, 0.0, theme::pal().bg);
    painter.rect_stroke(rect, 0.0, Stroke::new(1.0, theme::pal().border_light));
    let filled = egui::Rect::from_min_size(
        rect.min,
        egui::vec2(rect.width() * fraction.clamp(0.0, 1.0), rect.height()),
    );
    painter.rect_filled(filled, 0.0, theme::pal().accent);
    let pct = format!("{}%", (fraction.clamp(0.0, 1.0) * 100.0).round() as u32);
    painter.text(
        egui::pos2(rect.max.x - 6.0, rect.center().y + 1.6),
        Align2::RIGHT_CENTER,
        pct,
        egui::FontId::proportional(11.0),
        theme::pal().text,
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Mark {
    Done,
    Current,
    Queued,
}

fn mod_line(ui: &mut Ui, mark: Mark, color: Color32, name: &str, right: &str) -> egui::Response {
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (rect, _) = ui.allocate_exact_size(egui::vec2(16.0, 18.0), egui::Sense::hover());
        let center = rect.center();
        match mark {
            // the loaded fonts have no U+25B8, so the caret is drawn directly
            Mark::Current => {
                ui.painter().add(egui::Shape::convex_polygon(
                    vec![
                        egui::pos2(center.x - 3.0, center.y - 4.5),
                        egui::pos2(center.x - 3.0, center.y + 4.5),
                        egui::pos2(center.x + 4.0, center.y),
                    ],
                    color,
                    Stroke::NONE,
                ));
            }
            Mark::Done | Mark::Queued => {
                ui.painter().text(
                    center + egui::vec2(0.0, 1.7),
                    Align2::CENTER_CENTER,
                    if mark == Mark::Done {
                        "\u{2713}"
                    } else {
                        "\u{00b7}"
                    },
                    egui::FontId::proportional(12.0),
                    color,
                );
            }
        }
        // truncate, or a long mod name widens the dialog
        ui.add(Label::new(RichText::new(name).size(12.0).color(color)).truncate(true))
            .on_hover_text(name);
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.label(RichText::new(right).size(12.0).color(theme::pal().text_faint));
        });
    })
    .response
}

fn mb(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / (1024.0 * 1024.0))
}

fn plural_mods(n: usize) -> String {
    if n == 1 {
        "1 mod".to_string()
    } else {
        format!("{n} mods")
    }
}
