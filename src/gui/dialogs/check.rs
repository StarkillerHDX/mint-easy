// Check results: the findings of all mod checks, grouped and translated into
// plain language. Overlaps name the mod whose version is used, which is the
// first in load order, because the merge keeps the first copy of a path it sees.

use std::collections::BTreeMap;

use super::chrome::{dialog_header, divider, max_body_height};
use super::*;

/// Mods that write at least one common file, in load order (first one wins).
struct OverlapGroup {
    mods: Vec<ModSpecification>,
    files: Vec<String>,
}

/// What the last check found for one mod that shares files with another.
pub(in crate::gui) struct OverlapMark {
    files: usize,
    /// Files where this mod comes first in load order, so its copy is installed.
    used: usize,
    partners: Vec<String>,
}

impl OverlapMark {
    pub(in crate::gui) fn tooltip(&self) -> String {
        let names = match self.partners.len() {
            0..=3 => self.partners.join(", "),
            n => format!("{}, and {} more", self.partners[..3].join(", "), n - 3),
        };
        let whose = if self.used == 0 {
            "The other version is installed.".to_string()
        } else if self.used == self.files {
            "This mod's version is installed.".to_string()
        } else {
            format!(
                "This mod's version is installed for {} of them.",
                self.used
            )
        };
        format!(
            "Shares {} {} with {}.\n{}\nMods often share files on purpose, for example add-ons.",
            self.files,
            if self.files == 1 { "file" } else { "files" },
            names,
            whose,
        )
    }
}

/// Marks for every mod in the report that shares files, keyed by mod URL.
pub(in crate::gui) fn overlap_marks(app: &App, report: &LintReport) -> HashMap<String, OverlapMark> {
    let mut marks: HashMap<String, OverlapMark> = HashMap::new();
    let Some(overlaps) = &report.conflicting_mods else {
        return marks;
    };
    let mut partners: HashMap<String, BTreeSet<String>> = HashMap::new();

    for specs in overlaps.values() {
        for (position, spec) in specs.iter().enumerate() {
            let mark = marks.entry(spec.url.clone()).or_insert(OverlapMark {
                files: 0,
                used: 0,
                partners: Vec::new(),
            });
            mark.files += 1;
            // the merge keeps the first copy of a path it sees
            if position == 0 {
                mark.used += 1;
            }
            let others = partners.entry(spec.url.clone()).or_default();
            others.extend(specs.iter().filter(|o| o.url != spec.url).map(|o| o.url.clone()));
        }
    }

    for (url, others) in partners {
        if let Some(mark) = marks.get_mut(&url) {
            mark.partners = others
                .iter()
                .map(|u| app.mod_name(&ModSpecification::new(u.clone())))
                .collect();
            mark.partners.sort();
        }
    }
    marks
}

/// One translated finding about a single mod.
struct ModProblem {
    spec: ModSpecification,
    what: String,
    detail: String,
    files: Vec<String>,
}

fn overlap_groups(report: &LintReport) -> Vec<OverlapGroup> {
    let Some(overlaps) = &report.conflicting_mods else {
        return Vec::new();
    };
    let mut grouped: BTreeMap<Vec<String>, (Vec<ModSpecification>, Vec<String>)> = BTreeMap::new();
    for (path, specs) in overlaps {
        let key = specs.iter().map(|s| s.url.clone()).collect::<Vec<_>>();
        let entry = grouped
            .entry(key)
            .or_insert_with(|| (specs.iter().cloned().collect(), Vec::new()));
        entry.1.push(path.clone());
    }
    grouped
        .into_values()
        .map(|(mods, files)| OverlapGroup { mods, files })
        .collect()
}

