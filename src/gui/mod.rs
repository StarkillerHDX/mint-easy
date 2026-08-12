mod dialogs;
mod filters;
mod find_string;
mod friendly;
mod message;
mod mod_list;
mod named_combobox;
mod request_counter;
mod theme;
mod toggle_switch;
mod updates;

//#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")] // hide console window on Windows in release

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::ops::RangeInclusive;
use std::time::Instant;
use std::{
    collections::{HashMap, HashSet},
    ops::DerefMut,
    path::{Path, PathBuf},
};

use anyhow::{anyhow, Result};
use fs_err as fs;
use sha2::Digest;
use eframe::egui::{Label, RichText};
use eframe::{
    egui::{self, FontSelection, Layout, TextFormat, Ui},
    emath::{Align, Align2},
    epaint::{text::LayoutJob, Color32, Stroke},
};
use strum::{EnumIter, IntoEnumIterator};
use tokio::{
    sync::mpsc::{self, Receiver, Sender},
    task::JoinHandle,
};
use tracing::{debug, warn};

use crate::mod_lints::{LintId, LintReport, SplitAssetPair};
use crate::state::SortingConfig;
use crate::Dirs;
use crate::{
    integrate::uninstall,
    is_drg_pak,
    providers::{
        ApprovalStatus, FetchProgress, LatestVersion, ModInfo, ModSpecification, ModStore,
        ModioTags, ProviderFactory, RequiredStatus,
    },
    state::{ModConfig, ModData_v0_2_0 as ModData, ModNotes_v0_0_0 as ModNotes, ModOrGroup, ModProfile, State},
};
use find_string::FindString;
use message::MessageHandle;
use request_counter::{RequestCounter, RequestID};

use self::dialogs::*;
use self::friendly::{Banner, BannerAction, BannerButton, BannerKind, BannerSource};
use self::filters::ModTag;
use self::message::ModDetails;
use self::toggle_switch::{toggle_switch, toggle_switch_keyed};
use self::updates::{UpdatesAction, UpdatesFound};

pub fn gui(dirs: Dirs, args: Option<Vec<String>>) -> Result<()> {
    // Set by automated window captures so test launches do not steal keyboard focus.
    let activate = std::env::var_os("MINT_EASY_INACTIVE_WINDOW").is_none();
    // Checked before State::init, which writes a default config on first launch.
    let first_run = !dirs.config_dir.join("config.json").exists();
    let options = eframe::NativeOptions {
        centered: true,
        viewport: egui::ViewportBuilder::default()
            .with_active(activate)
            .with_inner_size([1200.0, 820.0])
            // below this the mod rows start truncating names and badges
            .with_min_inner_size([860.0, 560.0])
            .with_drag_and_drop(true)
            .with_icon(std::sync::Arc::new(egui::IconData {
                rgba: image::load_from_memory(include_bytes!("../../assets/icon-gui.ico"))
                    .unwrap()
                    .to_rgba8()
                    .to_vec(),
                width: 32,
                height: 32,
            })),
        ..Default::default()
    };
    eframe::run_native(
        &format!("mint-easy {}", env!("CARGO_PKG_VERSION")),
        options,
        Box::new(move |cc| Box::new(App::new(cc, dirs, args, first_run).unwrap())),
    )
    .map_err(|e| anyhow!("{e}"))?;
    Ok(())
}

pub mod colors {
    use eframe::epaint::Color32;

    pub const AMBER: Color32 = Color32::from_rgb(255, 191, 0);

    pub const DARK_GREEN: Color32 = Color32::DARK_GREEN;
    pub const DARKER_GREEN: Color32 = Color32::from_rgb(0, 80, 0);

    pub const DARK_RED: Color32 = Color32::DARK_RED;
    pub const DARKER_RED: Color32 = Color32::from_rgb(110, 0, 0);

    pub const GOLD: Color32 = Color32::from_rgb(200, 170, 100);
    pub const DARK_GOLD: Color32 = Color32::from_rgb(150, 125, 70);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum GuiTheme {
    Light,
    Dark,
}

/// How much room one mod takes in the list. The sizes live in `theme::metrics`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, serde::Serialize, serde::Deserialize)]
pub enum RowSize {
    #[default]
    Compact,
    Large,
}

#[derive(PartialEq, Debug, EnumIter, Clone, Copy, serde::Serialize, serde::Deserialize)]
pub enum SortBy {
    Enabled,
    Name,
    Priority,
    Provider,
    RequiredStatus,
    ApprovalCategory,
}

impl SortBy {
    fn as_str(&self) -> &'static str {
        match self {
            SortBy::Enabled => "Enabled",
            SortBy::Name => "Name",
            SortBy::Priority => "Priority",
            SortBy::Provider => "Provider",
            SortBy::RequiredStatus => "RequiredByAll",
            SortBy::ApprovalCategory => "Approval",
        }
    }
}

const HEADER_PNG: &[u8] = include_bytes!("../../assets/header.png");

