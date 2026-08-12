use std::collections::BTreeSet;
use std::ops::DerefMut;
use std::{
    collections::{HashMap, HashSet},
    path::PathBuf,
    sync::Arc,
};

use anyhow::{Context, Result};
use eframe::egui;
use tokio::{
    sync::mpsc::{self, Sender},
    task::JoinHandle,
};
use tracing::{error, info, warn};

use crate::gui::LastAction;
use crate::integrate::{IntegrationErr, IntegrationErrKind};
use crate::mod_lints::{LintId, LintReport};
use crate::state::{ModData_v0_2_0 as ModData, ModOrGroup};
use crate::{
    error::IntegrationError,
    providers::{
        FetchProgress, LatestVersion, ModInfo, ModResolution, ModSpecification, ModStore,
        UpdateProgress,
    },
    state::ModConfig,
};

use super::{
    dialogs::{overlap_marks, ApplyPhase, ApplyProgress, ApplySummary},
    friendly::{self, friendly_error, BannerSource},
    request_counter::{RequestCounter, RequestID},
    updates::UpdatesFound,
    App, SpecFetchProgress, WindowProviderParameters,
};

#[derive(Debug)]
pub struct MessageHandle<S> {
    pub rid: RequestID,
    pub handle: JoinHandle<()>,
    pub state: S,
}

#[derive(Debug)]
pub enum Message {
    ResolveMods(ResolveMods),
    Integrate(Integrate),
    FetchModProgress(FetchModProgress),
    InstallProgress(InstallProgress),
    UpdateCache(UpdateCache),
    UpdateCheckProgress(UpdateCheckProgress),
    LintMods(LintMods),
    FetchModDetails(FetchModDetails),
    FetchThumbnail(FetchThumbnail),
    ImportSubscriptions(ImportSubscriptions),
    ExtractMod(ExtractMod),
}

impl Message {
    pub fn handle(self, app: &mut App) {
        match self {
            Self::ResolveMods(msg) => msg.receive(app),
            Self::Integrate(msg) => msg.receive(app),
            Self::FetchModProgress(msg) => msg.receive(app),
            Self::InstallProgress(msg) => msg.receive(app),
            Self::UpdateCache(msg) => msg.receive(app),
            Self::UpdateCheckProgress(msg) => msg.receive(app),
            Self::LintMods(msg) => msg.receive(app),
            Self::FetchModDetails(msg) => msg.receive(app),
            Self::FetchThumbnail(msg) => msg.receive(app),
            Self::ImportSubscriptions(msg) => msg.receive(app),
            Self::ExtractMod(msg) => msg.receive(app),
        }
    }
}

/// Writing a mod's own files out. A pak can run to hundreds of megabytes, so the work
/// happens off the UI thread.
#[derive(Debug)]
pub struct ExtractMod {
    rid: RequestID,
    result: Result<String>,
}

impl ExtractMod {
    pub fn send(
        app: &mut App,
        ctx: &egui::Context,
        source: PathBuf,
        dest_dir: PathBuf,
        stem: String,
        assets: bool,
    ) -> MessageHandle<()> {
        let rid = app.request_counter.next();
        let tx = app.tx.clone();
        let ctx = ctx.clone();
        MessageHandle {
            rid,
            handle: tokio::task::spawn(async move {
                let result = tokio::task::spawn_blocking(move || {
                    if assets {
                        crate::extract::unpack(&source, &dest_dir, &stem)
                            .map(|(dir, count)| format!("Unpacked {count} files to {}", dir.display()))
                    } else {
                        crate::extract::save_pak(&source, &dest_dir, &stem)
                            .map(|dest| format!("Saved {}", dest.display()))
                    }
                })
                .await
                .unwrap();
                tx.send(Message::ExtractMod(ExtractMod { rid, result }))
                    .await
                    .unwrap();
                ctx.request_repaint();
            }),
            state: (),
        }
    }

    fn receive(self, app: &mut App) {
        if app.extract_rid.as_ref().map_or(false, |r| r.rid == self.rid) {
            app.extract_rid = None;
            match self.result {
                Ok(message) => {
                    info!("{message}");
                    app.last_action = Some(LastAction::success(message));
                }
                Err(e) => {
                    error!("extracting a mod failed: {e:#}");
                    app.last_action =
                        Some(LastAction::failure("Could not write the mod files".to_string()));
                }
            }
        }
    }
}

