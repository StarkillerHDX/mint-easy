// First-run dialog: one dialog with two rows. The game path is pre-detected with
// a Change escape, the mod.io token is optional with a browser link and a test
// call. Every value here can also be changed later in the settings dialog.

use super::chrome::{accent_button, dialog_header, divider, form_label, section};
use super::settings::{display_game_dir, resolve_game_install, TokenStatus};
use super::*;

pub(in crate::gui) struct WindowFirstRun {
    game_dir: String,
    game_pak: Option<PathBuf>,
    game_err: Option<String>,
    token: String,
    token_status: TokenStatus,
    finish_after_check: bool,
    tx: Sender<(RequestID, Result<()>)>,
    rx: Receiver<(RequestID, Result<()>)>,
    check_rid: Option<(RequestID, JoinHandle<()>)>,
}

impl WindowFirstRun {
    pub(in crate::gui) fn new(state: &State) -> Self {
        // State::init already ran Steam detection into the default config
        let (game_dir, game_pak) = match &state.config.drg_pak_path {
            Some(p) if is_drg_pak(p).is_ok() => (display_game_dir(p), Some(p.clone())),
            _ => (String::new(), None),
        };
        let (tx, rx) = mpsc::channel(10);
        Self {
            game_dir,
            game_pak,
            game_err: None,
            token: String::new(),
            token_status: TokenStatus::NoToken,
            finish_after_check: false,
            tx,
            rx,
            check_rid: None,
        }
    }
}