fn mod_problems(report: &LintReport) -> Vec<ModProblem> {
    let mut out: Vec<ModProblem> = Vec::new();

    let mut push = |spec: &ModSpecification, what: &str, detail: &str, files: Vec<String>| {
        out.push(ModProblem {
            spec: spec.clone(),
            what: what.to_string(),
            detail: detail.to_string(),
            files,
        });
    };

    if let Some(mods) = &report.outdated_pak_version_mods {
        for (spec, version) in mods {
            push(
                spec,
                "packed for an older game version",
                "It may not load at all. Check mod.io for a newer release.",
                vec![format!("pak format {}", version)],
            );
        }
    }
    if let Some(mods) = &report.empty_archive_mods {
        for spec in mods {
            push(
                spec,
                "the download contains no mod files",
                "Nothing of this mod can be installed. Remove it or download it again.",
                Vec::new(),
            );
        }
    }
    if let Some(mods) = &report.archive_with_only_non_pak_files_mods {
        for spec in mods {
            push(
                spec,
                "the download has no .pak file",
                "The author may have packed it wrong, so this mod does nothing.",
                Vec::new(),
            );
        }
    }
    if let Some(mods) = &report.archive_with_multiple_paks_mods {
        for spec in mods {
            push(
                spec,
                "the download contains several .pak files",
                "Only the first one is installed, so parts of this mod may be missing.",
                Vec::new(),
            );
        }
    }
    if let Some(mods) = &report.split_asset_pairs_mods {
        for (spec, files) in mods {
            push(
                spec,
                "an asset is missing its second half",
                "Incomplete assets can crash the game when they are loaded.",
                files
                    .iter()
                    .map(|(f, kind)| match kind {
                        SplitAssetPair::MissingUasset => format!("{f} is missing its .uasset"),
                        SplitAssetPair::MissingUexp => format!("{f} is missing its .uexp"),
                    })
                    .collect(),
            );
        }
    }
    if let Some(mods) = &report.shader_file_mods {
        for (spec, files) in mods {
            push(
                spec,
                "contains shader files",
                "Shader files are skipped during installation, so they have no effect.",
                files.iter().cloned().collect(),
            );
        }
    }
    if let Some(mods) = &report.asset_register_bin_mods {
        for (spec, files) in mods {
            push(
                spec,
                "contains an asset registry file",
                "It is skipped during installation, so it has no effect.",
                files.iter().cloned().collect(),
            );
        }
    }
    if let Some(mods) = &report.non_asset_file_mods {
        for (spec, files) in mods {
            push(
                spec,
                "contains files that are not game assets",
                "They are packed along but the game ignores them.",
                files.iter().cloned().collect(),
            );
        }
    }
    if let Some(mods) = &report.unmodified_game_assets_mods {
        for (spec, files) in mods {
            push(
                spec,
                "contains unchanged copies of game files",
                "Harmless, but it makes the mod larger and can mask other mods.",
                files.iter().cloned().collect(),
            );
        }
    }

    out
}

impl App {
    /// Runs every enabled check against the mods in the order they get installed.
    pub(in crate::gui) fn start_check_mods(&mut self, ctx: &egui::Context) {
        let mut mod_configs = Vec::new();
        let active_profile = self.state.mod_data.active_profile.clone();
        self.state
            .mod_data
            .for_each_enabled_mod(&active_profile, |mc| mod_configs.push(mc.clone()));
        // same ordering as the apply run, so the named winner is the real one
        mod_configs.sort_by_key(|k| -k.priority);
        let mods = mod_configs
            .into_iter()
            .map(|c| c.spec)
            .collect::<Vec<_>>();

        let mut enabled = self.lint_options.enabled_set();
        if self.state.config.drg_pak_path.is_none() {
            enabled.remove(&LintId::UNMODIFIED_GAME_ASSETS);
        }

        self.check_scanned = mods.len();
        self.lint_report = None;
        self.overlap_marks.clear();
        self.banner = None;
        self.lints_toggle_window = None;
        self.lint_report_window = Some(WindowLintReport);
        self.lint_rid = Some(message::LintMods::send(
            &mut self.request_counter,
            self.state.store.clone(),
            mods,
            enabled,
            self.state.config.drg_pak_path.clone(),
            self.tx.clone(),
            ctx.clone(),
        ));
    }

