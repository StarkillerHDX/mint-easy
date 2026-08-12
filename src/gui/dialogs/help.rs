// Help page: the one place in the app where longer explanations live, so every
// other screen can stay short. Opened from the bottom bar and from first run.

use super::chrome::{dialog_header, divider, max_body_height};
use super::*;
use crate::gui::mod_list::category_badge;

pub(in crate::gui) struct WindowHelp;

/// One point in a topic, either plain text or a row badge with its meaning.
enum Point {
    Text(&'static str),
    Badge {
        letter: &'static str,
        kind: BadgeKind,
        text: &'static str,
    },
}

/// Named rather than colored here, because the topics are a constant and the
/// colors belong to whichever scheme is in use when the page is drawn.
enum BadgeKind {
    Verified,
    Approved,
    Sandbox,
    Required,
}

impl BadgeKind {
    /// Letter color and outline color, matching the badges on the mod rows.
    fn colors(&self) -> (Color32, Color32) {
        let p = theme::pal();
        match self {
            BadgeKind::Verified => (p.ok, p.ok),
            BadgeKind::Approved => (p.warn, p.warn),
            BadgeKind::Sandbox => (p.err, p.err),
            BadgeKind::Required => (p.text, p.text_faint),
        }
    }
}

const BODY_WIDTH: f32 = 596.0;

/// Help topics: a heading and the points listed under it.
const TOPICS: &[(&str, &[Point])] = &[
    (
        "What this app does",
        &[
            Point::Text(
                "Deep Rock Galactic reads its mods from a single file. This app downloads the \
                 mods you picked, merges them into that file, and puts it into your game folder \
                 together with a small loader file.",
            ),
            Point::Text(
                "UNINSTALL ALL removes both files again, so the game is back to its normal \
                 state. Your profiles and downloaded mods stay on your computer.",
            ),
            Point::Text(
                "Mods loaded this way do not go through the mod menu inside the game. The \
                 loader switches that menu off while it is installed.",
            ),
        ],
    ),
    (
        "Setting it up",
        &[
            Point::Text(
                "The app looks for your game folder by itself. If it did not find it, set it in \
                 the settings under Game.",
            ),
            Point::Text(
                "Mods from mod.io need an access token, which is a long text that proves the \
                 app may download on your behalf. The settings dialog opens the right mod.io \
                 page for you. Without a token you can still use mod files stored on your \
                 computer.",
            ),
            Point::Text(
                "Add mods by pasting a mod.io link into the field at the top, by dropping .pak \
                 files onto the window, or with IMPORT MY MODS if you are already subscribed to \
                 mods on mod.io.",
            ),
            Point::Text(
                "A mod file you drop in is copied into the app, so you can move or delete the \
                 file you dropped without losing the mod.",
            ),
        ],
    ),
    (
        "Everyday use",
        &[
            Point::Text(
                "Switching a mod on or off only changes your list. The game sees the change \
                 after you press APPLY CHANGES, so press it after every change.",
            ),
            Point::Text(
                "CHECK UPDATES asks mod.io what changed since the last check, so it usually \
                 finishes in a second and says how many mods it asked about. When it finds new \
                 versions, a card lists them and one button installs them all.",
            ),
            Point::Text(
                "If you think an update was missed, use \"Check all again\" in the settings. It \
                 reads every mod from scratch and takes a few minutes.",
            ),
            Point::Text(
                "A profile is one list of mods. Keep one for playing alone and one for your \
                 group, and switch between them before you apply.",
            ),
            Point::Text(
                "The list can be filtered by tag and searched by name. While a filter is on, \
                 mods cannot be dragged into a new order.",
            ),
        ],
    ),
    (
        "Playing with other people",
        &[
            Point::Text(
                "The letters on each row come from the mod's page on mod.io and say how it is \
                 categorised there.",
            ),
            Point::Badge {
                letter: "V",
                kind: BadgeKind::Verified,
                text: "Verified: it changes nothing about the gameplay, and your progress \
                       counts as normal.",
            },
            Point::Badge {
                letter: "A",
                kind: BadgeKind::Approved,
                text: "Approved: it changes the gameplay and your progress still counts. \
                       Everyone in the mission should have it.",
            },
            Point::Badge {
                letter: "S",
                kind: BadgeKind::Sandbox,
                text: "Sandbox: the mod manager inside the game would turn off progress for \
                       these. Loaded through this app they behave like any other mod.",
            },
            Point::Badge {
                letter: "R",
                kind: BadgeKind::Required,
                text: "Tagged \"required by all\" on mod.io, which is the author's advice that \
                       everyone in the lobby needs it.",
            },
            Point::Text(
                "Nothing here is enforced by the app or the game. Many mods still do part of \
                 their work when only the host has them, for example when they change how a \
                 mission spawns enemies, while mods that add or change what players see are \
                 the ones that usually need everyone.",
            ),
        ],
    ),
    (
        "When something does not work",
        &[
            Point::Text(
                "\"Deep Rock Galactic is running\" means the game holds the file that has to be \
                 written. Close the game and press RETRY.",
            ),
            Point::Text(
                "\"mod.io login expired\" means the access token is no longer accepted. Create \
                 a new one and paste it into the settings.",
            ),
            Point::Text(
                "If a mod cannot be downloaded, for example because it was taken off mod.io, it \
                 is left out and the summary says how many were skipped. Everything else is \
                 installed normally.",
            ),
            Point::Text(
                "CHECK MODS looks through your list for mods that change the same files and for \
                 broken downloads. Mods sharing files is usually fine and often intended.",
            ),
            Point::Text(
                "If the mod menu inside the game appears anyway, or no mod loads at all, add \
                 -disablemodding to the game's launch options in Steam and start the game again.",
            ),
            Point::Text(
                "If the game behaves strangely, turn off the mods you added last, apply again, \
                 and try once more.",
            ),
        ],
    ),
];

impl App {
    pub(in crate::gui) fn show_help(&mut self, ctx: &egui::Context) {
        if self.help_window.is_none() {
            return;
        }
        let mut close = false;

        egui::Window::new("help")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                ui.set_width(640.0);
                if dialog_header(ui, "Help", Some("how this app works"), true) {
                    close = true;
                }

                egui::ScrollArea::vertical()
                    .max_height(max_body_height(ui, 190.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for (index, (title, points)) in TOPICS.iter().enumerate() {
                            if index > 0 {
                                divider(ui);
                            }
                            topic(ui, title, points);
                        }
                    });

                divider(ui);
                egui::Frame::none()
                    .inner_margin(egui::Margin::symmetric(16.0, 13.0))
                    .show(ui, |ui| {
                        ui.allocate_ui_with_layout(
                            egui::vec2(ui.available_width(), 32.0),
                            Layout::right_to_left(Align::Center),
                            |ui| {
                                if ui
                                    .add(
                                        egui::Button::new(
                                            RichText::new("CLOSE").color(Color32::BLACK).strong(),
                                        )
                                        .fill(theme::pal().accent),
                                    )
                                    .clicked()
                                {
                                    close = true;
                                }
                            },
                        );
                    });
            });

