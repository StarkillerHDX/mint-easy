// Settings dialog: game folder, mod.io account status line with a live token
// check, behavior toggles, and open-folder links.

use std::path::Path;

use super::chrome::{dialog_header, divider, form_label, section, section_title, FORM_LABEL_W};
use super::*;

#[derive(Debug)]
pub(in crate::gui) enum TokenStatus {
    NoToken,
    Pending,
    Checking,
    Valid,
    Invalid(String),
}

pub(in crate::gui) struct WindowSettings {
    pub(in crate::gui) game_dir: String,
    pub(in crate::gui) game_dir_err: Option<String>,
    pub(in crate::gui) token_status: TokenStatus,
    /// Scanned when the dialog opens, since walking the folders every frame would be wasteful.
    unused: crate::cleanup::UnusedFiles,
    cleaned: Option<String>,
    tx: Sender<(RequestID, Result<()>)>,
    rx: Receiver<(RequestID, Result<()>)>,
    check_rid: Option<(RequestID, JoinHandle<()>)>,
}

impl WindowSettings {
    pub(in crate::gui) fn new(state: &State) -> Self {
        let game_dir = state
            .config
            .drg_pak_path
            .as_ref()
            .map(|p| display_game_dir(p))
            .unwrap_or_default();
        let (tx, rx) = mpsc::channel(10);
        Self {
            game_dir,
            game_dir_err: None,
            token_status: if has_modio_token(state) {
                TokenStatus::Pending
            } else {
                TokenStatus::NoToken
            },
            unused: crate::cleanup::find_for(state),
            cleaned: None,
            tx,
            rx,
            check_rid: None,
        }
    }
}

pub(in crate::gui) fn has_modio_token(state: &State) -> bool {
    state
        .config
        .provider_parameters
        .get("modio")
        .and_then(|p| p.get("oauth"))
        .map_or(false, |t| !t.is_empty())
}

/// Shows the pak path as the installation folder players recognize.
pub(in crate::gui) fn display_game_dir(pak: &Path) -> String {
    pak.ancestors()
        .nth(4)
        .map(|p| p.display().to_string())
        .unwrap_or_else(|| pak.display().to_string())
}

/// Accepts the install folder (or the FSD/Paks subfolder, or a direct pak path)
/// and resolves it to the main pak, verified by reading the pak index.
pub(in crate::gui) fn resolve_game_install(input: &str) -> Result<PathBuf, String> {
    let trimmed = input.trim().trim_matches('"');
    if trimmed.is_empty() {
        return Err("Select the Deep Rock Galactic folder.".to_string());
    }
    let p = PathBuf::from(trimmed);
    let candidates = if p.extension().map_or(false, |e| e.eq_ignore_ascii_case("pak")) {
        vec![p.clone()]
    } else {
        vec![
            p.join("FSD/Content/Paks/FSD-WindowsNoEditor.pak"),
            p.join("FSD/Content/Paks/FSD-WinGDK.pak"),
            p.join("Content/Paks/FSD-WindowsNoEditor.pak"),
            p.join("Content/Paks/FSD-WinGDK.pak"),
            p.join("FSD-WindowsNoEditor.pak"),
            p.join("FSD-WinGDK.pak"),
        ]
    };
    for c in candidates {
        if c.is_file() {
            return match is_drg_pak(&c) {
                Ok(()) => Ok(c),
                Err(_) => Err("The game files could not be read.".to_string()),
            };
        }
    }
    Err("This folder does not contain Deep Rock Galactic.".to_string())
}

impl App {
    pub(in crate::gui) fn show_settings(&mut self, ctx: &egui::Context) {
        if self.settings_window.is_none() {
            return;
        }

        // token check results and kickoff outside the draw closure
        {
            let window = self.settings_window.as_mut().unwrap();
            while let Ok((rid, res)) = window.rx.try_recv() {
                if window.check_rid.as_ref().map_or(false, |r| rid == r.0) {
                    window.token_status = match res {
                        Ok(()) => TokenStatus::Valid,
                        Err(e) => TokenStatus::Invalid(format!("{e:#}")),
                    };
                    window.check_rid = None;
                }
            }
        }
        if matches!(
            self.settings_window.as_ref().unwrap().token_status,
            TokenStatus::Pending
        ) {
            self.spawn_settings_token_check(ctx);
        }

        let mut open_token_dialog = false;
        let mut do_save = false;
        let mut do_close = false;
        let mut do_full_check = false;
        let mut do_cleanup = false;
        let mut open_folder: Option<PathBuf> = None;

        let window = self.settings_window.as_mut().unwrap();
        let config = &mut self.state.config;
        let dirs = &self.state.dirs;

        egui::Window::new("settings")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                // wide enough for the install path to show in full beside the label column
                ui.set_width(600.0);
                ui.spacing_mut().item_spacing.y = 6.0;

                if dialog_header(ui, "Settings", None, true) {
                    do_close = true;
                }

                section(ui, |ui| {
                    section_title(ui, "Game");
                    ui.horizontal(|ui| {
                        form_label(
                            ui,
                            FORM_LABEL_W,
                            "Installation",
                            Some("The folder Deep Rock Galactic is installed in"),
                        );
                        let res = ui.add(
                            egui::TextEdit::singleline(&mut window.game_dir)
                                .desired_width(ui.available_width() - 88.0)
                                .margin(egui::Margin::symmetric(10.0, 7.0)),
                        );
                        if res.changed() {
                            window.game_dir_err = None;
                        }
                        if ui.button("Browse").clicked() {
                            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                                window.game_dir = dir.to_string_lossy().to_string();
                                window.game_dir_err = None;
                            }
                        }
                    });
                    if let Some(err) = &window.game_dir_err {
                        ui.label(RichText::new(err).size(11.0).color(theme::pal().err));
                    }
                });
                divider(ui);