/// One mod the signed-in account is subscribed to on mod.io.
#[derive(Debug, Clone)]
pub struct SubscribedMod {
    pub id: u32,
    pub name_id: String,
    pub name: String,
}

impl SubscribedMod {
    pub fn spec_url(&self) -> String {
        format!("https://mod.io/g/drg/m/{}#{}", self.name_id, self.id)
    }
}

#[derive(Debug)]
pub struct ImportSubscriptions {
    rid: RequestID,
    result: Result<Vec<SubscribedMod>>,
}

impl ImportSubscriptions {
    pub fn send(app: &mut App, ctx: &egui::Context) {
        let token = app
            .state
            .config
            .provider_parameters
            .get("modio")
            .and_then(|p| p.get("oauth"))
            .cloned()
            .unwrap_or_default();
        let rid = app.request_counter.next();
        let tx = app.tx.clone();
        let ctx = ctx.clone();
        let handle = tokio::task::spawn(async move {
            let result = fetch_subscriptions(token).await;
            tx.send(Message::ImportSubscriptions(ImportSubscriptions { rid, result }))
                .await
                .unwrap();
            ctx.request_repaint();
        });
        app.import_rid = Some(MessageHandle {
            rid,
            handle,
            state: (),
        });
    }

    fn receive(self, app: &mut App) {
        if Some(self.rid) != app.import_rid.as_ref().map(|r| r.rid) {
            return;
        }
        app.import_rid = None;
        match self.result {
            Ok(mods) => {
                info!("found {} subscribed mods", mods.len());
                if let Some(window) = &mut app.import_window {
                    window.set_found(mods);
                }
            }
            Err(e) => {
                error!("{:#?}", e);
                app.import_window = None;
                app.banner = Some(friendly_error(BannerSource::Import, &e, None));
            }
        }
    }
}

async fn fetch_subscriptions(token: String) -> Result<Vec<SubscribedMod>> {
    use crate::providers::modio::{LoggingMiddleware, MODIO_DRG_ID};
    use modio::filter::Eq;
    use modio::user::filters::subscriptions::GameId;
    use modio::{Credentials, Modio};

    if token.trim().is_empty() {
        anyhow::bail!("no mod.io access token is set");
    }

    let client = reqwest_middleware::ClientBuilder::new(reqwest::Client::new())
        .with::<LoggingMiddleware>(Default::default())
        .build();
    let modio = Modio::new(Credentials::with_token("", token), client)?;

    let mods = modio
        .user()
        .subscriptions(GameId::eq(MODIO_DRG_ID))
        .collect()
        .await?;

    Ok(mods
        .into_iter()
        .map(|m| SubscribedMod {
            id: m.id,
            name_id: m.name_id,
            name: m.name,
        })
        .collect())
}

/// Merge phase of an apply run: how many of the mods are written into the pak.
#[derive(Debug)]
pub struct InstallProgress {
    rid: RequestID,
    merged: usize,
    total: usize,
}

impl InstallProgress {
    fn receive(self, app: &mut App) {
        if let Some(MessageHandle { rid, state, .. }) = &mut app.integrate_rid {
            if *rid == self.rid {
                state.phase = ApplyPhase::Install;
                state.merged = self.merged;
                state.total = self.total;
            }
        }
    }
}

#[derive(Debug)]
pub struct ResolveMods {
    rid: RequestID,
    specs: Vec<ModSpecification>,
    result: Result<HashMap<ModSpecification, ModInfo>>,
    is_dependency: bool,
}

impl ResolveMods {
    pub fn send(
        app: &mut App,
        ctx: &egui::Context,
        specs: Vec<ModSpecification>,
        is_dependency: bool,
    ) {
        let rid = app.request_counter.next();
        let store = app.state.store.clone();
        let tx = app.tx.clone();
        let ctx = ctx.clone();
        let handle = tokio::spawn(async move {
            let result = store.resolve_mods(&specs, false).await;
            tx.send(Message::ResolveMods(Self {
                rid,
                specs,
                result,
                is_dependency,
            }))
            .await
            .unwrap();
            ctx.request_repaint();
        });
        app.last_action = None;
        app.banner = None;
        app.resolve_mod_rid = Some(MessageHandle {
            rid,
            handle,
            state: (),
        });
    }

