//! Side effects of source health: the check and watchdog threads, the tray,
//! toasts, log lines and the `health-changed` event. The rules live in
//! `health/` and stay free of `tauri`.
//!
//! Locking rule: `TrayIcon::set_icon`/`set_tooltip` block until the main thread
//! runs them, and sync commands run on the main thread. So the `snapshot` lock
//! is never held across a tray, notification or emit call.
//! The one lock held across tray and emit calls is `published`, which only the
//! check and watchdog threads take, never the main thread. The `work` line lock
//! is likewise never held across a tray, emit or toast call.
//! Menu setters block like tray setters and run only in `update_tray`; the
//! menu callback runs on the main thread and only reads the shown action and
//! spawns, so it never touches the store or those locks.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{self, RecvTimeoutError};
use std::sync::{Mutex, RwLock, RwLockReadGuard, RwLockWriteGuard};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use chrono::{Local, NaiveDate};
use tauri::image::Image;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem, Submenu};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};
use tauri_plugin_notification::NotificationExt;

use crate::breaks::{Input, PauseLength};
use crate::events::{self, EventError};
use crate::github_refresh::GithubRefreshState;
use crate::gitlab_refresh::GitlabRefreshState;
use crate::health::{self, AppDataDetails, HealthSnapshot, Overall, SourceStatus};
use crate::mail::engine::MailState;
use crate::settings::{NoticeSettings, Toast, load_notice_settings};
use crate::settings_file;
use crate::store::{StoreError, StoreHandle};
use crate::tray_view::{self, TimerAction, TrayIconKind, WorkLine};
use crate::work_time::WorkTimeError;
use crate::work_time::today::today_work;

const TRAY_ID: &str = "health";
const CHECK_INTERVAL: Duration = Duration::from_secs(30);
const WATCHDOG_INTERVAL: Duration = Duration::from_secs(15);
const STALE_AFTER: Duration = Duration::from_secs(75);
/// A watchdog gap above two intervals means the machine slept.
const RESUME_GAP: Duration = Duration::from_secs(30);
const EVENT: &str = "health-changed";
const STALL_TITLE: &str = "Nawigator dnia — sprawdzanie stanu nie działa";

/// Managed state shared by the threads, the tray and (in Phase 3) the commands.
pub struct HealthState {
    snapshot: RwLock<HealthSnapshot>,
    /// Wakes the check thread for an immediate round.
    pub wake: mpsc::Sender<()>,
    origin: Instant,
    /// Milliseconds since `origin` when the last check's probe returned.
    heartbeat_ms: AtomicU64,
    /// Set and cleared only by the watchdog.
    stale: AtomicBool,
    /// `seq` of the last snapshot pushed to the tray and the webview.
    published: Mutex<u64>,
    /// Today's work for the tray; not part of the serialised snapshot.
    work: RwLock<WorkLine>,
}

impl HealthState {
    fn new() -> (Self, mpsc::Receiver<()>) {
        let (wake, rx) = mpsc::channel();
        let state = HealthState {
            snapshot: RwLock::new(HealthSnapshot {
                overall: Overall::Starting,
                sources: Vec::new(),
                checked_at_ms: None,
                seq: 0,
                app_data: None,
            }),
            wake,
            origin: Instant::now(),
            heartbeat_ms: AtomicU64::new(0),
            stale: AtomicBool::new(false),
            published: Mutex::new(0),
            work: RwLock::new(WorkLine::Loading),
        };
        (state, rx)
    }

    /// The stored snapshot (`Starting` before the first check).
    pub fn snapshot(&self) -> HealthSnapshot {
        self.read().clone()
    }

    fn read(&self) -> RwLockReadGuard<'_, HealthSnapshot> {
        self.snapshot.read().unwrap_or_else(|p| p.into_inner())
    }

    fn write(&self) -> RwLockWriteGuard<'_, HealthSnapshot> {
        self.snapshot.write().unwrap_or_else(|p| p.into_inner())
    }

    fn work_line(&self) -> WorkLine {
        *self.work.read().unwrap_or_else(|p| p.into_inner())
    }

    fn set_work_line(&self, line: WorkLine) {
        *self.work.write().unwrap_or_else(|p| p.into_inner()) = line;
    }

    fn stamp_heartbeat(&self) {
        self.heartbeat_ms
            .store(self.origin.elapsed().as_millis() as u64, Ordering::Release);
    }

    fn heartbeat_age(&self) -> Duration {
        let last = Duration::from_millis(self.heartbeat_ms.load(Ordering::Acquire));
        self.origin.elapsed().saturating_sub(last)
    }
}