                section(ui, |ui| {
                    section_title(ui, "mod.io account");
                    ui.horizontal(|ui| {
                        form_label(ui, FORM_LABEL_W, "Status", None);
                        match &window.token_status {
                            TokenStatus::NoToken => {
                                ui.label(
                                    RichText::new("Not connected")
                                        .size(12.0)
                                        .color(theme::pal().text_faint),
                                )
                                .on_hover_text("Needed only for mods from mod.io");
                            }
                            TokenStatus::Pending | TokenStatus::Checking => {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Checking token")
                                        .size(12.0)
                                        .color(theme::pal().text_dim),
                                );
                            }
                            TokenStatus::Valid => {
                                ui.label(
                                    RichText::new("Connected, token valid")
                                        .size(12.0)
                                        .color(theme::pal().ok),
                                );
                            }
                            TokenStatus::Invalid(e) => {
                                ui.label(
                                    RichText::new("Token not accepted")
                                        .size(12.0)
                                        .color(theme::pal().err),
                                )
                                .on_hover_text(e);
                            }
                        }
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            let label = if matches!(window.token_status, TokenStatus::NoToken) {
                                "Add token"
                            } else {
                                "Change token"
                            };
                            if ui
                                .button(label)
                                .on_hover_text("Replace the access token, e.g. after it expired")
                                .clicked()
                            {
                                open_token_dialog = true;
                            }
                        });
                    });
                });
                divider(ui);

                section(ui, |ui| {
                    section_title(ui, "Behavior");
                    ui.horizontal(|ui| {
                        form_label(
                            ui,
                            FORM_LABEL_W,
                            "Confirm deletions",
                            Some("Ask before deleting mods or profiles"),
                        );
                        if ui.add(toggle_switch(&mut config.confirm_deletion)).changed() {
                            config.save().unwrap();
                        }
                    });
                    ui.horizontal(|ui| {
                        form_label(
                            ui,
                            FORM_LABEL_W,
                            "Update check",
                            Some("How CHECK UPDATES looks for new versions"),
                        );
                        ui.label(
                            RichText::new("Only mods mod.io reports as changed")
                                .size(12.0)
                                .color(theme::pal().text),
                        );
                        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                            if ui
                                .button("Check all again")
                                .on_hover_text(
                                    "Read every mod on mod.io from scratch. Takes a few minutes \
                                     and is the way to catch an update that was missed.",
                                )
                                .clicked()
                            {
                                do_full_check = true;
                            }
                        });
                    });
                    ui.horizontal(|ui| {
                        form_label(ui, FORM_LABEL_W, "Color scheme", None);
                        egui::ComboBox::from_id_source("settings-color-scheme")
                            .width(160.0)
                            .selected_text(
                                match config.gui_theme {
                                    Some(GuiTheme::Light) => "Light",
                                    Some(GuiTheme::Dark) => "Dark",
                                    None => "System",
                                }
                                .to_string(),
                            )
                            .show_ui(ui, |ui| {
                                let changed = ui
                                    .selectable_value(
                                        &mut config.gui_theme,
                                        Some(GuiTheme::Light),
                                        "Light",
                                    )
                                    .changed()
                                    || ui
                                        .selectable_value(
                                            &mut config.gui_theme,
                                            Some(GuiTheme::Dark),
                                            "Dark",
                                        )
                                        .changed()
                                    || ui
                                        .selectable_value(&mut config.gui_theme, None, "System")
                                        .changed();
                                if changed {
                                    theme::apply(ctx, config.gui_theme);
                                    config.save().unwrap();
                                }
                            });
                    });
                    ui.horizontal(|ui| {
                        form_label(
                            ui,
                            FORM_LABEL_W,
                            "Mod list",
                            Some("How much room each mod takes in the list"),
                        );
                        egui::ComboBox::from_id_source("settings-row-size")
                            .width(160.0)
                            .selected_text(match config.row_size {
                                RowSize::Compact => "Compact rows",
                                RowSize::Large => "Large rows",
                            })
                            .show_ui(ui, |ui| {
                                let changed = ui
                                    .selectable_value(
                                        &mut config.row_size,
                                        RowSize::Compact,
                                        "Compact rows",
                                    )
                                    .changed()
                                    || ui
                                        .selectable_value(
                                            &mut config.row_size,
                                            RowSize::Large,
                                            "Large rows",
                                        )
                                        .changed();
                                if changed {
                                    theme::set_row_size(config.row_size);
                                    config.save().unwrap();
                                }
                            });
                    });
                });
                divider(ui);

                section(ui, |ui| {
                    section_title(ui, "Storage");
                    ui.horizontal(|ui| {
                        form_label(
                            ui,
                            FORM_LABEL_W,
                            "Unused files",
                            Some(
                                "Downloaded mods and copies of mod files that no profile uses \
                                 any more. A mod you only switched off still counts as used.",
                            ),
                        );
                        if window.unused.is_empty() {
                            ui.label(
                                RichText::new("Nothing to clean up")
                                    .size(12.0)
                                    .color(theme::pal().text_dim),
                            );
                        } else {
                            ui.label(
                                RichText::new(format!(
                                    "{} in {} files",
                                    window.unused.size_text(),
                                    window.unused.files.len()
                                ))
                                .size(12.0)
                                .color(theme::pal().text),
                            );
                            if ui.button("Clean up").clicked() {
                                do_cleanup = true;
                            }
                        }
                    });
                    if let Some(message) = &window.cleaned {
                        ui.label(RichText::new(message).size(11.0).color(theme::pal().text_dim));
                    }
                });
                divider(ui);

                section(ui, |ui| {
                    section_title(ui, "App folders");
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 16.0;
                        for (label, dir) in [
                            ("Open config folder", &dirs.config_dir),
                            ("Open cache folder", &dirs.cache_dir),
                            ("Open log folder", &dirs.data_dir),
                        ] {
                            // dim underlined links, so orange stays reserved for actions
                            if ui
                                .link(
                                    RichText::new(label)
                                        .size(12.0)
                                        .color(theme::pal().text_dim)
                                        .underline(),
                                )
                                .clicked()
                            {
                                open_folder = Some(dir.clone());
                            }
                        }
                    });
                });
                divider(ui);

                egui::Frame::none()
                    .inner_margin(egui::Margin {
                        left: 16.0,
                        right: 16.0,
                        top: 13.0,
                        bottom: 13.0,
                    })
                    .show(ui, |ui| {
                        // fixed-height slot, otherwise the layout grabs all remaining height
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 32.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("SAVE").color(Color32::BLACK).strong(),
                                        )
                                        .fill(theme::pal().accent),
                                    )
                                    .clicked()
                                {
                                    do_save = true;
                                }
                                if ui.button("CANCEL").clicked() {
                                    do_close = true;
                                }
                            },
                        );
                    });
            });

        if let Some(dir) = open_folder {
            opener::open(dir).ok();
        }
        if do_cleanup {
            let local = self.state.dirs.local_mods();
            let freed = self.settings_window.as_ref().unwrap().unused.size_text();
            let (removed, failed) = {
                let window = self.settings_window.as_ref().unwrap();
                crate::cleanup::remove(&window.unused, &local)
            };
            for message in &failed {
                warn!("could not remove an unused file: {message}");
            }
            let rescan = crate::cleanup::find_for(&self.state);
            let window = self.settings_window.as_mut().unwrap();
            window.cleaned = Some(if failed.is_empty() {
                format!("Removed {removed} files, {freed} freed.")
            } else {
                format!("Removed {removed} files, {} are still in use.", failed.len())
            });
            window.unused = rescan;
        }
        if do_save {
            let window = self.settings_window.as_mut().unwrap();
            match resolve_game_install(&window.game_dir) {
                Ok(pak) => {
                    self.state.config.drg_pak_path = Some(pak);
                    self.state.config.save().unwrap();
                    self.settings_window = None;
                }
                Err(msg) => window.game_dir_err = Some(msg),
            }
        } else if do_close {
            self.settings_window = None;
        }
        if open_token_dialog {
            self.open_modio_token_dialog();
        }
        if do_full_check {
            // the run is watched from the main window, not from behind this dialog
            self.settings_window = None;
            message::UpdateCache::send(self, ctx, true);
        }
    }

    fn spawn_settings_token_check(&mut self, ctx: &egui::Context) {
        let Some(factory) = ModStore::get_provider_factories().find(|f| f.id == "modio") else {
            return;
        };
        let params = self
            .state
            .config
            .provider_parameters
            .get("modio")
            .cloned()
            .unwrap_or_default();
        let window = self.settings_window.as_mut().unwrap();
        if params.get("oauth").map_or(true, |t| t.is_empty()) {
            window.token_status = TokenStatus::NoToken;
            return;
        }
        let rid = self.request_counter.next();
        let tx = window.tx.clone();
        let ctx = ctx.clone();
        let store = self.state.store.clone();
        let handle = tokio::task::spawn(async move {
            let res = store.add_provider_checked(factory, &params).await;
            // the window may be gone by now, and its answer no longer matters
            tx.send((rid, res)).await.ok();
            ctx.request_repaint();
        });
        window.check_rid = Some((rid, handle));
        window.token_status = TokenStatus::Checking;
    }
}