pub struct App {
    args: Option<Vec<String>>,
    tx: Sender<message::Message>,
    rx: Receiver<message::Message>,
    state: State,
    resolve_mod: String,
    resolve_mod_rid: Option<MessageHandle<()>>,
    integrate_rid: Option<MessageHandle<ApplyProgress>>,
    apply_summary: Option<ApplySummary>,
    update_rid: Option<MessageHandle<message::UpdateCheck>>,
    updates_found: Option<UpdatesFound>,
    has_run_init: bool,
    /// Last desktop color scheme seen, so a change to it can be answered.
    system_light: bool,
    request_counter: RequestCounter,
    window_provider_parameters: Option<WindowProviderParameters>,
    search_string: String,
    tag_filter: BTreeSet<ModTag>,
    scroll_to_match: bool,
    focus_search: bool,
    settings_window: Option<WindowSettings>,
    first_run_window: Option<WindowFirstRun>,
    help_window: Option<WindowHelp>,
    import_window: Option<WindowImport>,
    import_rid: Option<MessageHandle<()>>,
    banner: Option<Banner>,
    about_window: Option<WindowAbout>,
    notes_window: HashMap<String, WindowNotes>,
    header_texture_handle: Option<egui::TextureHandle>,
    last_action: Option<LastAction>,
    open_profiles: HashSet<String>,
    lint_rid: Option<MessageHandle<()>>,
    lint_report_window: Option<WindowLintReport>,
    lint_report: Option<LintReport>,
    /// Overlaps the last check found, kept so the rows can mark them afterwards.
    overlap_marks: HashMap<String, OverlapMark>,
    check_scanned: usize,
    lints_toggle_window: Option<WindowLintsToggle>,
    lint_options: LintOptions,
    pending_delete: Option<usize>,
    detailed_mod_info_windows: HashMap<u32, WindowDetailedModInfo>,
    mod_details: HashMap<u32, ModDetails>,
    fetch_mod_details_rid: HashMap<u32, MessageHandle<()>>,
    mod_details_thumbnail_texture_handle: HashMap<u32, egui::TextureHandle>,
    thumbnail_bytes: HashMap<u32, Vec<u8>>,
    thumbnail_textures: HashMap<u32, egui::TextureHandle>,
    thumbnail_failed: HashSet<u32>,
    fetch_thumbnail_rid: HashMap<u32, MessageHandle<()>>,
    /// Forces the drag-drop overlay on, since a capture cannot produce a real drag.
    demo_drop: bool,
    extract_rid: Option<MessageHandle<()>>,
}

struct LintOptions {
    archive_with_multiple_paks: bool,
    archive_with_only_non_pak_files: bool,
    asset_register_bin: bool,
    conflicting: bool,
    empty_archive: bool,
    outdated_pak_version: bool,
    shader_files: bool,
    non_asset_files: bool,
    split_asset_pairs: bool,
    unmodified_game_assets: bool,
}

impl Default for LintOptions {
    // every check runs unless the user turns one off
    fn default() -> Self {
        Self {
            archive_with_multiple_paks: true,
            archive_with_only_non_pak_files: true,
            asset_register_bin: true,
            conflicting: true,
            empty_archive: true,
            outdated_pak_version: true,
            shader_files: true,
            non_asset_files: true,
            split_asset_pairs: true,
            unmodified_game_assets: true,
        }
    }
}

impl LintOptions {
    fn enabled_set(&self) -> BTreeSet<LintId> {
        [
            (LintId::ARCHIVE_WITH_MULTIPLE_PAKS, self.archive_with_multiple_paks),
            (
                LintId::ARCHIVE_WITH_ONLY_NON_PAK_FILES,
                self.archive_with_only_non_pak_files,
            ),
            (LintId::ASSET_REGISTRY_BIN, self.asset_register_bin),
            (LintId::CONFLICTING, self.conflicting),
            (LintId::EMPTY_ARCHIVE, self.empty_archive),
            (LintId::OUTDATED_PAK_VERSION, self.outdated_pak_version),
            (LintId::SHADER_FILES, self.shader_files),
            (LintId::NON_ASSET_FILES, self.non_asset_files),
            (LintId::SPLIT_ASSET_PAIRS, self.split_asset_pairs),
            (LintId::UNMODIFIED_GAME_ASSETS, self.unmodified_game_assets),
        ]
        .into_iter()
        .filter_map(|(lint, enabled)| enabled.then_some(lint))
        .collect()
    }
}

struct LastAction {
    timestamp: Instant,
    status: LastActionStatus,
}

impl LastAction {
    fn success(msg: String) -> Self {
        Self {
            timestamp: Instant::now(),
            status: LastActionStatus::Success(msg),
        }
    }

    fn failure(msg: String) -> Self {
        Self {
            timestamp: Instant::now(),
            status: LastActionStatus::Failure(msg),
        }
    }

    fn timeago(&self) -> String {
        let duration = Instant::now().duration_since(self.timestamp);
        let seconds = duration.as_secs();
        if seconds < 60 {
            format!("{}s ago", seconds)
        } else if seconds < 3600 {
            format!("{}m ago", seconds / 60)
        } else {
            ">1h ago".into()
        }
    }
}

enum LastActionStatus {
    Success(String),
    Failure(String),
}