        if close {
            self.help_window = None;
        }
    }
}

fn topic(ui: &mut Ui, title: &str, points: &[Point]) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 14.0,
            bottom: 12.0,
        })
        .show(ui, |ui| {
            // pinned width, or a long line grows the whole window
            ui.set_max_width(BODY_WIDTH);
            ui.label(
                RichText::new(title.to_uppercase())
                    .size(11.0)
                    .color(theme::pal().accent_fg)
                    .strong(),
            );
            ui.add_space(8.0);

            for point in points {
                match point {
                    Point::Text(text) => {
                        paragraph(ui, text, BODY_WIDTH);
                    }
                    Point::Badge { letter, kind, text } => {
                        let (color, border) = kind.colors();
                        ui.horizontal_top(|ui| {
                            ui.spacing_mut().item_spacing.x = 10.0;
                            category_badge(ui, letter, color, border);
                            paragraph(ui, text, BODY_WIDTH - 28.0);
                        });
                    }
                }
                ui.add_space(7.0);
            }
        });
}

fn paragraph(ui: &mut Ui, text: &str, width: f32) {
    ui.vertical(|ui| {
        ui.set_max_width(width);
        ui.add(Label::new(RichText::new(text).size(12.5).color(theme::pal().text)).wrap(true));
    });
}