    fn receive(self, app: &mut App) {
        if Some(self.rid) == app.resolve_mod_rid.as_ref().map(|r| r.rid) {
            match self.result {
                Ok(resolved_mods) => {
                    let primary_mods = self
                        .specs
                        .into_iter()
                        .collect::<HashSet<ModSpecification>>();
                    for (resolved_spec, info) in resolved_mods {
                        let is_dep = self.is_dependency || !primary_mods.contains(&resolved_spec);
                        let add = if is_dep {
                            // if mod is a dependency then check if there is a disabled
                            // mod that satisfies the dependency and enable it. if it
                            // is not a dependency then assume the user explicitly
                            // wants to add a specific mod version.
                            let active_profile = app.state.mod_data.active_profile.clone();
                            !app.state.mod_data.any_mod_mut(
                                &active_profile,
                                |mc, mod_group_enabled| {
                                    if mc.spec.satisfies_dependency(&resolved_spec) {
                                        mc.enabled = true;
                                        if let Some(mod_group_enabled) = mod_group_enabled {
                                            *mod_group_enabled = true;
                                        }
                                        true
                                    } else {
                                        false
                                    }
                                },
                            )
                        } else {
                            true
                        };

                        if add {
                            let ModData {
                                active_profile,
                                profiles,
                                ..
                            } = app.state.mod_data.deref_mut().deref_mut();

                            profiles.get_mut(active_profile).unwrap().mods.insert(
                                0,
                                ModOrGroup::Individual(ModConfig {
                                    spec: info.spec.clone(),
                                    required: info.suggested_require,
                                    enabled: true,
                                    priority: 0,
                                }),
                            );
                        }
                    }
                    app.resolve_mod.clear();
                    app.state.mod_data.save().unwrap();
                    app.last_action = Some(LastAction::success(
                        "Mods successfully resolved".to_string(),
                    ));
                }
                Err(e) => match e.downcast::<IntegrationError>() {
                    Ok(IntegrationError::NoProvider { url: _, factory }) => {
                        app.window_provider_parameters =
                            Some(WindowProviderParameters::new(factory, &app.state));
                        app.last_action = Some(LastAction::failure("No provider".to_string()));
                    }
                    Err(e) => {
                        error!("{:#?}\n{}", e, e.backtrace());
                        app.banner = Some(friendly_error(BannerSource::AddMod, &e, None));
                    }
                },
            }
            app.resolve_mod_rid = None;
        }
    }
}

#[derive(Debug)]
pub struct Integrate {
    rid: RequestID,
    result: Result<ApplyOutcome, IntegrationErr>,
}