    pub(in crate::gui) fn show_check_results(&mut self, ctx: &egui::Context) {
        if self.lint_report_window.is_none() {
            return;
        }

        let mut close = false;
        let mut recheck = false;
        let mut open_options = false;
        let mut disable_mod: Option<ModSpecification> = None;
        let mut open_page: Option<String> = None;

        let scanned = self.check_scanned;
        let report = self.lint_report.take();

        egui::Window::new("check-results")
            .title_bar(false)
            .resizable(false)
            .collapsible(false)
            .anchor(Align2::CENTER_CENTER, [0.0, 0.0])
            .frame(egui::Frame::window(&ctx.style()).inner_margin(egui::Margin::ZERO))
            .show(ctx, |ui| {
                ui.set_width(640.0);
                let subtitle = format!("{scanned} mods scanned");
                if dialog_header(ui, "Check results", Some(&subtitle), true) {
                    close = true;
                }

                let Some(report) = &report else {
                    egui::Frame::none()
                        .inner_margin(egui::Margin::symmetric(16.0, 18.0))
                        .show(ui, |ui| {
                            ui.horizontal(|ui| {
                                ui.spinner();
                                ui.label(
                                    RichText::new(format!("Checking {scanned} mods."))
                                        .color(theme::pal().text_dim),
                                );
                            });
                        });
                    return;
                };

                let overlaps = overlap_groups(report);
                let problems = mod_problems(report);

                egui::ScrollArea::vertical()
                    .max_height(max_body_height(ui, 190.0))
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        if !overlaps.is_empty() {
                            section_heading(
                                ui,
                                &format!(
                                    "{} {}",
                                    overlaps.len(),
                                    if overlaps.len() == 1 {
                                        "overlap"
                                    } else {
                                        "overlaps"
                                    }
                                ),
                                theme::pal().accent_fg,
                            );
                            section_note(
                                ui,
                                "These mods change some of the same files. That is often fine, \
                                 for example with add-ons. Where it matters, the version of the \
                                 mod higher in your list is used.",
                            );
                            for (i, group) in overlaps.iter().enumerate() {
                                self.overlap_item(ui, i, group);
                            }
                        }

                        if !problems.is_empty() {
                            section_heading(
                                ui,
                                &format!(
                                    "{} mod {}",
                                    problems.len(),
                                    if problems.len() == 1 {
                                        "problem"
                                    } else {
                                        "problems"
                                    }
                                ),
                                theme::pal().err,
                            );
                            for (i, problem) in problems.iter().enumerate() {
                                let name = self.mod_name(&problem.spec);
                                if let Some(action) = problem_item(ui, i, problem, &name) {
                                    match action {
                                        ProblemAction::Disable => {
                                            disable_mod = Some(problem.spec.clone())
                                        }
                                        ProblemAction::OpenPage => {
                                            open_page = Some(problem.spec.url.clone())
                                        }
                                    }
                                }
                            }
                        }

                        let affected = overlaps
                            .iter()
                            .flat_map(|c| c.mods.iter())
                            .chain(problems.iter().map(|p| &p.spec))
                            .map(|s| s.url.clone())
                            .collect::<std::collections::HashSet<_>>();
                        let clean = scanned.saturating_sub(affected.len());
                        section_heading(ui, "Everything else", theme::pal().ok);
                        egui::Frame::none()
                            .inner_margin(egui::Margin {
                                left: 16.0,
                                right: 16.0,
                                top: 0.0,
                                bottom: 12.0,
                            })
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("{clean} mods passed all checks."))
                                        .size(12.0)
                                        .color(theme::pal().ok),
                                );
                                if self.state.config.drg_pak_path.is_none() {
                                    ui.label(
                                        RichText::new(
                                            "The check for unchanged game files was skipped \
                                             because the game folder is not set.",
                                        )
                                        .size(11.0)
                                        .color(theme::pal().text_faint),
                                    );
                                }
                            });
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
                                if ui.button("RE-CHECK").clicked() {
                                    recheck = true;
                                }
                                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                                    if ui
                                        .link(
                                            RichText::new("Check options")
                                                .size(11.0)
                                                .color(theme::pal().text_dim)
                                                .underline(),
                                        )
                                        .on_hover_text("Choose which checks run")
                                        .clicked()
                                    {
                                        open_options = true;
                                    }
                                });
                            },
                        );
                    });
            });

        self.lint_report = report;

        if let Some(url) = open_page {
            opener::open(url).ok();
        }
        if let Some(spec) = disable_mod {
            let profile = self.state.mod_data.active_profile.clone();
            self.state.mod_data.any_mod_mut(&profile, |mc, _| {
                if mc.spec.url == spec.url {
                    mc.enabled = false;
                }
                false
            });
            self.state.mod_data.save().unwrap();
        }
        if open_options {
            self.lints_toggle_window = Some(WindowLintsToggle);
        }
        if recheck {
            self.start_check_mods(ctx);
        } else if close {
            self.lint_report_window = None;
            self.lint_rid = None;
        }
    }

    pub(in crate::gui) fn mod_name(&self, spec: &ModSpecification) -> String {
        self.state
            .store
            .get_mod_info(spec)
            .map(|i| i.name)
            .unwrap_or_else(|| spec.url.clone())
    }

    fn overlap_item(&self, ui: &mut Ui, index: usize, group: &OverlapGroup) {
        let names = group
            .mods
            .iter()
            .map(|s| self.mod_name(s))
            .collect::<Vec<_>>();
        let detail = format!(
            "Share {} {}.",
            group.files.len(),
            if group.files.len() == 1 { "file" } else { "files" }
        );
        item_frame(ui, theme::pal().accent_fg, |ui| {
            // one row per mod, so several names never read as a single long name
            for (i, name) in names.iter().enumerate() {
                let winner = i == 0;
                ui.horizontal(|ui| {
                    ui.spacing_mut().item_spacing.x = 8.0;
                    let (rect, _) =
                        ui.allocate_exact_size(egui::vec2(10.0, 18.0), egui::Sense::hover());
                    let (size, color) = if winner {
                        (7.0, theme::pal().accent_fg)
                    } else {
                        (5.0, theme::pal().knob_off)
                    };
                    ui.painter().rect_filled(
                        egui::Rect::from_center_size(rect.center(), egui::vec2(size, size)),
                        0.0,
                        color,
                    );
                    let mut text = RichText::new(name).size(12.5);
                    text = if winner {
                        text.color(theme::pal().text_bright).strong()
                    } else {
                        text.color(theme::pal().text_dim)
                    };
                    // truncate, or a very long mod name widens the whole dialog
                    ui.add(Label::new(text).truncate(true)).on_hover_text(name);
                    if winner {
                        ui.label(
                            RichText::new("this version is used")
                                .size(11.0)
                                .color(theme::pal().text_faint),
                        );
                    }
                });
            }
            ui.add_space(2.0);
            ui.label(RichText::new(detail).size(12.0).color(theme::pal().text_by));
            files_fold(ui, format!("overlap-{index}"), &group.files);
        });
    }
}