impl App {
    fn new(
        cc: &eframe::CreationContext,
        dirs: Dirs,
        args: Option<Vec<String>>,
        first_run: bool,
    ) -> Result<Self> {
        theme::install_fonts(&cc.egui_ctx);

        cc.egui_ctx.style_mut(|style| {
            style.interaction.selectable_labels = false;
            theme::tune_style(style);
        });

        let (tx, rx) = mpsc::channel(10);
        let state = State::init(dirs)?;
        let first_run_window = first_run.then(|| WindowFirstRun::new(&state));

        let mut app = Self {
            args,
            tx,
            rx,
            request_counter: Default::default(),
            state,
            resolve_mod: Default::default(),
            resolve_mod_rid: None,
            integrate_rid: None,
            apply_summary: None,
            update_rid: None,
            updates_found: None,
            has_run_init: false,
            system_light: false,
            window_provider_parameters: None,
            search_string: Default::default(),
            tag_filter: Default::default(),
            scroll_to_match: false,
            focus_search: false,
            settings_window: None,
            first_run_window,
            help_window: None,
            import_window: None,
            import_rid: None,
            banner: None,
            about_window: None,
            notes_window: HashMap::default(),
            header_texture_handle: None,
            last_action: None,
            open_profiles: Default::default(),
            lint_rid: None,
            lint_report_window: None,
            lint_report: None,
            overlap_marks: HashMap::default(),
            check_scanned: 0,
            lints_toggle_window: None,
            lint_options: LintOptions::default(),
            pending_delete: None,
            detailed_mod_info_windows: HashMap::default(),
            mod_details: HashMap::default(),
            fetch_mod_details_rid: HashMap::default(),
            mod_details_thumbnail_texture_handle: HashMap::default(),
            thumbnail_bytes: HashMap::default(),
            thumbnail_textures: HashMap::default(),
            thumbnail_failed: HashSet::default(),
            fetch_thumbnail_rid: HashMap::default(),
            demo_drop: std::env::var_os("MINT_EASY_DEMO_DROP").is_some(),
            extract_rid: None,
        };

        // Test hooks so automated window captures can show a dialog or banner.
        if let Ok(w) = std::env::var("MINT_EASY_OPEN_WINDOW") {
            match w.as_str() {
                "settings" => app.settings_window = Some(WindowSettings::new(&app.state)),
                "about" => app.about_window = Some(WindowAbout),
                "help" => app.help_window = Some(WindowHelp),
                "firstrun" => app.first_run_window = Some(WindowFirstRun::new(&app.state)),
                "check" => app.start_check_mods(&cc.egui_ctx),
                "overlaps" => {
                    // the marks left on the rows are the subject, not the results dialog
                    app.start_check_mods(&cc.egui_ctx);
                    app.lint_report_window = None;
                }
                "import" => app.start_import(&cc.egui_ctx),
                "apply" => app.start_apply(&cc.egui_ctx),
                "modinfo" => {
                    let profile = app.state.mod_data.active_profile.clone();
                    let mut first = None;
                    app.state.mod_data.for_each_enabled_mod(&profile, |mc| {
                        if first.is_none() {
                            first = app.state.store.get_mod_info(&mc.spec);
                        }
                    });
                    if let Some(info) = first {
                        if let Some(id) = info.modio_id {
                            app.detailed_mod_info_windows
                                .insert(id, WindowDetailedModInfo { info });
                        }
                    }
                }
                _ => {}
            }
        }
        if std::env::var_os("MINT_EASY_DEMO_DELETE").is_some() {
            app.pending_delete = Some(0);
        }
        if let Ok(p) = std::env::var("MINT_EASY_DEMO_ADD") {
            app.resolve_mod = p;
            let specs = app.parse_mods();
            message::ResolveMods::send(&mut app, &cc.egui_ctx, specs, false);
        }
        if let Ok(b) = std::env::var("MINT_EASY_DEMO_BANNER") {
            app.banner = friendly::demo_banner(&b);
        }
        if let Ok(f) = std::env::var("MINT_EASY_DEMO_FILTER") {
            app.tag_filter = filters::parse_filter(&f);
        }
        if std::env::var_os("MINT_EASY_DEMO_UPDATES").is_some() {
            app.updates_found = Some(updates::demo_found(&app));
        }
        if let Ok(c) = std::env::var("MINT_EASY_DEMO_CHECKING") {
            if c == "waiting" {
                crate::providers::modio::note_rate_limit(42);
            }
            app.update_rid = Some(MessageHandle {
                rid: app.request_counter.next(),
                handle: tokio::task::spawn(std::future::pending::<()>()),
                state: updates::demo_progress(&app, &c),
            });
        }
        if let Ok(p) = std::env::var("MINT_EASY_DEMO_PROGRESS") {
            if p == "summary" || p == "skipped" {
                let mut names = Vec::new();
                let mut left_out = Vec::new();
                let profile = app.state.mod_data.active_profile.clone();
                let mut total = 0;
                app.state.mod_data.for_each_enabled_mod(&profile, |mc| {
                    total += 1;
                    let name = app
                        .state
                        .store
                        .get_mod_info(&mc.spec)
                        .map(|i| i.name)
                        .unwrap_or_else(|| mc.spec.url.clone());
                    if names.len() < 3 {
                        names.push(name);
                    } else if p == "skipped" && left_out.len() < 2 {
                        left_out.push(format!("{name}: no longer on mod.io"));
                    }
                });
                let installed = total - left_out.len();
                app.apply_summary = Some(ApplySummary {
                    installed,
                    updated: names.len(),
                    unchanged: installed - names.len(),
                    updated_names: names,
                    skipped: left_out,
                });
            } else {
                let state = dialogs::demo_state(&app, &p);
                app.integrate_rid = Some(MessageHandle {
                    rid: app.request_counter.next(),
                    handle: tokio::task::spawn(std::future::pending::<()>()),
                    state,
                });
            }
        }

        Ok(app)
    }