/// The stored snapshot (`Starting` before the first check). Async so it never
/// runs on the main thread; it returns `Result` because async commands that
/// borrow `State` must.
#[tauri::command]
pub async fn health_status(state: tauri::State<'_, HealthState>) -> Result<HealthSnapshot, String> {
    Ok(state.snapshot())
}

/// Wakes the check thread for an immediate round, and the GitLab and GitHub
/// threads so the health round sees a fresh status (each wakes health again on a
/// change).
#[tauri::command]
pub async fn check_health_now(
    state: tauri::State<'_, HealthState>,
    gitlab: tauri::State<'_, GitlabRefreshState>,
    github: tauri::State<'_, GithubRefreshState>,
) -> Result<(), String> {
    // A dead refresh thread is already shown as its own source error.
    let _ = gitlab.wake();
    let _ = github.wake();
    state
        .wake
        .send(())
        .map_err(|_| "Wątek sprawdzania nie działa".to_string())
}

/// Wakes the health round so the tray follows a work-time write. A closed
/// channel is ignored: a stalled check loop is already shown.
pub(crate) fn refresh_tray(app: &AppHandle) {
    if let Some(state) = app.try_state::<HealthState>() {
        let _ = state.wake.send(());
    }
}

/// Shows, unminimises and focuses the main window.
pub fn show_main(app: &AppHandle) {
    if let Some(w) = app.get_webview_window("main") {
        let _ = w.show();
        let _ = w.unminimize();
        let _ = w.set_focus();
    }
}

pub(crate) fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn tray_image(icon: TrayIconKind) -> Image<'static> {
    match icon {
        TrayIconKind::Idle => tauri::include_image!("icons/tray/idle.png"),
        TrayIconKind::Ok => tauri::include_image!("icons/tray/ok.png"),
        TrayIconKind::Running => tauri::include_image!("icons/tray/running.png"),
        TrayIconKind::Error => tauri::include_image!("icons/tray/error.png"),
    }
}

/// The tray's START/STOP item and the action it currently shows. `shown` is
/// `None` while the item is disabled or its label is changing, so a click then
/// does nothing; the handler never reads the store to decide.
struct TrayWorkItem {
    item: MenuItem<tauri::Wry>,
    shown: Mutex<Option<TimerAction>>,
    /// The item last written to the menu; an unchanged item is not written again.
    applied: Mutex<Option<tray_view::WorkItem>>,
}

impl TrayWorkItem {
    fn set_shown(&self, action: Option<TimerAction>) {
        *self.shown.lock().unwrap_or_else(|p| p.into_inner()) = action;
    }

    fn applied(&self) -> Option<tray_view::WorkItem> {
        *self.applied.lock().unwrap_or_else(|p| p.into_inner())
    }

    fn set_applied(&self, item: Option<tray_view::WorkItem>) {
        *self.applied.lock().unwrap_or_else(|p| p.into_inner()) = item;
    }

    fn shown(&self) -> Option<TimerAction> {
        *self.shown.lock().unwrap_or_else(|p| p.into_inner())
    }
}

/// The items of the "Przerwy" submenu. `applied` is the state last written to
/// them; an unchanged state is not written again.
struct TrayBreakItems {
    line: MenuItem<tauri::Wry>,
    pause: [MenuItem<tauri::Wry>; 3],
    resume: MenuItem<tauri::Wry>,
    applied: Mutex<Option<tray_view::BreakMenu>>,
}

impl TrayBreakItems {
    fn applied(&self) -> Option<tray_view::BreakMenu> {
        self.applied
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .clone()
    }

    fn set_applied(&self, menu: Option<tray_view::BreakMenu>) {
        *self.applied.lock().unwrap_or_else(|p| p.into_inner()) = menu;
    }
}