impl Integrate {
    pub fn send(
        rc: &mut RequestCounter,
        store: Arc<ModStore>,
        mods: Vec<ModSpecification>,
        fsd_pak: PathBuf,
        tx: Sender<Message>,
        ctx: egui::Context,
    ) -> MessageHandle<ApplyProgress> {
        let rid = rc.next();
        MessageHandle {
            rid,
            handle: tokio::task::spawn(async move {
                let res = integrate_async(store, ctx.clone(), mods, fsd_pak, rid, tx.clone()).await;
                tx.send(Message::Integrate(Integrate { rid, result: res }))
                    .await
                    .unwrap();
                ctx.request_repaint();
            }),
            state: Default::default(),
        }
    }
    fn receive(self, app: &mut App) {
        if Some(self.rid) == app.integrate_rid.as_ref().map(|r| r.rid) {
            match self.result {
                Ok(outcome) => {
                    info!("integration complete");
                    if let Some(handle) = &app.integrate_rid {
                        let state = &handle.state;
                        let left_out = outcome
                            .skipped
                            .iter()
                            .map(|s| s.spec.clone())
                            .collect::<HashSet<_>>();
                        // a mod can report progress and still fail, so its bytes do not count
                        let updated_names = state
                            .download_order
                            .iter()
                            .filter(|spec| !left_out.contains(*spec))
                            .map(|spec| app.mod_name(spec))
                            .collect::<Vec<_>>();
                        let installed = state.total;
                        let updated = updated_names.len();
                        let skipped = outcome
                            .skipped
                            .iter()
                            .map(|s| format!("{}: {}", app.mod_name(&s.spec), s.reason))
                            .collect::<Vec<_>>();
                        app.apply_summary = Some(ApplySummary {
                            installed,
                            updated,
                            unchanged: installed.saturating_sub(updated),
                            updated_names,
                            skipped,
                        });
                    }
                }
                Err(IntegrationErr { mod_ctxt, kind }) => {
                    let mod_ref = mod_ctxt
                        .as_ref()
                        .map(|i| (i.name.as_str(), i.spec.url.as_str()));
                    match kind {
                        IntegrationErrKind::Generic(e) => match e.downcast::<IntegrationError>() {
                            Ok(IntegrationError::NoProvider { url: _, factory }) => {
                                app.window_provider_parameters =
                                    Some(WindowProviderParameters::new(factory, &app.state));
                                app.last_action =
                                    Some(LastAction::failure("No provider".to_string()));
                            }
                            Err(e) => {
                                match &mod_ctxt {
                                        Some(mod_ctxt) => error!("error encountered during integration while working with mod `{:?}`\n{:#?}\n{}", mod_ctxt, e, e.backtrace()),
                                        None => error!("{:#?}\n{}", e, e.backtrace()),
                                    };
                                app.banner =
                                    Some(friendly_error(BannerSource::Apply, &e, mod_ref));
                            }
                        },
                        IntegrationErrKind::Repak(e) => {
                            match &mod_ctxt {
                                Some(mod_ctxt) => error!("`repak` error encountered during integration while working with mod `{:?}`\n{:#?}", mod_ctxt, e),
                                None => error!("`repak` error encountered during integration: {:#?}", e),
                            };
                            app.banner = Some(friendly_error(
                                BannerSource::Apply,
                                &anyhow::Error::new(e),
                                mod_ref,
                            ));
                        }
                        IntegrationErrKind::UnrealAsset(e) => {
                            match &mod_ctxt {
                                Some(mod_ctxt) => error!("`unreal_asset` error encountered during integration while working with mod `{:?}`\n{:#?}", mod_ctxt, e),
                                None => error!("`unreal_asset` error encountered during integration: {:#?}", e),
                            };
                            app.banner = Some(friendly_error(
                                BannerSource::Apply,
                                &anyhow::Error::new(e),
                                mod_ref,
                            ));
                        }
                    }
                }
            }
            app.integrate_rid = None;
        }
    }
}

#[derive(Debug)]
pub struct FetchModProgress {
    rid: RequestID,
    spec: ModSpecification,
    progress: SpecFetchProgress,
}

impl FetchModProgress {
    fn receive(self, app: &mut App) {
        if let Some(MessageHandle { rid, state, .. }) = &mut app.integrate_rid {
            if *rid == self.rid {
                state.note_fetch(self.spec, self.progress);
            }
        }
    }
}

#[derive(Debug)]
pub struct UpdateCache {
    rid: RequestID,
    result: Result<()>,
}

/// State of a running update check: what the versions were before it started,
/// and how far it has come once mods are actually being read.
#[derive(Debug)]
pub struct UpdateCheck {
    pub before: HashMap<ModSpecification, LatestVersion>,
    pub started: std::time::Instant,
    pub progress: Option<UpdateProgress>,
    /// Set when every mod is read again instead of only the changed ones.
    pub full: bool,
}

/// Progress of a running update check, forwarded from the provider.
#[derive(Debug)]
pub struct UpdateCheckProgress {
    rid: RequestID,
    progress: UpdateProgress,
}

impl UpdateCheckProgress {
    fn receive(self, app: &mut App) {
        if let Some(MessageHandle { rid, state, .. }) = &mut app.update_rid {
            if *rid == self.rid {
                state.progress = Some(self.progress);
            }
        }
    }
}

