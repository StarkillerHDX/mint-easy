// Import from mod.io: lists the mods the signed-in account is subscribed to and
// adds the chosen ones to the active profile, replacing the paste-a-list detour.

use std::collections::HashSet;

use super::chrome::{dialog_header, divider, max_body_height};
use super::*;
use crate::gui::message::SubscribedMod;

pub struct WindowImport {
    found: Option<Vec<SubscribedMod>>,
    selected: Vec<bool>,
    /// Mods already in the profile, which are listed but cannot be selected.
    present: HashSet<String>,
}

impl WindowImport {
    pub fn new(present: HashSet<String>) -> Self {
        Self {
            found: None,
            selected: Vec::new(),
            present,
        }
    }

    pub fn set_found(&mut self, mods: Vec<SubscribedMod>) {
        self.selected = mods
            .iter()
            .map(|m| !self.present.contains(&base_url(&m.spec_url())))
            .collect();
        self.found = Some(mods);
    }
}

impl App {
    pub(in crate::gui) fn show_import(&mut self, ctx: &egui::Context) {
        if self.import_window.is_none() {
            return;
        }

        let mut close = false;
        let mut add: Option<Vec<ModSpecification>> = None;
        let window = self.import_window.as_mut().unwrap();

        egui::Window::new("import-subscriptions")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                ui.set_width(560.0);

                let subtitle = match &window.found {
                    Some(mods) => format!("{} in your mod.io account", plural(mods.len())),
                    None => "reading your mod.io account".to_string(),
                };
                if dialog_header(ui, "Import from mod.io", Some(&subtitle), true) {
                    close = true;
                }

                let Some(mods) = &window.found else {
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(16.0, 18.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Looking up the mods you subscribed to.")
                                        .color(theme::pal().text_dim),
                                );
                            });
                        });
                    return;
                };

                if mods.is_empty() {
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(16.0, 18.0))
                        .show(ui, |ui| {
                            ui.label(
                                RichText::new(
                                    "This account is not subscribed to any Deep Rock Galactic \
                                     mods on mod.io.",
                                )
                                .size(12.0)
                                .color(theme::pal().text_dim),
                            );
                        });
                } else {
                    egui::ScrollArea::vertical()
                        .max_height(max_body_height(ui, 170.0))
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            egui::Frame::none()
                                .inner_margin(egui::Margin::symmetric(16.0, 12.0))
                                .show(ui, |ui| {
                                    ui.set_width(ui.available_width());
                                    for (i, m) in mods.iter().enumerate() {
                                        let already =
                                            window.present.contains(&base_url(&m.spec_url()));
                                        ui.horizontal(|ui| {
                                            ui.spacing_mut().item_spacing.x = 8.0;
                                            ui.add_enabled(
                                                !already,
                                                egui::Checkbox::without_text(
                                                    &mut window.selected[i],
                                                ),
                                            );
                                            let color = if already {
                                                theme::pal().text_faint
                                            } else {
                                                theme::pal().text
                                            };
                                            ui.add(
                                                Label::new(
                                                    RichText::new(&m.name).size(12.5).color(color),
                                                )
                                                .truncate(true),
                                            )
                                            .on_hover_text(&m.name);
                                            if already {
                                                ui.label(
                                                    RichText::new("already in this profile")
                                                        .size(11.0)
                                                        .color(theme::pal().text_faint),
                                                );
                                            }
                                        });
                                    }
                                });
                        });
                }

                divider(ui);
                let count = window.selected.iter().filter(|s| **s).count();
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(16.0, 13.0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 32.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                let add_button = ui.add_enabled(
                                    count > 0,
                                    egui::Button::new(
                                        RichText::new(format!("ADD {count}"))
                                            .color(Color32::BLACK)
                                            .strong(),
                                    )
                                    .fill(theme::pal().accent),
                                );
                                if add_button.clicked() {
                                    add = Some(
                                        mods.iter()
                                            .zip(&window.selected)
                                            .filter(|(_, s)| **s)
                                            .map(|(m, _)| ModSpecification::new(m.spec_url()))
                                            .collect(),
                                    );
                                }
                                if ui.button("CANCEL").clicked() {
                                    close = true;
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    if window.found.is_some() && !window.selected.is_empty() {
                                        let all = link(ui, "Select all");
                                        let none = link(ui, "Select none");
                                        let present = window.present.clone();
                                        if let Some(mods) = &window.found {
                                            for (i, m) in mods.iter().enumerate() {
                                                if present.contains(&base_url(&m.spec_url())) {
                                                    continue;
                                                }
                                                if all {
                                                    window.selected[i] = true;
                                                } else if none {
                                                    window.selected[i] = false;
                                                }
                                            }
                                        }
                                    }
                                });
                            },
                        );
                    });
            });

        if let Some(specs) = add {
            self.import_window = None;
            message::ResolveMods::send(self, ctx, specs, false);
        } else if close {
            self.import_window = None;
            if let Some(handle) = self.import_rid.take() {
                handle.handle.abort();
            }
        }
    }

    /// Opens the import dialog and starts reading the account's subscriptions.
    pub(in crate::gui) fn start_import(&mut self, ctx: &egui::Context) {
        let profile = self.state.mod_data.active_profile.clone();
        let mut present = HashSet::new();
        self.state.mod_data.for_each_mod(&profile, |mc| {
            present.insert(base_url(&mc.spec.url));
        });
        self.banner = None;
        self.import_window = Some(WindowImport::new(present));
        message::ImportSubscriptions::send(self, ctx);
    }
}

fn link(ui: &mut Ui, text: &str) -> bool {
    ui.link(
        RichText::new(text)
            .size(11.0)
            .color(theme::pal().text_dim)
            .underline(),
    )
    .clicked()
}

/// Mod identity without the pinned version, so a pinned copy still counts as present.
fn base_url(url: &str) -> String {
    match url.split_once('#') {
        Some((base, rest)) => match rest.split_once('/') {
            Some((id, _)) => format!("{base}#{id}"),
            None => url.to_string(),
        },
        None => url.to_string(),
    }
}

fn plural(n: usize) -> String {
    if n == 1 {
        "1 mod".to_string()
    } else {
        format!("{n} mods")
    }
}