/// Dispatches a tray break action off the main thread (it writes to the store
/// through the effects) and wakes the break thread. Never panics: a missing
/// engine is a no-op.
fn run_break_action(app: &AppHandle, input: crate::breaks::Input) {
    let app = app.clone();
    tauri::async_runtime::spawn_blocking(move || {
        if let Some(engine) = app.try_state::<crate::breaks::BreakEngine>() {
            engine.dispatch(&app, input, crate::breaks::engine::now_ms());
            engine.wake();
        }
    });
}

/// Updates the "Przerwy" submenu from the engine's status. Menu setters run
/// only here (the health thread), like the work item's.
fn update_break_items(app: &AppHandle) {
    let Some(items) = app.try_state::<TrayBreakItems>() else {
        return;
    };
    let Some(engine) = app.try_state::<crate::breaks::BreakEngine>() else {
        return;
    };
    let status = engine.status_core(crate::breaks::engine::now_ms());
    let menu = tray_view::break_menu(&status, &Local);
    if items.applied().as_ref() == Some(&menu) {
        return;
    }
    items.set_applied(None);
    let mut ok = items
        .line
        .set_text(&menu.line)
        .inspect_err(|e| log::warn!("health: tray break line failed: {e}"))
        .is_ok();
    for item in &items.pause {
        ok &= item
            .set_enabled(menu.pause_enabled)
            .inspect_err(|e| log::warn!("health: tray break pause enable failed: {e}"))
            .is_ok();
    }
    ok &= items
        .resume
        .set_enabled(menu.resume_enabled)
        .inspect_err(|e| log::warn!("health: tray break resume enable failed: {e}"))
        .is_ok();
    if ok {
        items.set_applied(Some(menu));
    }
}

fn pause_input(length: crate::breaks::PauseLength) -> crate::breaks::Input {
    crate::breaks::Input::Pause { minutes: length }
}

/// Runs a tray START/STOP through the shared functions. `AlreadyRunning` /
/// `NotRunning` mean the counter changed elsewhere: refresh only, no toast.
/// A successful STOP shows the end-of-day toast (today's time, month deviation).
async fn run_tray_action(app: AppHandle, action: TimerAction) {
    let result = match action {
        TimerAction::Start => crate::work_time::commands::start_timer(&app).await,
        TimerAction::Stop => crate::work_time::commands::stop_timer(&app).await,
    };
    match result {
        Ok(()) if action == TimerAction::Stop => {
            // A success already refreshed the tray through `notify`.
            let path = settings_file::settings_path(&app);
            if notice_settings(path.as_deref()).allows(Toast::DaySummary) {
                let n = crate::day_summary::commands::stop_notice(&app).await;
                toast(&app, "day_summary", &n.title, &n.body);
            }
        }
        Ok(()) => {}
        Err(e) => {
            if let Some(n) = tray_view::failure_notice(action, &e) {
                toast(&app, "work_time", &n.title, &n.body);
            }
            refresh_tray(&app);
        }
    }
}