    fn parse_mods(&self) -> Vec<ModSpecification> {
        self.resolve_mod
            .lines()
            .map(|l| l.trim())
            .filter(|l| !l.is_empty())
            .map(|l| {
                ModSpecification::new(self.adopt_local_file(l).unwrap_or_else(|| l.to_string()))
            })
            .collect()
    }

    /// Copies a mod added from disk into the app's own folder and returns that path, so the
    /// file it came from can be moved or deleted without the profile losing the mod.
    fn adopt_local_file(&self, line: &str) -> Option<String> {
        let source = Path::new(line);
        let store = self.state.dirs.local_mods();
        if !source.is_file() || source.starts_with(&store) {
            return None;
        }
        // the hash names the folder, not the file, so the list still shows the chosen name
        let stored = || -> Result<PathBuf> {
            let data = fs::read(source)?;
            let hash = hex::encode(sha2::Sha256::digest(&data));
            let dir = store.join(&hash[..16]);
            let dest = dir.join(source.file_name().unwrap_or(source.as_os_str()));
            if !dest.is_file() {
                fs::create_dir_all(&dir)?;
                fs::write(&dest, &data)?;
            }
            Ok(dest)
        };
        match stored() {
            Ok(dest) => Some(dest.to_string_lossy().into_owned()),
            Err(e) => {
                warn!("keeping {line} where it is, copying it failed: {e:#}");
                None
            }
        }
    }

    fn build_mod_string(mods: &Vec<ModConfig>) -> String {
        let mut string = String::new();
        for m in mods {
            if m.enabled {
                string.push_str(&m.spec.url);
                string.push('\n');
            }
        }
        string
    }

    fn get_sorting_config(&self) -> Option<SortingConfig> {
        self.state.config.sorting_config.clone()
    }

    fn update_sorting_config(&mut self, sort_category: Option<SortBy>, is_ascending: bool) {
        self.state.config.sorting_config = sort_category.map(|sort_category| SortingConfig {
            sort_category,
            is_ascending,
        });
        self.state.config.save().unwrap();
    }

    fn launch_game(&self) {
        let Some(args) = self.args.clone() else {
            return;
        };
        tokio::task::spawn_blocking(move || {
            let mut iter = args.iter();
            if let Some(exe) = iter.next() {
                std::process::Command::new(exe).args(iter).spawn().ok();
            }
        });
    }

    fn start_apply(&mut self, ctx: &egui::Context) {
        let Some(pak_path) = self.state.config.drg_pak_path.clone() else {
            return;
        };
        self.apply_summary = None;
        self.updates_found = None;
        let mut mod_configs = Vec::new();
        let active_profile = self.state.mod_data.active_profile.clone();
        self.state
            .mod_data
            .for_each_enabled_mod(&active_profile, |mc| {
                mod_configs.push(mc.clone());
            });
        mod_configs.sort_by_key(|k| -k.priority);
        let mods = mod_configs.into_iter().map(|c| c.spec).collect();

        self.last_action = None;
        self.banner = None;
        self.integrate_rid = Some(message::Integrate::send(
            &mut self.request_counter,
            self.state.store.clone(),
            mods,
            pak_path,
            self.tx.clone(),
            ctx.clone(),
        ));
    }

    fn start_uninstall(&mut self) {
        self.last_action = None;
        self.banner = None;
        if let Some(pak_path) = &self.state.config.drg_pak_path {
            let mut mods = HashSet::default();
            let active_profile = self.state.mod_data.active_profile.clone();
            self.state
                .mod_data
                .for_each_enabled_mod(&active_profile, |mc| {
                    if let Some(modio_id) = self
                        .state
                        .store
                        .get_mod_info(&mc.spec)
                        .and_then(|i| i.modio_id)
                    {
                        mods.insert(modio_id);
                    }
                });

            debug!("uninstalling mods: pak_path = {}", pak_path.display());
            match uninstall(pak_path, mods) {
                Ok(()) => {
                    self.last_action =
                        Some(LastAction::success("DLL hook and mods removed".to_string()));
                }
                Err(e) => {
                    self.banner = Some(friendly::friendly_error(
                        BannerSource::Uninstall,
                        &e,
                        None,
                    ));
                }
            }
        }
    }

    fn open_modio_token_dialog(&mut self) {
        if let Some(factory) = ModStore::get_provider_factories().find(|f| f.id == "modio") {
            self.window_provider_parameters =
                Some(WindowProviderParameters::new(factory, &self.state));
        }
    }

    /// One answer for both the overlay and the drop itself, so they cannot disagree.
    fn accepts_dropped_files(&self) -> bool {
        self.integrate_rid.is_none()
            && self.update_rid.is_none()
            && self.first_run_window.is_none()
    }