impl UpdateCache {
    /// `full` drops the checked-until mark first, so every mod is read again
    /// instead of only those mod.io reports as changed.
    pub fn send(app: &mut App, ctx: &egui::Context, full: bool) {
        let rid = app.request_counter.next();
        let tx = app.tx.clone();
        let store = app.state.store.clone();
        let before = app.profile_versions();
        if full {
            store.forget_last_update();
        }
        let ctx = ctx.clone();
        let handle = tokio::spawn(async move {
            let (progress_tx, mut progress_rx) = mpsc::channel::<UpdateProgress>(10);
            let forward_tx = tx.clone();
            tokio::spawn(async move {
                while let Some(progress) = progress_rx.recv().await {
                    forward_tx
                        .send(Message::UpdateCheckProgress(UpdateCheckProgress {
                            rid,
                            progress,
                        }))
                        .await
                        .ok();
                    ctx.request_repaint();
                }
            });
            let res = store.update_cache(Some(progress_tx)).await;
            tx.send(Message::UpdateCache(UpdateCache { rid, result: res }))
                .await
                .unwrap();
        });
        app.last_action = None;
        app.banner = None;
        app.updates_found = None;
        if full {
            app.last_action = Some(LastAction::success(
                "Reading every mod on mod.io. This can take a few minutes".to_string(),
            ));
        }
        app.update_rid = Some(MessageHandle {
            rid,
            handle,
            state: UpdateCheck {
                before,
                started: std::time::Instant::now(),
                progress: None,
                full,
            },
        });
    }

    fn receive(self, app: &mut App) {
        if Some(self.rid) == app.update_rid.as_ref().map(|r| r.rid) {
            match self.result {
                Ok(()) => {
                    info!("cache update complete");
                    let before = app
                        .update_rid
                        .as_ref()
                        .map(|h| h.state.before.clone())
                        .unwrap_or_default();
                    let rows = app.updates_since(&before);
                    if rows.is_empty() {
                        // name the number, or a check that finishes in a second reads as a no-op
                        app.last_action = Some(LastAction::success(format!(
                            "Asked mod.io about {} mods, no new versions",
                            before.len()
                        )));
                    } else {
                        app.updates_found = Some(UpdatesFound { rows });
                    }
                }
                Err(e) => match e.downcast::<IntegrationError>() {
                    // TODO make provider initializing more generic
                    Ok(IntegrationError::NoProvider { url: _, factory }) => {
                        app.window_provider_parameters =
                            Some(WindowProviderParameters::new(factory, &app.state));
                        app.last_action = Some(LastAction::failure("No provider".to_string()));
                    }
                    Err(e) => {
                        error!("{:#?}\n{}", e, e.backtrace());
                        app.banner = Some(friendly_error(BannerSource::Update, &e, None));
                    }
                },
            }
            app.update_rid = None;
        }
    }
}

/// A mod that never reached the pak, with the reason shown in the summary.
#[derive(Debug)]
pub struct SkippedMod {
    spec: ModSpecification,
    reason: String,
}

/// What an apply run left out. Everything not listed here went into the pak.
#[derive(Debug, Default)]
pub struct ApplyOutcome {
    skipped: Vec<SkippedMod>,
}

/// Errors that must stop the whole run: a missing provider needs the token dialog,
/// and a dead login or connection would fail every remaining mod the same way.
fn stops_the_run(e: &anyhow::Error) -> bool {
    e.downcast_ref::<IntegrationError>().is_some()
        || friendly::is_auth_error(e)
        || friendly::is_offline(e)
}

fn skip_reason(e: &anyhow::Error) -> String {
    if friendly::is_mod_gone(e) {
        "no longer on mod.io".to_string()
    } else if friendly::is_local_file_gone(e) {
        "its file is no longer where it was added from".to_string()
    } else {
        format!("{e:#}")
    }
}