/// Registers `HealthState` and builds the tray in the grey `Starting` state.
/// Returns the wake receiver for `start`.
pub fn build_tray(app: &tauri::App) -> tauri::Result<mpsc::Receiver<()>> {
    let (state, rx) = HealthState::new();
    app.manage(state);

    let work = MenuItem::with_id(app, "work", "Czas pracy: wczytywanie…", false, None::<&str>)?;
    app.manage(TrayWorkItem {
        item: work.clone(),
        shown: Mutex::new(None),
        applied: Mutex::new(None),
    });
    let separator = PredefinedMenuItem::separator(app)?;
    let open = MenuItem::with_id(app, "open", "Otwórz", true, None::<&str>)?;
    let check = MenuItem::with_id(app, "check", "Sprawdź teraz", true, None::<&str>)?;
    let quit = MenuItem::with_id(app, "quit", "Zakończ", true, None::<&str>)?;
    let break_line = MenuItem::with_id(
        app,
        "breaks-line",
        "Przerwy: wczytywanie…",
        false,
        None::<&str>,
    )?;
    let pause_30 = MenuItem::with_id(
        app,
        "breaks-pause-30",
        "Wstrzymaj na 30 min",
        false,
        None::<&str>,
    )?;
    let pause_60 = MenuItem::with_id(
        app,
        "breaks-pause-60",
        "Wstrzymaj na 1 h",
        false,
        None::<&str>,
    )?;
    let pause_120 = MenuItem::with_id(
        app,
        "breaks-pause-120",
        "Wstrzymaj na 2 h",
        false,
        None::<&str>,
    )?;
    let resume = MenuItem::with_id(app, "breaks-resume", "Wznów", false, None::<&str>)?;
    let breaks_menu = Submenu::with_id_and_items(
        app,
        "breaks",
        "Przerwy",
        true,
        &[&break_line, &pause_30, &pause_60, &pause_120, &resume],
    )?;
    // Filled from the engine's status by the first health round.
    app.manage(TrayBreakItems {
        line: break_line,
        pause: [pause_30, pause_60, pause_120],
        resume,
        applied: Mutex::new(None),
    });
    let menu = Menu::with_items(
        app,
        &[&work, &breaks_menu, &separator, &open, &check, &quit],
    )?;

    TrayIconBuilder::with_id(TRAY_ID)
        .icon(tray_image(TrayIconKind::Idle))
        .tooltip(tray_view::tooltip(
            Overall::Starting,
            &[],
            &WorkLine::Loading,
        ))
        .menu(&menu)
        .show_menu_on_left_click(false)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "work" => {
                let shown = app.try_state::<TrayWorkItem>().and_then(|w| w.shown());
                if let Some(action) = shown {
                    tauri::async_runtime::spawn(run_tray_action(app.clone(), action));
                }
            }
            "breaks-pause-30" => run_break_action(app, pause_input(PauseLength::M30)),
            "breaks-pause-60" => run_break_action(app, pause_input(PauseLength::H1)),
            "breaks-pause-120" => run_break_action(app, pause_input(PauseLength::H2)),
            "breaks-resume" => run_break_action(app, Input::Resume),
            "open" => show_main(app),
            "check" => {
                let _ = app.state::<GitlabRefreshState>().wake();
                let _ = app.state::<GithubRefreshState>().wake();
                let _ = app.state::<HealthState>().wake.send(());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_main(tray.app_handle());
            }
        })
        .build(app)?;
    Ok(rx)
}

/// Starts the check and watchdog threads. `settings_path` is `None` when the
/// app config dir cannot be resolved; every check then reports that failure.
pub fn start(app: &AppHandle, settings_path: Option<PathBuf>, wake_rx: mpsc::Receiver<()>) {
    let a = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("health-check".into())
        .spawn(move || check_loop(a, settings_path, wake_rx))
    {
        log::error!("health: cannot start check thread: {e}");
    }
    let a = app.clone();
    if let Err(e) = std::thread::Builder::new()
        .name("health-watchdog".into())
        .spawn(move || watchdog_loop(a))
    {
        log::error!("health: cannot start watchdog thread: {e}");
    }
}

fn update_tray(app: &AppHandle, snap: &HealthSnapshot, work: &WorkLine) {
    // The menu setters are called only here. The shown action is cleared before
    // them and set after, so a click during the change does nothing.
    if let Some(w) = app.try_state::<TrayWorkItem>() {
        let item = tray_view::work_item(snap.overall, work);
        // An unchanged item is left alone, so a click is never swallowed by a
        // needless clear. After a failed setter `applied` stays unset: retry.
        if w.applied() != Some(item) {
            w.set_applied(None);
            w.set_shown(None);
            let text_ok = w
                .item
                .set_text(item.text)
                .inspect_err(|e| log::warn!("health: tray work item text failed: {e}"))
                .is_ok();
            let enabled_ok = w
                .item
                .set_enabled(item.action.is_some())
                .inspect_err(|e| log::warn!("health: tray work item enable failed: {e}"))
                .is_ok();
            w.set_shown(item.action);
            if text_ok && enabled_ok {
                w.set_applied(Some(item));
            }
        }
    }
    update_break_items(app);
    let Some(tray) = app.tray_by_id(TRAY_ID) else {
        return;
    };
    if let Err(e) = tray.set_icon(Some(tray_image(tray_view::tray_icon(snap.overall, work)))) {
        log::warn!("health: tray icon update failed: {e}");
    }
    if let Err(e) = tray.set_tooltip(Some(tray_view::tooltip(snap.overall, &snap.sources, work))) {
        log::warn!("health: tray tooltip update failed: {e}");
    }
}

