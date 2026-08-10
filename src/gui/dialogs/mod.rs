// Dialog windows: provider parameters, profiles, settings, about, notes, mod info.

mod lints;

use super::*;

pub(super) struct WindowProviderParameters {
    pub(super) tx: Sender<(RequestID, Result<()>)>,
    pub(super) rx: Receiver<(RequestID, Result<()>)>,
    pub(super) check_rid: Option<(RequestID, JoinHandle<()>)>,
    pub(super) check_error: Option<String>,
    pub(super) factory: &'static ProviderFactory,
    pub(super) parameters: HashMap<String, String>,
}

impl WindowProviderParameters {
    pub(super) fn new(factory: &'static ProviderFactory, state: &State) -> Self {
        let (tx, rx) = mpsc::channel(10);
        Self {
            tx,
            rx,
            check_rid: None,
            check_error: None,
            parameters: state
                .config
                .provider_parameters
                .get(factory.id)
                .cloned()
                .unwrap_or_default(),
            factory,
        }
    }
}

pub(super) struct WindowSettings {
    pub(super) drg_pak_path: String,
    pub(super) drg_pak_path_err: Option<String>,
}

impl WindowSettings {
    pub(super) fn new(state: &State) -> Self {
        let path = state
            .config
            .drg_pak_path
            .as_ref()
            .map(|p| p.to_string_lossy().to_string())
            .unwrap_or_default();
        Self {
            drg_pak_path: path,
            drg_pak_path_err: None,
        }
    }
}

pub(super) struct WindowLintReport;

pub(super) struct WindowLintsToggle;

pub(super) struct WindowAbout;

pub(super) struct WindowNotes {
    pub(super) mod_url: String,
    pub(super) note_key: String,
    pub(super) note_text: String,
}

pub(super) struct WindowDetailedModInfo {
    pub(super) info: ModInfo,
}

impl App {
    pub(super) fn show_provider_parameters(&mut self, ctx: &egui::Context) {
        let Some(window) = &mut self.window_provider_parameters else {
            return;
        };

        while let Ok((rid, res)) = window.rx.try_recv() {
            if window.check_rid.as_ref().map_or(false, |r| rid == r.0) {
                match res {
                    Ok(()) => {
                        let window = self.window_provider_parameters.take().unwrap();
                        self.state
                            .config
                            .provider_parameters
                            .insert(window.factory.id.to_string(), window.parameters);
                        self.state.config.save().unwrap();
                        return;
                    }
                    Err(e) => {
                        window.check_error = Some(e.to_string());
                    }
                }
                window.check_rid = None;
            }
        }

        let mut open = true;
        let mut check = false;
        egui::Window::new(format!("Configure {} provider", window.factory.id))
            .open(&mut open)
            .resizable(false)
            .show(ctx, |ui| {
                ui.add_enabled_ui(window.check_rid.is_none(), |ui| {
                    egui::Grid::new("grid").num_columns(2).show(ui, |ui| {
                        for p in window.factory.parameters {
                            if let Some(link) = p.link {
                                ui.hyperlink_to(p.name, link).on_hover_text(p.description);
                            } else {
                                ui.label(p.name).on_hover_text(p.description);
                            }
                            let res = ui.add(
                                egui::TextEdit::singleline(
                                    window.parameters.entry(p.id.to_string()).or_default(),
                                )
                                .password(true)
                                .desired_width(200.0),
                            );
                            if is_committed(&res) {
                                check = true;
                            }
                            ui.end_row();
                        }
                    });

                    ui.with_layout(Layout::right_to_left(Align::TOP), |ui| {
                        if ui.button("Save").clicked() {
                            check = true;
                        }
                        if window.check_rid.is_some() {
                            ui.spinner();
                        }
                        if let Some(error) = &window.check_error {
                            ui.colored_label(ui.visuals().error_fg_color, error);
                        }
                    });
                });
            });
        if !open {
            self.window_provider_parameters = None;
        } else if check {
            window.check_error = None;
            let tx = window.tx.clone();
            let ctx = ctx.clone();
            let rid = self.request_counter.next();
            let store = self.state.store.clone();
            let params = window.parameters.clone();
            let factory = window.factory;
            let handle = tokio::task::spawn(async move {
                let res = store.add_provider_checked(factory, &params).await;
                tx.send((rid, res)).await.unwrap();
                ctx.request_repaint();
            });
            window.check_rid = Some((rid, handle));
        }
    }