    /// Shown while files are dragged over the window, naming the profile they land in.
    fn ui_drop_overlay(&self, ctx: &egui::Context) {
        let hovering = self.demo_drop || ctx.input(|i| !i.raw.hovered_files.is_empty());
        if !hovering || !self.accepts_dropped_files() {
            return;
        }

        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("drop_overlay"),
        ));
        let rect = ctx.screen_rect();
        painter.rect_filled(rect, 0.0, theme::pal().drop_scrim);
        painter.rect_filled(rect, 0.0, theme::pal().drop_tint);

        let frame = rect.shrink(12.0);
        let stroke = egui::Stroke::new(2.0, theme::pal().accent_fg);
        for [a, b] in [
            [frame.left_top(), frame.right_top()],
            [frame.right_top(), frame.right_bottom()],
            [frame.left_bottom(), frame.right_bottom()],
            [frame.left_top(), frame.left_bottom()],
        ] {
            painter.extend(egui::Shape::dashed_line(&[a, b], stroke, 8.0, 6.0));
        }

        // offsets are uneven because Bahnschrift's line box sits high, as in glyph_centered
        painter.text(
            rect.center() + egui::vec2(0.0, -1.0),
            Align2::CENTER_BOTTOM,
            format!("Drop to add to \"{}\"", self.state.mod_data.active_profile),
            egui::FontId::proportional(14.0),
            theme::pal().accent_fg,
        );
        painter.text(
            rect.center() + egui::vec2(0.0, 8.0),
            Align2::CENTER_TOP,
            ".pak and .zip files are added as local mods",
            egui::FontId::proportional(11.0),
            theme::pal().text_dim,
        );
    }

    fn handle_banner_action(&mut self, ctx: &egui::Context, action: BannerAction) {
        match action {
            BannerAction::Dismiss => {
                self.banner = None;
                self.apply_summary = None;
            }
            BannerAction::LaunchGame => self.launch_game(),
            BannerAction::RenewToken => {
                self.banner = None;
                self.open_modio_token_dialog();
            }
            BannerAction::Retry(source) => {
                self.banner = None;
                match source {
                    BannerSource::Apply => self.start_apply(ctx),
                    BannerSource::Update => message::UpdateCache::send(self, ctx, false),
                    BannerSource::Uninstall => self.start_uninstall(),
                    BannerSource::AddMod => {
                        message::ResolveMods::send(self, ctx, self.parse_mods(), false)
                    }
                    BannerSource::CheckMods => self.start_check_mods(ctx),
                    BannerSource::Import => self.start_import(ctx),
                }
            }
            BannerAction::RemoveMod(url) => {
                let profile = self.state.mod_data.active_profile.clone();
                if let Some(p) = self
                    .state
                    .mod_data
                    .deref_mut()
                    .deref_mut()
                    .profiles
                    .get_mut(&profile)
                {
                    p.mods
                        .retain(|m| !matches!(m, ModOrGroup::Individual(mc) if mc.spec.url == url));
                }
                self.state.mod_data.save().unwrap();
                self.banner = None;
            }
        }
    }
}


impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, frame: &mut eframe::Frame) {
        // eframe reports the desktop scheme here and replaces our visuals with its
        // own plain ones whenever it changes, so both are answered in one place
        let system_light = matches!(frame.info().system_theme, Some(eframe::Theme::Light));
        if !self.has_run_init || system_light != self.system_light {
            self.has_run_init = true;
            self.system_light = system_light;
            theme::set_system_scheme(system_light);
            theme::set_row_size(self.state.config.row_size);
            theme::apply(ctx, self.state.config.gui_theme);
        }

        // message handling
        while let Ok(msg) = self.rx.try_recv() {
            msg.handle(self);
        }

        // begin draw

        self.show_first_run(ctx);
        self.show_help(ctx);
        self.show_import(ctx);
        self.show_apply_progress(ctx);
        self.show_update_progress(ctx);
        self.show_provider_parameters(ctx);
        self.show_profile_windows(ctx);
        self.show_about(ctx);
        self.show_settings(ctx);
        self.show_notes(ctx);
        self.show_lints_toggle(ctx);
        self.show_check_results(ctx);

        let modio_ids = self
            .detailed_mod_info_windows
            .keys()
            .copied()
            .collect::<Vec<_>>();

        for modio_id in modio_ids {
            self.show_detailed_mod_info(ctx, modio_id);
        }

        egui::TopBottomPanel::bottom("bottom_panel")
            .frame(
                egui::Frame::default()
                    .fill(theme::pal().bottom_bar)
                    .inner_margin(egui::Margin::symmetric(12.0, 10.0)),
            )
            .show(ctx, |ui| {
            ui.set_enabled(self.first_run_window.is_none());
            ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                ui.add_enabled_ui(
                    self.integrate_rid.is_none()
                        && self.update_rid.is_none()
                        && self.lint_rid.is_none()
                        && self.detailed_mod_info_windows.is_empty()
                        && self.fetch_mod_details_rid.is_empty()
                        && self.state.config.drg_pak_path.is_some(),
                    |ui| {
                        if let Some(args) = &self.args {
                            if ui
                                .button("LAUNCH GAME")
                                .on_hover_ui(|ui| {
                                    for arg in args {
                                        ui.label(arg);
                                    }
                                })
                                .clicked()
                            {
                                self.launch_game();
                            }
                        }

                        ui.add_enabled_ui(self.state.config.drg_pak_path.is_some(), |ui| {
                            let mut button = ui
                                .add(egui::Button::new(
                                    RichText::new("APPLY CHANGES").color(Color32::BLACK).strong(),
                                )
                                .fill(theme::pal().accent))
                                .on_hover_text("Write the enabled mods into the game. Run this after every change.");
                            if self.state.config.drg_pak_path.is_none() {
                                button = button
                                    .on_disabled_hover_text("Game not found. Set the game folder in the settings.");
                            }

                            if button.clicked() {
                                self.start_apply(ctx);
                            }
                        });

                        if ui
                            .button("CHECK UPDATES")
                            .on_hover_text(
                                "Ask mod.io what changed since the last check. Quick, because \
                                 only the changed mods are read again. The settings have a full \
                                 re-check.",
                            )
                            .clicked()
                        {
                            message::UpdateCache::send(self, ctx, false);
                        }

                        ui.add_enabled_ui(self.state.config.drg_pak_path.is_some(), |ui| {
                            let mut button = ui
                                .button("UNINSTALL ALL")
                                .on_hover_text("Remove all mods from the game folder. Your profiles and downloads stay.");
                            if self.state.config.drg_pak_path.is_none() {
                                button = button
                                    .on_disabled_hover_text("Game not found. Set the game folder in the settings.");
                            }
                            if button.clicked() {
                                self.start_uninstall();
                            }
                        });

                    },
                );
                if self.update_rid.is_some() {
                    if ui.button("Cancel").clicked() {
                        self.update_rid.take().unwrap().handle.abort();
                    }
                    ui.spinner();
                }
                if ui
                    .add_enabled(
                        self.lint_rid.is_none(),
                        egui::Button::new("CHECK MODS"),
                    )
                    .on_hover_text("Scan this profile for overlapping mods and broken files")
                    .clicked()
                {
                    self.start_check_mods(ctx);
                }
                if ui
                    .button("\u{2699}")
                    .on_hover_text("Open settings")
                    .clicked()
                {
                    self.settings_window = Some(WindowSettings::new(&self.state));
                }
                if ui
                    .button("\u{2139}")
                    .on_hover_text("About the app")
                    .clicked()
                {
                    self.about_window = Some(WindowAbout);
                }
                if ui.button("?").on_hover_text("How this app works").clicked() {
                    self.help_window = Some(WindowHelp);
                }
                ui.with_layout(egui::Layout::left_to_right(Align::TOP), |ui| {
                    if let Some(last_action) = &self.last_action {
                        let (color, msg) = match &last_action.status {
                            LastActionStatus::Success(msg) => (theme::pal().ok, msg),
                            LastActionStatus::Failure(msg) => (theme::pal().err, msg),
                        };

                        ui.ctx().request_repaint(); // for continuously updating time
                        let mut job = LayoutJob::default();
                        job.append(
                            msg,
                            0.0,
                            TextFormat {
                                color,
                                ..Default::default()
                            },
                        );
                        job.append(
                            &format!("  ({})", last_action.timeago()),
                            0.0,
                            TextFormat {
                                color: theme::pal().text_dim,
                                ..Default::default()
                            },
                        );
                        // truncate so long errors cannot bleed into the buttons
                        ui.add(Label::new(job).truncate(true)).on_hover_text(msg);
                    }
                });
            });
        });
        egui::CentralPanel::default().show(ctx, |ui| {
            ui.set_enabled(
                self.integrate_rid.is_none()
                    && self.update_rid.is_none()
                    && self.lint_rid.is_none()
                    && self.first_run_window.is_none(),
            );

            let mut banner_action = None;
            if let Some(banner) = &self.banner {
                banner_action = friendly::banner_ui(ui, banner);
            } else if let Some(summary) = &self.apply_summary {
                banner_action = friendly::banner_ui(ui, &summary.banner(self.args.is_some()));
            }
            if let Some(action) = banner_action {
                self.handle_banner_action(ctx, action);
            }

            match self.show_updates_found(ui) {
                Some(UpdatesAction::ApplyNow) => self.start_apply(ctx),
                Some(UpdatesAction::Dismiss) => self.updates_found = None,
                None => {}
            }

            // profile selection

            let buttons = |ui: &mut Ui, mod_data: &mut ModData| {
                if ui
                    .button("Copy list")
                    .on_hover_text_at_pointer(
                        "Copy the enabled mods as a list of links, e.g. to share with your team",
                    )
                    .clicked()
                {
                    let mut mods = Vec::new();
                    let active_profile = mod_data.active_profile.clone();
                    mod_data.for_each_enabled_mod(&active_profile, |mc| {
                        mods.push(mc.clone());
                    });
                    let mods = Self::build_mod_string(&mods);
                    ui.output_mut(|o| o.copied_text = mods);
                }
                // TODO find better icon, flesh out multiple-view usage, fix GUI locking
                /*
                if ui
                    .button("pop out")
                    .on_hover_text_at_pointer("Pop out")
                    .clicked()
                {
                    self.open_profiles.insert(mod_data.active_profile.clone());
                }
                */
            };

            let active_profile = self.state.mod_data.active_profile.clone();
            let active_mods = {
                let mut count = 0;
                self.state.mod_data.for_each_enabled_mod(&active_profile, |_| {
                    count += 1;
                });
                count
            };
            let total_mods = self.state.mod_data.profiles[&active_profile].mods.len();

            if named_combobox::ui(
                ui,
                "profile",
                self.state.mod_data.deref_mut().deref_mut(),
                Some(buttons),
                Some((active_mods, total_mods)),
                self.state.config.confirm_deletion,
            ) {
                self.state.mod_data.save().unwrap();
                // both describe the profile they were built for
                self.updates_found = None;
                self.overlap_marks.clear();
            }

            // re-read: the row above can delete or rename the active profile
            let active_profile = self.state.mod_data.active_profile.clone();

            ui.separator();

            ui.with_layout(egui::Layout::right_to_left(Align::TOP), |ui| {
                let search_string = &mut self.search_string;
                let lower = search_string.to_lowercase();
                let any_matches = self.state.mod_data.any_mod(&active_profile, |mc, _| {
                    self.state
                        .store
                        .get_mod_info(&mc.spec)
                        .map(|i| i.name.to_lowercase().contains(&lower))
                        .unwrap_or(false)
                });

                let mut text_edit = egui::TextEdit::singleline(search_string)
                    .hint_text("Search")
                    .desired_width(240.)
                    .margin(egui::Margin::symmetric(10.0, 7.0));
                if !any_matches {
                    text_edit = text_edit.text_color(ui.visuals().error_fg_color);
                }
                let res = ui.add(text_edit);
                if res.changed() {
                    self.scroll_to_match = true;
                }
                if res.lost_focus()
                    && ui.input(|i| {
                        i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)
                    })
                {
                    *search_string = String::new();
                    self.scroll_to_match = false;
                } else if self.focus_search {
                    res.request_focus();
                    self.focus_search = false;
                }

                if self.resolve_mod_rid.is_some() {
                    ui.spinner();
                }

                let has_token = self
                    .state
                    .config
                    .provider_parameters
                    .get("modio")
                    .and_then(|p| p.get("oauth"))
                    .is_some_and(|t| !t.is_empty());
                let import = ui
                    .add_enabled(
                        has_token && self.import_rid.is_none(),
                        egui::Button::new("IMPORT MY MODS"),
                    )
                    .on_hover_text("Add the mods you are subscribed to on mod.io");
                if import
                    .on_disabled_hover_text(
                        "Add your mod.io access token in the settings first.",
                    )
                    .clicked()
                {
                    self.start_import(ctx);
                }

                // define multiline layouter to be able to show multiple lines in a single line widget
                let font_id = FontSelection::default().resolve(ui.style());
                let text_color = ui.visuals().widgets.inactive.text_color();
                let mut multiline_layouter = move |ui: &Ui, text: &str, wrap_width: f32| {
                    let layout_job = LayoutJob::simple(
                        text.to_string(),
                        font_id.clone(),
                        text_color,
                        wrap_width,
                    );
                    ui.fonts(|f| f.layout_job(layout_job))
                };

                let resolve = ui.add_enabled(
                    self.resolve_mod_rid.is_none(),
                    egui::TextEdit::singleline(&mut self.resolve_mod)
                        .layouter(&mut multiline_layouter)
                        .hint_text("Add a mod: paste a mod.io link or drop .pak files here")
                        .desired_width(ui.available_width())
                        .margin(egui::Margin::symmetric(10.0, 7.0)),
                );
                if is_committed(&resolve) {
                    message::ResolveMods::send(self, ctx, self.parse_mods(), false);
                }
            });
            ui.add_space(6.);

            let profile = self.state.mod_data.active_profile.clone();

            // fixed row height so mixed-height children all center against the same box
            ui.allocate_ui_with_layout(
                egui::vec2(ui.available_width(), 30.0),
                egui::Layout::left_to_right(Align::Center),
                |ui| {
                ui.label("Sort by: ");

                let (mut sort_category, mut is_ascending) = self
                    .get_sorting_config()
                    .map(|c| (Some(c.sort_category), c.is_ascending))
                    .unwrap_or_default();

                // each dropdown in a fixed slot so both buttons get identical geometry
                ui.allocate_ui_with_layout(
                    egui::vec2(120.0, 30.0),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        egui::ComboBox::from_id_source("sort_cat")
                            .selected_text(
                                {
                                    match sort_category {
                                        None => "Manual",
                                        Some(category) => category.as_str(),
                                    }
                                }
                                .to_string(),
                            )
                            .show_ui(ui, |ui| {
                                if ui
                                    .selectable_value(&mut sort_category, None, "Manual")
                                    .clicked()
                                {
                                    self.update_sorting_config(sort_category, is_ascending);
                                };
                                for category in SortBy::iter() {
                                    let combo_label = category.as_str().to_owned();
                                    if ui
                                        .selectable_value(
                                            &mut sort_category,
                                            Some(category),
                                            combo_label,
                                        )
                                        .clicked()
                                    {
                                        self.update_sorting_config(sort_category, is_ascending);
                                    };
                                }
                            });
                    },
                );

                ui.label("Order: ");
                ui.allocate_ui_with_layout(
                    egui::vec2(120.0, 30.0),
                    egui::Layout::centered_and_justified(egui::Direction::LeftToRight),
                    |ui| {
                        ui.add_enabled_ui(sort_category.is_some(), |ui| {
                            egui::ComboBox::from_id_source("order")
                                .selected_text(match is_ascending {
                                    true => "Ascending",
                                    false => "Descending",
                                })
                                .show_ui(ui, |ui| {
                                    if ui
                                        .selectable_value(&mut is_ascending, true, "Ascending")
                                        .clicked()
                                    {
                                        self.update_sorting_config(sort_category, is_ascending);
                                    }
                                    if ui
                                        .selectable_value(&mut is_ascending, false, "Descending")
                                        .clicked()
                                    {
                                        self.update_sorting_config(sort_category, is_ascending);
                                    }
                                });
                        });
                    },
                );

                ui.add_space(6.);
                self.ui_filter_chips(ui);
                },
            );
            ui.add_space(4.);

            self.ui_profile(ui, &profile);

            // must access memory outside of input lock to prevent deadlock
            let is_anything_focused = ctx.memory(|m| m.focused().is_some());
            let accepts_files = self.accepts_dropped_files();
            ctx.input(|i| {
                if !i.raw.dropped_files.is_empty() && accepts_files {
                    let mut mods = String::new();
                    for f in i
                        .raw
                        .dropped_files
                        .iter()
                        .filter_map(|f| f.path.as_ref().map(|p| p.to_string_lossy()))
                    {
                        mods.push_str(&f);
                        mods.push('\n');
                    }

                    self.resolve_mod = mods.trim().to_string();
                    message::ResolveMods::send(self, ctx, self.parse_mods(), false);
                }
                for e in &i.events {
                    match e {
                        egui::Event::Paste(s) => {
                            if self.integrate_rid.is_none()
                                && self.update_rid.is_none()
                                && self.lint_rid.is_none()
                                && self.first_run_window.is_none()
                                && !is_anything_focused
                            {
                                self.resolve_mod = s.trim().to_string();
                                message::ResolveMods::send(self, ctx, self.parse_mods(), false);
                            }
                        }
                        egui::Event::Text(text) => {
                            if !is_anything_focused {
                                self.search_string = text.to_string();
                                self.scroll_to_match = true;
                                self.focus_search = true;
                            }
                        }
                        egui::Event::Key { key, modifiers, pressed, .. } => {
                            if key == &egui::Key::Q && *pressed && modifiers.ctrl {
                                std::process::exit(0);
                            }
                        }
                        _ => {}
                    }
                }
            });
        });
        self.ui_drop_overlay(ctx);
    }
}