enum ProblemAction {
    Disable,
    OpenPage,
}

fn problem_item(
    ui: &mut Ui,
    index: usize,
    problem: &ModProblem,
    name: &str,
) -> Option<ProblemAction> {
    let mut action = None;
    item_frame(ui, theme::pal().err, |ui| {
        ui.add(
            Label::new(
                RichText::new(format!("{name}: {}", problem.what))
                    .size(12.5)
                    .color(theme::pal().text_bright)
                    .strong(),
            )
            .wrap(true),
        );
        ui.label(RichText::new(&problem.detail).size(12.0).color(theme::pal().text_by));
        ui.horizontal(|ui| {
            if problem.spec.url.starts_with("https://") && ui.button("Open mod page").clicked() {
                action = Some(ProblemAction::OpenPage);
            }
            if ui
                .button("Disable mod")
                .on_hover_text("Turn this mod off in the current profile")
                .clicked()
            {
                action = Some(ProblemAction::Disable);
            }
        });
        files_fold(ui, format!("problem-{index}"), &problem.files);
    });
    action
}

/// Explanatory line under a section heading, for findings that are usually harmless.
fn section_note(ui: &mut Ui, text: &str) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 0.0,
            bottom: 8.0,
        })
        .show(ui, |ui| {
            ui.label(RichText::new(text).size(11.5).color(theme::pal().text_faint));
        });
}

fn section_heading(ui: &mut Ui, text: &str, color: Color32) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 14.0,
            bottom: 8.0,
        })
        .show(ui, |ui| {
            ui.label(
                RichText::new(text.to_uppercase())
                    .size(11.0)
                    .color(color)
                    .strong(),
            );
        });
}

// Card with a colored left bar, matching the error strips.
fn item_frame(ui: &mut Ui, accent: Color32, content: impl FnOnce(&mut Ui)) {
    egui::Frame::none()
        .inner_margin(egui::Margin {
            left: 16.0,
            right: 16.0,
            top: 0.0,
            bottom: 8.0,
        })
        .show(ui, |ui| {
            let res = egui::Frame::none()
                .fill(theme::pal().bottom_bar)
                .stroke(Stroke::new(1.0, theme::pal().border))
                .inner_margin(egui::Margin {
                    left: 13.0,
                    right: 12.0,
                    top: 10.0,
                    bottom: 10.0,
                })
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.spacing_mut().item_spacing.y = 3.0;
                    content(ui);
                })
                .response;
            let rect = res.rect;
            ui.painter().rect_filled(
                egui::Rect::from_min_size(rect.min, egui::vec2(3.0, rect.height())),
                0.0,
                accent,
            );
        });
}

fn files_fold(ui: &mut Ui, id: String, files: &[String]) {
    if files.is_empty() {
        return;
    }
    egui::CollapsingHeader::new(
        RichText::new("Show files")
            .size(11.0)
            .color(theme::pal().text_faint),
    )
    .id_source(id)
    .show(ui, |ui| {
        for f in files.iter().take(50) {
            ui.label(RichText::new(f).size(11.0).color(theme::pal().text_dim));
        }
        if files.len() > 50 {
            ui.label(
                RichText::new(format!("and {} more", files.len() - 50))
                    .size(11.0)
                    .color(theme::pal().text_faint),
            );
        }
    });
}