async fn integrate_async(
    store: Arc<ModStore>,
    ctx: egui::Context,
    mod_specs: Vec<ModSpecification>,
    fsd_pak: PathBuf,
    rid: RequestID,
    message_tx: Sender<Message>,
) -> Result<ApplyOutcome, IntegrationErr> {
    use futures::stream::{self, StreamExt};

    let update = false;
    let mut skipped: Vec<SkippedMod> = Vec::new();

    // resolved one at a time so a mod that vanished from mod.io only drops itself
    let resolved = stream::iter(mod_specs.into_iter().map(|spec| {
        let store = store.clone();
        async move {
            let result = store.resolve_mod(spec.clone(), update).await;
            (spec, result)
        }
    }))
    .boxed() // without this the future becomes !Send https://github.com/rust-lang/rust/issues/104382
    .buffered(5)
    .collect::<Vec<_>>()
    .await;

    let mut to_integrate = Vec::new();
    for (spec, result) in resolved {
        match result {
            Ok((_, info)) => to_integrate.push((spec, info)),
            Err(e) => {
                if stops_the_run(&e) {
                    return Err(IntegrationErr {
                        mod_ctxt: None,
                        kind: IntegrationErrKind::Generic(e),
                    });
                }
                warn!("skipping mod that could not be resolved ({}): {e:#}", spec.url);
                skipped.push(SkippedMod {
                    reason: skip_reason(&e),
                    spec,
                });
            }
        }
    }

    let res_map: HashMap<ModResolution, ModSpecification> = to_integrate
        .iter()
        .map(|(spec, info)| (info.resolution.clone(), spec.clone()))
        .collect();
    let urls = to_integrate
        .iter()
        .map(|(_, info)| &info.resolution)
        .collect::<Vec<&ModResolution>>();

    let (tx, mut rx) = mpsc::channel::<FetchProgress>(10);

    let install_tx = message_tx.clone();
    let install_ctx = ctx.clone();

    tokio::spawn(async move {
        while let Some(progress) = rx.recv().await {
            if let Some(spec) = res_map.get(progress.resolution()) {
                message_tx
                    .send(Message::FetchModProgress(FetchModProgress {
                        rid,
                        spec: spec.clone(),
                        progress: progress.into(),
                    }))
                    .await
                    .unwrap();
                ctx.request_repaint();
            }
        }
    });

    let fetched = store.fetch_mods_each(&urls, update, Some(tx)).await;

    let mut to_merge = Vec::new();
    for ((spec, info), result) in to_integrate.into_iter().zip(fetched) {
        match result {
            Ok(path) => to_merge.push((info, path)),
            Err(e) => {
                if stops_the_run(&e) {
                    return Err(IntegrationErr {
                        mod_ctxt: Some(info),
                        kind: IntegrationErrKind::Generic(e),
                    });
                }
                warn!("skipping mod that could not be downloaded ({}): {e:#}", spec.url);
                skipped.push(SkippedMod {
                    reason: skip_reason(&e),
                    spec,
                });
            }
        }
    }

    let total = to_merge.len();
    install_tx
        .send(Message::InstallProgress(InstallProgress {
            rid,
            merged: 0,
            total,
        }))
        .await
        .ok();
    install_ctx.request_repaint();

    tokio::task::spawn_blocking(move || {
        crate::integrate::integrate_with_progress(fsd_pak, to_merge, |merged| {
            // dropped when the queue is full: progress is lossy, the merge must not stall
            install_tx
                .try_send(Message::InstallProgress(InstallProgress {
                    rid,
                    merged,
                    total,
                }))
                .ok();
            install_ctx.request_repaint();
        })
    })
    .await
    .map_err(|e| IntegrationErr {
        mod_ctxt: None,
        kind: IntegrationErrKind::Generic(e.into()),
    })??;

    Ok(ApplyOutcome { skipped })
}

#[derive(Debug)]
pub struct LintMods {
    rid: RequestID,
    result: Result<LintReport>,
}