fn is_committed(res: &egui::Response) -> bool {
    res.lost_focus() && res.ctx.input(|i| i.key_pressed(egui::Key::Enter))
}

/// Height a scrolling list above the mod list may take. Hundreds of entries must
/// not push the mod list off screen, so these sections scroll inside a share of it.
fn panel_list_height(ui: &Ui, cap: f32) -> f32 {
    (ui.ctx().screen_rect().height() * 0.3).clamp(90.0, cap)
}

/// A custom popup which does not automatically close when clicked.
fn custom_popup_above_or_below_widget<R>(
    ui: &Ui,
    popup_id: egui::Id,
    widget_response: &egui::Response,
    above_or_below: egui::AboveOrBelow,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    if ui.memory(|mem| mem.is_popup_open(popup_id)) {
        let (pos, pivot) = match above_or_below {
            egui::AboveOrBelow::Above => (widget_response.rect.left_top(), Align2::LEFT_BOTTOM),
            egui::AboveOrBelow::Below => (widget_response.rect.left_bottom(), Align2::LEFT_TOP),
        };

        let inner = egui::Area::new(popup_id)
            .order(egui::Order::Foreground)
            .constrain(true)
            .fixed_pos(pos)
            .pivot(pivot)
            .show(ui.ctx(), |ui| {
                // Note: we use a separate clip-rect for this area, so the popup can be outside the parent.
                // See https://github.com/emilk/egui/issues/825
                let frame = egui::Frame::popup(ui.style());
                let frame_margin = frame.total_margin();
                frame
                    .show(ui, |ui| {
                        ui.with_layout(Layout::top_down_justified(Align::LEFT), |ui| {
                            ui.set_width(widget_response.rect.width() - frame_margin.sum().x);
                            add_contents(ui)
                        })
                        .inner
                    })
                    .inner
            })
            .inner;

        if ui.input(|i| i.key_pressed(egui::Key::Escape)) {
            ui.memory_mut(|mem| mem.close_popup());
        }
        Some(inner)
    } else {
        None
    }
}

#[derive(Debug)]
pub enum SpecFetchProgress {
    Progress { progress: u64, size: u64 },
    Complete,
}

impl From<FetchProgress> for SpecFetchProgress {
    fn from(value: FetchProgress) -> Self {
        match value {
            FetchProgress::Progress { progress, size, .. } => Self::Progress { progress, size },
            FetchProgress::Complete { .. } => Self::Complete,
        }
    }
}