    pub(super) fn show_profile_windows(&mut self, ctx: &egui::Context) {
        let mut to_remove = vec![];
        for profile in &self.open_profiles.clone() {
            let mut open = true;
            egui::Window::new(format!("Profile \"{profile}\""))
                .open(&mut open)
                .show(ctx, |ui| {
                    self.ui_profile(ui, profile);
                });
            if !open {
                to_remove.push(profile.clone());
            }
        }
        for r in to_remove {
            self.open_profiles.remove(&r);
        }
    }

    pub(super) fn show_settings(&mut self, ctx: &egui::Context) {
        if let Some(window) = &mut self.settings_window {
            let mut open = true;
            let mut try_save = false;

            egui::Window::new("Settings")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    egui::Grid::new("grid").num_columns(2).show(ui, |ui| {
                        ui.heading("Game Data");
                        ui.end_row();

                        let mut job = LayoutJob::default();
                        job.append(
                            "pak directory:",
                            0.0,
                            TextFormat {
                                color: ui.visuals().text_color(),
                                underline: Stroke::new(1.0, ui.visuals().text_color()),
                                ..Default::default()
                            },
                        );
                        ui.label(job)
                            .on_hover_cursor(egui::CursorIcon::Help)
                            .on_hover_text("Path to \"FSD-WindowsNoEditor.pak\" or \"FSD-WinGDK.pak\" located inside the Deep Rock Galactic installation directory under \"/FSD/Content/Paks\"");
                        ui.horizontal(|ui| {
                            let res = ui.add(
                                egui::TextEdit::singleline(
                                    &mut window.drg_pak_path
                                )
                                .desired_width(300.0),
                            );
                            if res.changed() {
                                window.drg_pak_path_err = None;
                            }
                            if is_committed(&res) {
                                try_save = true;
                            }
                            if ui.button("Browse...").clicked() {
                                if let Some(fsd_pak) = rfd::FileDialog::new()
                                    .add_filter("DRG pak", &["pak"])
                                    .pick_file()
                                {
                                    window.drg_pak_path = fsd_pak.to_string_lossy().to_string();
                                    window.drg_pak_path_err = None;
                                }
                            }
                        });
                        ui.end_row();

                        ui.add_space(1.);
                        ui.end_row();

                        ui.heading("App Data");
                        ui.end_row();

                        let config_dir = &self.state.dirs.config_dir;
                        ui.label("Config directory:");
                        if ui.link(config_dir.display().to_string()).clicked() {
                            opener::open(config_dir).ok();
                        }
                        ui.end_row();

                        let cache_dir = &self.state.dirs.cache_dir;
                        ui.label("Cache directory:");
                        if ui.link(cache_dir.display().to_string()).clicked() {
                            opener::open(cache_dir).ok();
                        }
                        ui.end_row();

                        let data_dir = &self.state.dirs.data_dir;
                        ui.label("Data directory:");
                        if ui.link(data_dir.display().to_string()).clicked() {
                            opener::open(data_dir).ok();
                        }
                        ui.end_row();

                        ui.add_space(1.);
                        ui.end_row();

                        ui.heading("App Behavior");
                        ui.end_row();

                        ui.label("Confirm delete:");
                        ui.horizontal(|ui| {
                            let config = &mut self.state.config;
                            if ui
                                .add(toggle_switch(&mut config.confirm_deletion))
                                .changed()
                            {
                                config.save().unwrap();
                            }
                        });
                        ui.end_row();

                        ui.add_space(1.);
                        ui.end_row();

                        ui.heading("UI Theme");
                        ui.end_row();

                        ui.label("Color scheme:");
                        ui.horizontal(|ui| {
                            ui.horizontal(|ui| {
                                let config = &mut self.state.config;

                                egui::ComboBox::from_label("")
                                    .selected_text(
                                        {
                                            match config.gui_theme {
                                                Some(GuiTheme::Light) => "Light",
                                                Some(GuiTheme::Dark) => "Dark",
                                                None => "System",
                                            }
                                        }
                                        .to_string(),
                                    )
                                    .show_ui(ui, |ui| {
                                        let changed =
                                            ui.selectable_value(&mut config.gui_theme, Some(GuiTheme::Light), "Light").changed() ||
                                            ui.selectable_value(&mut config.gui_theme, Some(GuiTheme::Dark), "Dark").changed() ||
                                            ui.selectable_value(&mut config.gui_theme, None, "System").changed();
                                        if changed {
                                            ctx.set_visuals(config.gui_theme.map(GuiTheme::visuals).unwrap_or_else(|| self.default_visuals.clone()));
                                            config.save().unwrap();
                                        }
                                    });
                            });
                        });
                        ui.end_row();

                        ui.add_space(1.);
                        ui.end_row();

                        ui.heading("Mod Providers");
                        ui.end_row();

                        for provider_factory in ModStore::get_provider_factories() {
                            ui.label(provider_factory.id);
                            if ui.add_enabled(!provider_factory.parameters.is_empty(), egui::Button::new("\u{2699}"))
                                    .on_hover_text(format!("Open \"{}\" settings", provider_factory.id))
                                    .clicked() {
                                self.window_provider_parameters = Some(
                                    WindowProviderParameters::new(provider_factory, &self.state),
                                );
                            }
                            ui.end_row();
                        }
                    });

                    ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                        if ui.add_enabled(window.drg_pak_path_err.is_none(), egui::Button::new("Save")).clicked() {
                            try_save = true;
                        }
                        if let Some(error) = &window.drg_pak_path_err {
                            ui.colored_label(ui.visuals().error_fg_color, error);
                        }
                    });

                });
            if try_save {
                if let Err(e) = is_drg_pak(&window.drg_pak_path).context("Selected pak path is not valid") {
                    window.drg_pak_path_err = Some(e.to_string());
                } else {
                    self.state.config.drg_pak_path = Some(PathBuf::from(
                        self.settings_window.take().unwrap().drg_pak_path,
                    ));
                    self.state.config.save().unwrap();
                }
            } else if !open {
                self.settings_window = None;
            }
        }
    }

    pub(super) fn show_about(&mut self, ctx: &egui::Context) {
        if self.about_window.is_some() {
            let mut open = true;

            egui::Window::new("About")
                .open(&mut open)
                .resizable(false)
                .show(ctx, |ui| {
                    ui.add_space(10.);
                    ui.vertical_centered(|ui| {
                        let texture: &egui::TextureHandle =
                            self.header_texture_handle.get_or_insert_with(|| {
                                let image = image::load_from_memory(HEADER_PNG).unwrap();
                                let size = [image.width() as _, image.height() as _];
                                let image_buffer = image.to_rgba8();
                                let pixels = image_buffer.as_flat_samples();
                                let color_image = egui::ColorImage::from_rgba_unmultiplied(
                                    size,
                                    pixels.as_slice(),
                                );

                                ui.ctx().load_texture("header", color_image, Default::default())
                            });

                        ui.add(egui::Image::new(texture));
                    });
                    ui.add_space(10.);

                    ui.label("Third-party mod integration tool for Deep Rock Galactic.");
                    ui.label(format!(
                        "mint-easy {}, based on mint-notag v0.3.4.",
                        env!("CARGO_PKG_VERSION")
                    ));
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label("For more information about the base project, see the ");
                        ui.hyperlink_to("README", "https://github.com/Strappazzon/drg-mint-notag/blob/master/.github/README.md");
                        ui.label(".");
                    });
                    ui.add_space(10.);

                    ui.hyperlink_to("Changelog", "https://github.com/Strappazzon/drg-mint-notag/blob/-/CHANGELOG.md");
                    ui.hyperlink_to("License", "https://github.com/Strappazzon/drg-mint-notag/blob/-/LICENSE.txt");
                    ui.hyperlink_to("GitHub", "https://github.com/Strappazzon/drg-mint-notag");
                    ui.add_space(10.);

                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 0.0;
                        ui.label("App icon \"Rock\" from ");
                        ui.hyperlink_to("Icons8", "https://icons8.com/icon/6zZTdWRZoWil/rock");
                        ui.label(".");
                    });
                    ui.add_space(10.);

                    ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                        if ui.button("Close").clicked() {
                            self.about_window = None;
                        }
                    });
                });
            if !open {
                self.about_window = None;
            }
        }
    }

    pub(super) fn show_notes(&mut self, ctx: &egui::Context) {
        let mut to_remove = Vec::new();

        for (note_key, editor) in &mut self.notes_window {
            let mut open = true;
            let mod_spec = ModSpecification::new(editor.mod_url.clone());
            let mod_name = self.state.store.get_mod_info(&mod_spec)
                .map(|info| info.name.clone())
                .unwrap_or_else(|| editor.mod_url.clone());

            egui::Window::new(format!("Notes: {}", mod_name))
                .open(&mut open)
                .collapsible(true)
                .default_height(300.)
                .resizable(false)
                .show(ctx, |ui| {
                    let char_count = editor.note_text.chars().count();
                    let char_limit = 128;

                    ui.add_space(6.);
                    ui.add(
                        egui::TextEdit::singleline(&mut editor.note_text)
                            .cursor_at_end(false)
                            .desired_width(f32::INFINITY)
                            .char_limit(char_limit)
                    );
                    ui.add_space(6.);

                    ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                        if ui.button("Save").clicked() {
                            if editor.note_text.is_empty() {
                                self.state.mod_notes.notes.remove(&editor.note_key);
                            } else {
                                self.state.mod_notes.notes.insert(editor.note_key.clone(), editor.note_text.clone());
                            }
                            self.state.mod_notes.save().unwrap();
                            to_remove.push(note_key.clone());
                        }
                        ui.with_layout(egui::Layout::left_to_right(Align::TOP), |ui| {
                            ui.label(format!("{}/{} characters", char_count, char_limit));
                        });
                    });
                });

            if !open {
                to_remove.push(note_key.clone());
            }
        }

        for key in to_remove {
            self.notes_window.remove(&key);
        }
    }

    pub(super) fn show_detailed_mod_info(&mut self, ctx: &egui::Context, modio_id: u32) {
        let mut to_remove = Vec::new();

        if let Some(WindowDetailedModInfo { info }) = self.detailed_mod_info_windows.get(&modio_id) {
            let mut open = true;

            egui::Window::new(&info.name)
                .open(&mut open)
                .collapsible(false)
                .movable(true)
                // https://github.com/trumank/mint/pull/84#issuecomment-1688124034
                .resizable(false)
                .show(ctx, |ui| self.show_detailed_mod_info_inner(ui, modio_id));

            if !open {
                to_remove.push(modio_id);
            }
        }

        for id in to_remove {
            self.detailed_mod_info_windows.remove(&id);
            self.mod_details.remove(&id);
            self.fetch_mod_details_rid.remove(&id);
            self.mod_details_thumbnail_texture_handle.remove(&id);
        }
    }

    pub(super) fn show_detailed_mod_info_inner(&mut self, ui: &mut egui::Ui, modio_id: u32) {
        if let Some(mod_details) = &self.mod_details.get(&modio_id) {
            let scroll_area_height = (ui.available_height() - 60.0).clamp(0.0, f32::INFINITY);

            egui::ScrollArea::vertical()
                .max_height(scroll_area_height)
                .max_width(f32::INFINITY)
                .auto_shrink([false, false])
                .stick_to_right(true)
                .show(ui, |ui| {
                    let texture: &egui::TextureHandle = self
                        .mod_details_thumbnail_texture_handle
                        .entry(modio_id)
                        .or_insert_with(|| {
                            ui.ctx().load_texture(
                                format!("{} image", mod_details.r#mod.name),
                                {
                                    let image =
                                        image::load_from_memory(&mod_details.thumbnail).unwrap();
                                    let size = [image.width() as _, image.height() as _];
                                    let image_buffer = image.to_rgb8();
                                    let pixels = image_buffer.as_flat_samples();
                                    egui::ColorImage::from_rgb(size, pixels.as_slice())
                                },
                                Default::default(),
                            )
                        });
                    ui.vertical_centered(|ui| {
                        ui.add(egui::Image::new(texture));
                    });

                    ui.heading("Uploader");
                    ui.label(&mod_details.r#mod.submitted_by.username);
                    ui.add_space(10.0);

                    ui.heading("Description");
                    if let Some(desc) = &mod_details.r#mod.description_plaintext {
                        ui.label(desc);
                    } else {
                        ui.label("No description provided.");
                    }
                    ui.add_space(10.0);

                    ui.heading("Versions and Changelog");
                    ui.label(
                        RichText::new("Only the 10 most recent versions are shown.")
                            .color(Color32::GRAY),
                    );
                    egui::Grid::new("mod-details-available-versions")
                        .spacing(Vec2::new(3.0, 10.0))
                        .striped(true)
                        .num_columns(2)
                        .show(ui, |ui| {
                            mod_details.versions.iter().for_each(|file| {
                                if let Some(version) = &file.version {
                                    ui.label(version);
                                } else {
                                    ui.label("Unknown version");
                                }
                                if let Some(changelog) = &file.changelog {
                                    ui.add(Label::new(changelog).wrap(true));
                                } else {
                                    ui.label("N/A");
                                }
                                ui.end_row();
                            });
                        });
                    ui.add_space(10.0);

                    ui.heading("Files");
                    if let Some(file) = &mod_details.r#mod.modfile {
                        ui.horizontal(|ui| {
                            if let Some(version) = &file.version {
                                ui.label(version);
                            } else {
                                ui.label("Unknown version");
                            }
                            ui.hyperlink(&file.download.binary_url);
                        });
                    } else {
                        ui.label("No files provided.");
                    }
                });
        } else {
            ui.horizontal(|ui| {
                ui.spinner();
                ui.label("Fetching mod details from mod.io...");
            });
        }
    }
}