impl LintMods {
    pub fn send(
        rc: &mut RequestCounter,
        store: Arc<ModStore>,
        mods: Vec<ModSpecification>,
        enabled_lints: BTreeSet<LintId>,
        game_pak_path: Option<PathBuf>,
        tx: Sender<Message>,
        ctx: egui::Context,
    ) -> MessageHandle<()> {
        let rid = rc.next();

        let handle = tokio::task::spawn(async move {
            let paths_res =
                resolve_async_ordered(store, ctx.clone(), mods.clone(), rid, tx.clone()).await;
            let mod_path_pairs_res =
                paths_res.map(|paths| mods.into_iter().zip(paths).collect::<Vec<_>>());

            let report_res = match mod_path_pairs_res {
                Ok(pairs) => tokio::task::spawn_blocking(move || {
                    crate::mod_lints::run_lints(
                        &enabled_lints,
                        pairs.into_iter().collect(),
                        game_pak_path,
                    )
                })
                .await
                .unwrap(),
                Err(e) => Err(e),
            };

            tx.send(Message::LintMods(LintMods {
                rid,
                result: report_res,
            }))
            .await
            .unwrap();
            ctx.request_repaint();
        });

        MessageHandle {
            rid,
            handle,
            state: Default::default(),
        }
    }
    fn receive(self, app: &mut App) {
        if Some(self.rid) == app.lint_rid.as_ref().map(|r| r.rid) {
            match self.result {
                Ok(report) => {
                    info!("lint mod report complete");
                    // the results dialog is the feedback, so no status line is set
                    app.overlap_marks = overlap_marks(app, &report);
                    app.lint_report = Some(report);
                }
                Err(e) => match e.downcast::<IntegrationError>() {
                    Ok(IntegrationError::NoProvider { url: _, factory }) => {
                        app.window_provider_parameters =
                            Some(WindowProviderParameters::new(factory, &app.state));
                        app.last_action = Some(LastAction::failure("No provider".to_string()));
                    }
                    Err(e) => {
                        error!("{:#?}\n{}", e, e.backtrace());
                        app.banner = Some(friendly_error(BannerSource::CheckMods, &e, None));
                        app.lint_report_window = None;
                    }
                },
            }
            app.lint_rid = None;
        }
    }
}

async fn resolve_async_ordered(
    store: Arc<ModStore>,
    ctx: egui::Context,
    mod_specs: Vec<ModSpecification>,
    rid: RequestID,
    message_tx: Sender<Message>,
) -> Result<Vec<PathBuf>> {
    let update = false;

    let mods = store.resolve_mods(&mod_specs, update).await?;

    let to_integrate = mod_specs
        .iter()
        .map(|u| mods[u].clone())
        .collect::<Vec<_>>();
    let res_map: HashMap<ModResolution, ModSpecification> = mods
        .iter()
        .map(|(spec, info)| (info.resolution.clone(), spec.clone()))
        .collect();
    let urls = to_integrate
        .iter()
        .map(|m| &m.resolution)
        .collect::<Vec<&ModResolution>>();

    let (tx, mut rx) = mpsc::channel::<FetchProgress>(10);

    tokio::spawn(async move {
        while let Some(progress) = rx.recv().await {
            if let Some(spec) = res_map.get(progress.resolution()) {
                message_tx
                    .send(Message::FetchModProgress(FetchModProgress {
                        rid,
                        spec: spec.clone(),
                        progress: progress.into(),
                    }))
                    .await
                    .unwrap();
                ctx.request_repaint();
            }
        }
    });

    store.fetch_mods(&urls, update, Some(tx)).await
}

#[derive(Debug)]
pub struct FetchThumbnail {
    rid: RequestID,
    modio_id: u32,
    result: Result<Vec<u8>>,
}

impl FetchThumbnail {
    pub fn send(
        rc: &mut RequestCounter,
        ctx: &egui::Context,
        tx: Sender<Message>,
        cache_dir: PathBuf,
        modio_id: u32,
        url: String,
    ) -> MessageHandle<()> {
        let rid = rc.next();
        let ctx = ctx.clone();
        let path = cache_dir.join("thumbs").join(modio_id.to_string());

        async fn req(url: String, path: PathBuf) -> Result<Vec<u8>> {
            if let Ok(bytes) = tokio::fs::read(&path).await {
                return Ok(bytes);
            }
            // stay polite to the image CDN: one pooled client, few downloads at a time
            static CLIENT: std::sync::OnceLock<reqwest::Client> = std::sync::OnceLock::new();
            static LIMIT: std::sync::OnceLock<Arc<tokio::sync::Semaphore>> =
                std::sync::OnceLock::new();
            let _permit = LIMIT
                .get_or_init(|| Arc::new(tokio::sync::Semaphore::new(5)))
                .clone()
                .acquire_owned()
                .await?;
            let bytes = CLIENT
                .get_or_init(reqwest::Client::new)
                .get(&url)
                .send()
                .await?
                .error_for_status()?
                .bytes()
                .await?
                .to_vec();
            if let Some(parent) = path.parent() {
                tokio::fs::create_dir_all(parent).await?;
            }
            tokio::fs::write(&path, &bytes).await?;
            Ok(bytes)
        }

        MessageHandle {
            rid,
            handle: tokio::task::spawn(async move {
                let result = req(url, path).await;
                tx.send(Message::FetchThumbnail(FetchThumbnail {
                    rid,
                    modio_id,
                    result,
                }))
                .await
                .unwrap();
                ctx.request_repaint();
            }),
            state: (),
        }
    }

