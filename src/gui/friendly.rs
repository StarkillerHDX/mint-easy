// Friendly-error layer: maps raw provider/integration errors to one-line banner
// strips (what happened, what still works, one action) with raw details behind
// a "Technical details" fold. Central mapping lives in friendly_error().

use std::sync::OnceLock;

use super::theme;
use eframe::egui::{self, Align, Color32, Layout, RichText, Stroke, Ui};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BannerSource {
    Apply,
    Update,
    AddMod,
    CheckMods,
    Uninstall,
    Import,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BannerKind {
    Attention,
    Failure,
    Success,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum BannerAction {
    RenewToken,
    Retry(BannerSource),
    RemoveMod(String),
    LaunchGame,
    Dismiss,
}

#[derive(Debug, Clone)]
pub(super) struct BannerButton {
    pub label: &'static str,
    pub action: BannerAction,
    pub primary: bool,
}

#[derive(Debug, Clone)]
pub(super) struct Banner {
    pub kind: BannerKind,
    pub headline: String,
    pub sub: String,
    pub buttons: Vec<BannerButton>,
    /// Contents of the fold; empty hides it entirely.
    pub technical: String,
    pub fold_label: &'static str,
    /// Raw error text is shown monospace, plain lists of mod names are not.
    pub mono: bool,
}

// ==================== ERROR MAPPING ====================

pub(super) fn friendly_error(
    source: BannerSource,
    e: &anyhow::Error,
    mod_ref: Option<(&str, &str)>, // (display name, spec url) of the mod being worked on
) -> Banner {
    let technical = format!("{e:#}");

    if is_auth_error(e) {
        let sub = match source {
            BannerSource::Import => "Renew your mod.io login to read your account.",
            _ => "Installed mods keep working. Renew to download updates.",
        };
        return Banner {
            kind: BannerKind::Attention,
            headline: "mod.io login expired.".into(),
            sub: sub.into(),
            buttons: vec![BannerButton {
                label: "RENEW",
                action: BannerAction::RenewToken,
                primary: true,
            }],
            technical,
            fold_label: "Technical details",
            mono: true,
        };
    }

    if is_file_locked(e) {
        let sub = match source {
            BannerSource::Uninstall => "Close it to remove mods.",
            _ => "Close it to apply mod changes.",
        };
        return Banner {
            kind: BannerKind::Attention,
            headline: "Deep Rock Galactic is running.".into(),
            sub: sub.into(),
            buttons: vec![BannerButton {
                label: "RETRY",
                action: BannerAction::Retry(source),
                primary: false,
            }],
            technical,
            fold_label: "Technical details",
            mono: true,
        };
    }

    if is_offline(e) {
        return Banner {
            kind: BannerKind::Attention,
            headline: "Could not reach mod.io.".into(),
            sub: "Check your internet connection and retry.".into(),
            buttons: vec![BannerButton {
                label: "RETRY",
                action: BannerAction::Retry(source),
                primary: false,
            }],
            technical,
            fold_label: "Technical details",
            mono: true,
        };
    }

    if is_mod_gone(e) {
        return match (source, mod_ref) {
            (BannerSource::AddMod, _) => Banner {
                kind: BannerKind::Failure,
                headline: "That mod could not be found on mod.io.".into(),
                sub: "Check the link and try again.".into(),
                buttons: vec![BannerButton {
                    label: "OK",
                    action: BannerAction::Dismiss,
                    primary: false,
                }],
                technical,
                fold_label: "Technical details",
                mono: true,
            },
            (_, Some((name, url))) => Banner {
                kind: BannerKind::Failure,
                headline: format!("\"{name}\" is no longer on mod.io."),
                sub: "The game was not changed.".into(),
                buttons: vec![
                    BannerButton {
                        label: "REMOVE MOD",
                        action: BannerAction::RemoveMod(url.to_string()),
                        primary: false,
                    },
                    BannerButton {
                        label: "OK",
                        action: BannerAction::Dismiss,
                        primary: false,
                    },
                ],
                technical,
                fold_label: "Technical details",
                mono: true,
            },
            (_, None) => Banner {
                kind: BannerKind::Failure,
                headline: "A mod is no longer on mod.io.".into(),
                sub: "The game was not changed.".into(),
                buttons: vec![BannerButton {
                    label: "OK",
                    action: BannerAction::Dismiss,
                    primary: false,
                }],
                technical,
                fold_label: "Technical details",
                mono: true,
            },
        };
    }

    let sub = match source {
        BannerSource::Apply => "The game was not changed.",
        BannerSource::Update => "The update check stopped. Installed mods keep working.",
        BannerSource::AddMod => "The mod was not added.",
        BannerSource::CheckMods => "The scan did not finish.",
        BannerSource::Uninstall => "Mods may still be installed.",
        BannerSource::Import => "Nothing was added to your profile.",
    };
    Banner {
        fold_label: "Technical details",
        mono: true,
        kind: BannerKind::Failure,
        headline: "Something went wrong.".into(),
        sub: sub.into(),
        buttons: vec![BannerButton {
            label: "OK",
            action: BannerAction::Dismiss,
            primary: false,
        }],
        technical,
    }
}

pub(super) fn is_auth_error(e: &anyhow::Error) -> bool {
    let typed = e.chain().any(|c| {
        c.downcast_ref::<modio::Error>()
            .map_or(false, |m| m.is_auth())
    });
    // text fallback: an expired token renders as "authentication error: Unauthorized"
    typed || format!("{e:#}").to_lowercase().contains("authentication error")
}

// The provider's own contexts for a mod that vanished from mod.io; matched
// narrowly so unrelated "not found" wording cannot land in this branch.
static RE_MOD_MISSING: OnceLock<regex::Regex> = OnceLock::new();
fn re_mod_missing() -> &'static regex::Regex {
    RE_MOD_MISSING.get_or_init(|| {
        regex::Regex::new(
            r"mod \d+ not found|file \d+ for mod \d+ not found|no mods returned for mod name_id",
        )
        .unwrap()
    })
}

pub(super) fn is_mod_gone(e: &anyhow::Error) -> bool {
    let http_404 = e.chain().any(|c| {
        c.downcast_ref::<modio::Error>()
            .and_then(|m| m.status())
            .map_or(false, |s| s == reqwest::StatusCode::NOT_FOUND)
    });
    http_404 || re_mod_missing().is_match(&format!("{e:#}"))
}

/// A local mod whose file was moved or deleted. The file provider only matches paths that
/// exist, so a vanished one leaves no provider willing to take the spec at all.
pub(super) fn is_local_file_gone(e: &anyhow::Error) -> bool {
    format!("{e:#}").contains("Could not find mod provider for")
}

fn is_file_locked(e: &anyhow::Error) -> bool {
    // ERROR_SHARING_VIOLATION / ERROR_LOCK_VIOLATION while the game holds the pak or DLL
    let by_code = e.chain().any(|c| {
        c.downcast_ref::<std::io::Error>()
            .map_or(false, |io| matches!(io.raw_os_error(), Some(32) | Some(33)))
    });
    // fs_err hides the code from the chain; std's "(os error N)" suffix is stable
    let text = format!("{e:#}");
    by_code || text.contains("(os error 32)") || text.contains("(os error 33)")
}

pub(super) fn is_offline(e: &anyhow::Error) -> bool {
    e.chain().any(|c| {
        c.downcast_ref::<reqwest::Error>()
            .map_or(false, |r| r.is_connect() || r.is_timeout())
    })
}

/// Demo banners for automated window captures (MINT_EASY_DEMO_BANNER).
pub(super) fn demo_banner(name: &str) -> Option<Banner> {
    match name {
        // strings shaped like the real errors so the demos exercise the real mapping
        "auth" => Some(friendly_error(
            BannerSource::Update,
            &anyhow::anyhow!("authentication error: Unauthorized: Unauthorized"),
            None,
        )),
        "running" => Some(friendly_error(
            BannerSource::Apply,
            &anyhow::anyhow!(
                "failed to open file `mods_P.pak`: The process cannot access the file \
                 because it is being used by another process. (os error 32)"
            ),
            None,
        )),
        "gone" => Some(friendly_error(
            BannerSource::Apply,
            &anyhow::anyhow!("mod 2325531 not found"),
            Some(("RGB Bots", "https://mod.io/g/drg/m/rgb-bots")),
        )),
        _ => None,
    }
}

// ==================== STRIP RENDERING ====================

/// Draws the banner strip plus its technical-details fold. Returns a clicked action.
pub(super) fn banner_ui(ui: &mut Ui, banner: &Banner) -> Option<BannerAction> {
    let mut clicked = None;

    let accent = match banner.kind {
        BannerKind::Attention => theme::pal().accent_fg,
        BannerKind::Failure => theme::pal().err,
        BannerKind::Success => theme::pal().ok,
    };

    let response = egui::Frame::none()
        .fill(theme::pal().panel)
        .stroke(Stroke::new(1.0, theme::pal().border))
        .inner_margin(egui::Margin {
            left: 17.0,
            right: 14.0,
            top: 11.0,
            bottom: 11.0,
        })
        .show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    for button in banner.buttons.iter().rev() {
                        let res = if button.primary {
                            ui.add(
                                egui::Button::new(
                                    RichText::new(button.label).color(Color32::BLACK).strong(),
                                )
                                .fill(theme::pal().accent),
                            )
                        } else {
                            ui.button(button.label)
                        };
                        if res.clicked() {
                            clicked = Some(button.action.clone());
                        }
                    }

                    ui.with_layout(Layout::top_down(Align::LEFT), |ui| {
                        ui.spacing_mut().item_spacing.y = 2.0;
                        ui.label(
                            RichText::new(&banner.headline)
                                .color(theme::pal().text_bright)
                                .strong(),
                        );
                        ui.label(RichText::new(&banner.sub).size(11.0).color(theme::pal().text_by));
                    });
                });
            });
        })
        .response;

    // left accent bar painted over the frame edge to mark severity
    let rect = response.rect;
    ui.painter().rect_filled(
        egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
        0.0,
        accent,
    );

    if !banner.technical.is_empty() {
        let monospace = banner.mono;
        egui::CollapsingHeader::new(
            RichText::new(banner.fold_label)
                .size(11.0)
                .color(theme::pal().text_faint),
        )
        .id_source("banner-fold")
        .show(ui, |ui| {
            // scrolls: an apply can list hundreds of mods behind Details
            egui::ScrollArea::vertical()
                .max_height(super::panel_list_height(ui, 180.0))
                .auto_shrink([false, true])
                .id_source("banner-fold-body")
                .show(ui, |ui| {
                    let mut text = RichText::new(&banner.technical).size(11.0).color(theme::pal().text_dim);
                    if monospace {
                        text = text.monospace();
                    }
                    ui.label(text);
                });
            if ui.small_button("Copy").clicked() {
                ui.output_mut(|o| o.copied_text = banner.technical.clone());
            }
        });
    }
    ui.add_space(6.0);

    clicked
}