fn emit_snapshot(app: &AppHandle, snap: &HealthSnapshot) {
    if let Err(e) = app.emit(EVENT, snap) {
        log::warn!("health: emit failed: {e}");
    }
}

/// Pushes the stored snapshot to the tray and the webview unless a newer one
/// was already pushed. The check and watchdog threads publish independently;
/// re-reading the stored snapshot under `published` keeps the tray and the
/// panel on the latest state whatever order the two threads run in.
fn publish(app: &AppHandle, state: &HealthState) {
    let mut last = state.published.lock().unwrap_or_else(|p| p.into_inner());
    let snap = state.snapshot();
    if snap.seq <= *last {
        return;
    }
    *last = snap.seq;
    let work = state.work_line();
    update_tray(app, &snap, &work);
    emit_snapshot(app, &snap);
}

/// The `notices` block as it is now, read just before a toast it can turn off.
/// All on without a settings path.
pub(crate) fn notice_settings(settings_path: Option<&Path>) -> NoticeSettings {
    settings_path.map(load_notice_settings).unwrap_or_default()
}

/// Sends a toast unless notices are gated off. `area` prefixes the log line.
pub(crate) fn toast(app: &AppHandle, area: &str, title: &str, body: &str) {
    if !health::notices_allowed() {
        return;
    }
    if let Err(e) = app.notification().builder().title(title).body(body).show() {
        log::warn!("{area}: toast failed: {e}");
    }
}

/// Settings first, then the app data store, which is reported even when
/// `settings.json` is broken, then GitLab, GitHub, mail, reminders, breaks
/// and autostart.
fn probe_round(
    settings_path: &Option<PathBuf>,
    store: &StoreHandle,
    today: NaiveDate,
    gitlab: Option<SourceStatus>,
    github: Option<SourceStatus>,
    mail: Option<SourceStatus>,
    autostart: Option<SourceStatus>,
) -> (Vec<SourceStatus>, Option<AppDataDetails>) {
    let mut sources = match settings_path {
        Some(p) => health::probe(p),
        None => health::unresolved_config_dir(),
    };
    let (store_source, app_data) = health::store_probe(store, today);
    sources.push(store_source);
    // Absent until the first GitLab round has finished.
    sources.extend(gitlab);
    // Likewise for GitHub.
    sources.extend(github);
    // Absent until the first mail pass has finished.
    sources.extend(mail);
    // Omitted without a settings path: the Settings source reports that.
    if let Some(p) = settings_path {
        sources.push(health::reminders_status(p));
        sources.push(health::breaks_status(p));
    }
    // Absent until the start-up sync has finished.
    sources.extend(autostart);
    (sources, app_data)
}