    fn receive(self, app: &mut App) {
        if app.fetch_thumbnail_rid.get(&self.modio_id).map(|h| h.rid) == Some(self.rid) {
            app.fetch_thumbnail_rid.remove(&self.modio_id);
            match self.result {
                Ok(bytes) => {
                    app.thumbnail_bytes.insert(self.modio_id, bytes);
                }
                Err(e) => {
                    info!("thumbnail fetch failed for mod {}: {e}", self.modio_id);
                    app.thumbnail_failed.insert(self.modio_id);
                }
            }
        }
    }
}

#[derive(Debug)]
pub struct FetchModDetails {
    rid: RequestID,
    modio_id: u32,
    result: Result<ModDetails>,
}

#[derive(Debug)]
pub struct ModDetails {
    pub r#mod: modio::mods::Mod,
    pub versions: Vec<modio::files::File>,
    pub thumbnail: Vec<u8>,
}

impl FetchModDetails {
    pub fn send(
        rc: &mut RequestCounter,
        ctx: &egui::Context,
        tx: Sender<Message>,
        oauth_token: &str,
        modio_id: u32,
    ) -> MessageHandle<()> {
        let rid = rc.next();
        let ctx = ctx.clone();
        let oauth_token = oauth_token.to_string();

        MessageHandle {
            rid,
            handle: tokio::task::spawn(async move {
                let result = fetch_modio_mod_details(oauth_token, modio_id).await;
                tx.send(Message::FetchModDetails(FetchModDetails {
                    rid,
                    result,
                    modio_id,
                }))
                .await
                .unwrap();
                ctx.request_repaint();
            }),
            state: (),
        }
    }

    fn receive(self, app: &mut App) {
        let mut to_remove = None;

        if let Some(req) = app.fetch_mod_details_rid.get(&self.modio_id)
            && req.rid == self.rid
        {
            match self.result {
                Ok(mod_details) => {
                    info!("fetch mod details successful");
                    app.mod_details.insert(mod_details.r#mod.id, mod_details);
                    app.last_action = Some(LastAction::success("Fetched mod details".to_string()));
                }
                Err(e) => {
                    error!("fetch mod details failed");
                    error!("{:#?}", e);
                    to_remove = Some(self.modio_id);
                    app.last_action = Some(LastAction::failure("Failed to fetch mod details".to_string()));
                }
            }
        }

        if let Some(id) = to_remove {
            app.fetch_mod_details_rid.remove(&id);
        }
    }
}

async fn fetch_modio_mod_details(oauth_token: String, modio_id: u32) -> Result<ModDetails> {
    use crate::providers::modio::{LoggingMiddleware, MODIO_DRG_ID};
    use modio::{filter::prelude::*, Credentials, Modio};

    let credentials = Credentials::with_token("", oauth_token);
    let client = reqwest_middleware::ClientBuilder::new(reqwest::Client::new())
        .with::<LoggingMiddleware>(Default::default())
        .build();
    let modio = Modio::new(credentials, client.clone())?;

    let r#mod = modio
        .game(MODIO_DRG_ID)
        .mods()
        .search(Id::eq(modio_id))
        .first()
        .await?
        .with_context(|| format!("mod {modio_id} not found"))?;

    let mod_ref = modio.mod_(MODIO_DRG_ID, modio_id);
    let filter = with_limit(10).order_by(modio::user::filters::files::Version::desc());
    let versions = mod_ref.clone().files().search(filter).first_page().await?;

    let thumbnail = client
        .get(r#mod.logo.thumb_320x180.clone())
        .send()
        .await?
        .bytes()
        .await?
        .to_vec();

    Ok(ModDetails {
        r#mod,
        versions,
        thumbnail,
    })
}