impl App {
    pub(in crate::gui) fn show_first_run(&mut self, ctx: &egui::Context) {
        if self.first_run_window.is_none() {
            return;
        }

        let mut finish_now = false;
        {
            let window = self.first_run_window.as_mut().unwrap();
            while let Ok((rid, res)) = window.rx.try_recv() {
                if window.check_rid.as_ref().map_or(false, |r| rid == r.0) {
                    window.check_rid = None;
                    match res {
                        Ok(()) => {
                            window.token_status = TokenStatus::Valid;
                            if window.finish_after_check {
                                finish_now = true;
                            }
                        }
                        Err(e) => {
                            window.token_status = TokenStatus::Invalid(format!("{e:#}"));
                            window.finish_after_check = false;
                        }
                    }
                }
            }
        }
        if finish_now {
            self.finish_first_run();
            return;
        }

        let mut do_start = false;
        let mut do_skip_token = false;
        let mut do_test = false;
        let mut pick_folder = false;
        let mut open_help = false;

        let window = self.first_run_window.as_mut().unwrap();

        egui::Window::new("first-run")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                // as wide as the settings dialog, so the install path shows in full
                ui.set_width(600.0);
                ui.spacing_mut().item_spacing.y = 6.0;

                dialog_header(
                    ui,
                    "First-time setup",
                    Some("everything can be changed later in settings"),
                    false,
                );

                section(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 10.0;

                    ui.horizontal(|ui| {
                        form_label(ui, FORM_LABEL_W, "GAME", None);
                        okmark(ui, window.game_pak.is_some());
                        let (text, text_color, stroke) = if window.game_pak.is_some() {
                            (
                                window.game_dir.as_str(),
                                theme::pal().text,
                                Stroke::new(1.0, theme::pal().ok),
                            )
                        } else {
                            (
                                "Select your Deep Rock Galactic folder",
                                theme::pal().text_faint,
                                Stroke::new(1.0, theme::pal().border_light),
                            )
                        };
                        let field_width = ui.available_width() - 88.0;
                        egui::Frame::none()
                            .fill(theme::pal().bg)
                            .stroke(stroke)
                            .inner_margin(egui::Margin::symmetric(11.0, 8.0))
                            .show(ui, |ui| {
                                ui.set_width(field_width - 22.0);
                                ui.add(
                                    Label::new(RichText::new(text).size(12.0).color(text_color))
                                        .truncate(true),
                                );
                            });
                        if ui.button("Change").clicked() {
                            pick_folder = true;
                        }
                    });
                    if let Some(err) = &window.game_err {
                        ui.label(RichText::new(err).size(11.0).color(theme::pal().err));
                    }

                    ui.horizontal(|ui| {
                        form_label(ui, FORM_LABEL_W, "MOD.IO ACCOUNT", None);
                        okmark(ui, matches!(window.token_status, TokenStatus::Valid));
                        let res = ui.add_enabled(
                            window.check_rid.is_none(),
                            egui::TextEdit::singleline(&mut window.token)
                                .password(true)
                                .hint_text("Paste access token")
                                .desired_width(ui.available_width() - 168.0)
                                .margin(egui::Margin::symmetric(11.0, 8.0)),
                        );
                        if res.changed() {
                            window.token_status = TokenStatus::NoToken;
                        }
                        if accent_button(ui, "Get token")
                            .on_hover_text(
                                "Opens mod.io in your browser. Create a token under \
                                 \"Personal Access Token\" (any name, Read access) and paste it \
                                 here. It only lets this app download mods.",
                            )
                            .clicked()
                        {
                            opener::open("https://mod.io/me/access#tokens").ok();
                        }
                        if ui
                            .add_enabled(
                                window.check_rid.is_none() && !window.token.trim().is_empty(),
                                egui::Button::new("Test"),
                            )
                            .on_hover_text("Check the token against mod.io")
                            .clicked()
                        {
                            do_test = true;
                        }
                    });

                    ui.horizontal(|ui| {
                        ui.add_space(120.0);
                        match &window.token_status {
                            TokenStatus::Checking | TokenStatus::Pending => {
                                ui.spinner();
                                ui.label(
                                    RichText::new("Checking token")
                                        .size(11.0)
                                        .color(theme::pal().text_dim),
                                );
                            }
                            TokenStatus::Invalid(e) => {
                                ui.label(
                                    RichText::new("Token not accepted. Paste the full token.")
                                        .size(11.0)
                                        .color(theme::pal().err),
                                )
                                .on_hover_text(e);
                            }
                            TokenStatus::Valid => {
                                ui.label(
                                    RichText::new("Token works.").size(11.0).color(theme::pal().ok),
                                );
                            }
                            TokenStatus::NoToken => {
                                ui.label(
                                    RichText::new("Optional. Needed only for mods from mod.io.")
                                        .size(11.0)
                                        .color(theme::pal().text_faint),
                                );
                                if ui
                                    .link(
                                        RichText::new("Skip and use local files only.")
                                            .size(11.0)
                                            .color(theme::pal().text_dim),
                                    )
                                    .clicked()
                                {
                                    do_skip_token = true;
                                }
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
                            let start = ui.add_enabled(
                                window.game_pak.is_some() && window.check_rid.is_none(),
                                egui::Button::new(
                                    RichText::new("START").color(Color32::BLACK).strong(),
                                )
                                .fill(theme::pal().accent),
                            );
                            let start = if window.game_pak.is_none() {
                                start.on_disabled_hover_text("Select your game folder first")
                            } else {
                                start
                            };
                            if start.clicked() {
                                do_start = true;
                            }
                            if window.check_rid.is_some() {
                                ui.spinner();
                            }
                            ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                if ui
                                    .link(
                                        RichText::new("Help")
                                            .size(11.0)
                                            .color(theme::pal().text_dim)
                                            .underline(),
                                    )
                                    .on_hover_text("What this app does and how to use it")
                                    .clicked()
                                {
                                    open_help = true;
                                }
                            });
                        });
                    });
                });

        if pick_folder {
            if let Some(dir) = rfd::FileDialog::new().pick_folder() {
                let window = self.first_run_window.as_mut().unwrap();
                window.game_dir = dir.to_string_lossy().to_string();
                match resolve_game_install(&window.game_dir) {
                    Ok(pak) => {
                        window.game_dir = display_game_dir(&pak);
                        window.game_pak = Some(pak);
                        window.game_err = None;
                    }
                    Err(msg) => {
                        window.game_pak = None;
                        window.game_err = Some(msg);
                    }
                }
            }
        }
        if open_help {
            self.help_window = Some(WindowHelp);
        }
        if do_test {
            self.spawn_first_run_token_check(ctx, false);
        }
        if do_skip_token {
            let window = self.first_run_window.as_mut().unwrap();
            window.token.clear();
            if window.game_pak.is_some() {
                self.finish_first_run();
                return;
            }
        }
        if do_start {
            let window = self.first_run_window.as_mut().unwrap();
            if window.token.trim().is_empty()
                || matches!(window.token_status, TokenStatus::Valid)
            {
                self.finish_first_run();
            } else {
                self.spawn_first_run_token_check(ctx, true);
            }
        }
    }

    fn spawn_first_run_token_check(&mut self, ctx: &egui::Context, finish_after: bool) {
        let Some(factory) = ModStore::get_provider_factories().find(|f| f.id == "modio") else {
            return;
        };
        let window = self.first_run_window.as_mut().unwrap();
        let token = window.token.trim().to_string();
        if token.is_empty() {
            return;
        }
        let params = HashMap::from([("oauth".to_string(), token)]);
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
        window.finish_after_check = finish_after;
    }

    fn finish_first_run(&mut self) {
        let window = self.first_run_window.take().unwrap();
        self.state.config.drg_pak_path = window.game_pak;
        let token = window.token.trim();
        if !token.is_empty() {
            let params = HashMap::from([("oauth".to_string(), token.to_string())]);
            if let Some(factory) = ModStore::get_provider_factories().find(|f| f.id == "modio") {
                self.state.store.add_provider(factory, &params).ok();
            }
            self.state
                .config
                .provider_parameters
                .insert("modio".to_string(), params);
        }
        self.state.config.save().unwrap();
    }
}

fn okmark(ui: &mut Ui, ok: bool) {
    ui.allocate_ui_with_layout(
        egui::vec2(16.0, 24.0),
        Layout::centered_and_justified(egui::Direction::LeftToRight),
        |ui| {
            if ok {
                ui.label(RichText::new("\u{2713}").size(13.0).color(theme::pal().ok));
            }
        },
    );
}