fn check_loop(app: AppHandle, settings_path: Option<PathBuf>, wake_rx: mpsc::Receiver<()>) {
    let mut baseline: Vec<SourceStatus> = Vec::new();
    loop {
        check_round(&app, &settings_path, &mut baseline);

        #[cfg(debug_assertions)]
        if std::env::var("DAY_NAVIGATOR_STALL_CHECKS").as_deref() == Ok("1") {
            log::warn!("health: stall switch on, check thread blocked");
            loop {
                std::thread::park();
            }
        }

        match wake_rx.recv_timeout(CHECK_INTERVAL) {
            Ok(()) => while wake_rx.try_recv().is_ok() {},
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
    }
}

fn check_round(app: &AppHandle, settings_path: &Option<PathBuf>, baseline: &mut Vec<SourceStatus>) {
    let state = app.state::<HealthState>();
    let today = Local::now().date_naive();
    let (sources, app_data) = probe_round(
        settings_path,
        &app.state::<StoreHandle>(),
        today,
        health::gitlab_status(&app.state::<GitlabRefreshState>().snapshot()),
        health::github_status(&app.state::<GithubRefreshState>().snapshot()),
        health::mail_status(&app.state::<MailState>().snapshot()),
        crate::autostart::startup::status(app),
    );
    // Today's work next to the probe, so a hanging read is caught by the
    // watchdog. Stored before `seq` is bumped below: a publish that sees the new
    // `seq` also sees the new work line.
    let read = app.state::<StoreHandle>().with_store(today, |store| {
        today_work(store, chrono::Utc::now().timestamp_millis(), &Local)
    });
    match read {
        Ok(w) => state.set_work_line(WorkLine::Known(w)),
        Err(WorkTimeError::Store(StoreError::Busy)) => log::debug!("work_time: tray read busy"),
        Err(e) => {
            log::warn!("work_time: tray read failed: {}", e.kind());
            state.set_work_line(WorkLine::Unavailable);
        }
    }
    // Stamp as soon as the probe returns. The probe is the part that can hang;
    // stamping after the blocking tray calls below let the watchdog flag a
    // finished round as stalled.
    state.stamp_heartbeat();

    let transitions = health::transitions(baseline, &sources);
    *baseline = health::baseline(baseline, &sources);

    {
        let mut guard = state.write();
        // The watchdog owns the stall flag and sets it before taking this lock,
        // so reading it here keeps the stored overall consistent with it.
        let stale = state.stale.load(Ordering::Acquire);
        let seq = guard.seq + 1;
        *guard = HealthSnapshot {
            overall: health::overall(&sources, stale, true),
            sources,
            checked_at_ms: Some(now_ms()),
            seq,
            app_data,
        };
    }

    // Tray and panel first: the reliable channel never lags the toast.
    publish(app, &state);
    // Only the toast is filtered: the events and log lines below get them all.
    if !transitions.is_empty() {
        let notices = notice_settings(settings_path.as_deref());
        let shown = health::filter_transitions(&transitions, notices);
        if let Some(notice) = health::notice_for(&shown) {
            toast(app, "health", &notice.title, &notice.body);
        }
    }
    if !transitions.is_empty() {
        let now = Local::now().naive_local();
        let today = now.date();
        let recorded = app.state::<StoreHandle>().with_store(today, |s| {
            events::record(s, today, now, &events::from_transitions(&transitions))
        });
        match recorded {
            Ok(n) if n > 0 => events::commands::notify(app),
            Ok(_) => {}
            Err(EventError::Store(StoreError::Busy)) => log::debug!("events: record busy"),
            Err(e) => log::warn!("events: record failed: {}", e.kind()),
        }
    }
    for t in &transitions {
        log::info!(
            "health: {} {} -> {}",
            t.id.key(),
            // No from-kind: Unknown, Ok or NotConfigured. No to-kind: recovery to Ok.
            t.from_kind.as_deref().unwrap_or("-"),
            t.to_kind.as_deref().unwrap_or("ok"),
        );
    }
}

fn watchdog_loop(app: AppHandle) {
    let state = app.state::<HealthState>();
    state.stamp_heartbeat();
    let mut last_wake = Instant::now();
    let mut resumed_at: Option<Instant> = None;
    loop {
        std::thread::sleep(WATCHDOG_INTERVAL);
        let now = Instant::now();
        let gap = now.duration_since(last_wake);
        last_wake = now;

        if health::is_resume(gap, RESUME_GAP) {
            // The machine slept: give the check loop a fresh grace period and
            // run a round now instead of waiting out its 30 s timer.
            resumed_at = Some(now);
            let _ = state.wake.send(());
            let _ = app.state::<GitlabRefreshState>().wake();
            let _ = app.state::<GithubRefreshState>().wake();
        }

        let action = health::watchdog_step(
            state.stale.load(Ordering::Acquire),
            state.heartbeat_age(),
            gap,
            resumed_at.map(|t| now.duration_since(t)),
            STALE_AFTER,
            RESUME_GAP,
        );
        let stale = match action {
            health::WatchdogAction::Stall => true,
            health::WatchdogAction::Clear => false,
            health::WatchdogAction::Nothing => continue,
        };
        state.stale.store(stale, Ordering::Release);
        {
            let mut guard = state.write();
            guard.overall = health::overall(&guard.sources, stale, guard.checked_at_ms.is_some());
            guard.seq += 1;
        }
        publish(&app, &state);
        if stale {
            log::warn!("health: check loop stalled");
            toast(&app, "health", STALL_TITLE, "");
        } else {
            log::info!("health: check loop resumed");
        }
    }
}
