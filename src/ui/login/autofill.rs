//! A single, user-initiated pass over the foreground browser. No hooks or keystrokes.
use std::time::{Duration, Instant};
use windows::Win32::{
    System::{Com::*, Variant::VARIANT},
    UI::{Accessibility::*, WindowsAndMessaging::*},
};
use windows::core::BSTR;

#[derive(Clone, Copy, PartialEq)]
enum Status {
    Waiting(Instant),
    Importing(Instant),
    Saving { attempt: Instant, since: Instant },
    RetryImport,
    Done,
    Imported,
    Manual,
}

fn key() -> egui::Id {
    egui::Id::unique("registration-autofill")
}

pub(super) fn reset(ctx: &egui::Context) {
    ctx.data_mut(|d| d.remove::<Status>(key()));
}

fn current(ctx: &egui::Context) -> Option<Status> {
    ctx.data(|d| d.get_temp(key()))
}

const LIMIT: Duration = Duration::from_secs(15);
const SAVE_LIMIT: Duration = Duration::from_secs(90);

fn retry_mode(status: Option<Status>) -> Mode {
    match status {
        Some(Status::Saving { .. } | Status::Done | Status::RetryImport) => Mode::Import,
        _ => Mode::Detect,
    }
}

pub(super) fn show(
    ui: &mut egui::Ui,
    palette: &crate::theme::Palette,
    locale: crate::i18n::Locale,
) {
    use crate::i18n::gettext;
    let ctx = ui.ctx().clone();
    let state = current(&ctx);
    if matches!(state, Some(Status::Waiting(_) | Status::Importing(_))) {
        super::wrapped(
            ui,
            gettext(
                locale,
                "Open the dashboard tab in Chrome or Edge within 15 seconds.",
            ),
            crate::theme::regular(13.0),
            palette.text,
        );
        if crate::theme::link(
            ui,
            gettext(locale, "Cancel"),
            crate::theme::regular(13.0),
            palette.accent,
        )
        .clicked()
        {
            reset(&ctx);
            ctx.request_repaint();
        }
        return;
    }
    let fill_clicked = crate::theme::pill_button(ui, palette, &gettext(locale, "Fill form"), false)
        .on_hover_text(
            gettext(
                locale,
                "Switch to Chrome or Edge. Only empty fields will be filled.",
            )
            .as_ref(),
        )
        .clicked();
    let empty = ctx
        .data(|d| d.get_temp::<String>(egui::Id::unique("login-id-draft")))
        .is_some_and(|s| s.is_empty());
    let import_clicked = empty
        && crate::theme::link(
            ui,
            gettext(locale, "Get ID after saving"),
            crate::theme::regular(13.0),
            palette.accent,
        )
        .on_hover_text(
            gettext(
                locale,
                "Switch to the saved app in Chrome or Edge. We’ll check its address once.",
            )
            .as_ref(),
        )
        .clicked();
    if fill_clicked || import_clicked {
        launch(
            &ctx,
            if import_clicked {
                Mode::Import
            } else {
                Mode::Fill
            },
        );
    }
    let message = match state {
        Some(Status::Imported) => gettext(locale, "ID imported. Check it before signing in."),
        Some(Status::Done) => gettext(
            locale,
            "Check the fields and choose Add next to the address if needed.",
        ),
        Some(Status::Manual) => gettext(
            locale,
            "Page not recognized. Fill the form or paste the app address manually.",
        ),
        _ => gettext(
            locale,
            "No extension needed. Switch back to Chrome or Edge after clicking.",
        ),
    };
    super::wrapped(ui, message, crate::theme::regular(12.5), palette.secondary);
}

fn guide_key() -> egui::Id {
    egui::Id::unique("guided-registration")
}

pub(super) fn guided(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp::<bool>(guide_key()))
        .unwrap_or(false)
}

pub(super) fn begin(ctx: &egui::Context) {
    reset(ctx);
    super::open_steps(ctx);
    ctx.data_mut(|d| {
        d.insert_temp(guide_key(), true);
        d.remove::<bool>(egui::Id::unique("focus-login-id"));
    });
    ctx.open_url(egui::OpenUrl::new_tab(super::CREATE_APP_URL));
    launch(ctx, Mode::NewForm);
}

pub(super) fn end_setup(ctx: &egui::Context) {
    ctx.data_mut(|d| {
        d.remove::<Status>(key());
        d.remove::<bool>(guide_key());
    });
}

pub(super) fn cancel_active(ctx: &egui::Context) -> bool {
    let status = current(ctx);
    let active = matches!(
        status,
        Some(Status::Waiting(_) | Status::Importing(_) | Status::Saving { .. })
    );
    if guided(ctx) && (active || status == Some(Status::Imported)) {
        stop_guided_attempt(ctx, false);
    } else if active {
        reset(ctx);
    } else {
        return false;
    }
    true
}

/// Cancel and the worker's finish() can run during the same frame. Drop
/// an unsubmitted import atomically with the attempt, before a retry or
/// handing the field to the user. The guide has no editable field.
fn stop_guided_attempt(ctx: &egui::Context, manual: bool) {
    ctx.data_mut(|d| {
        if d.get_temp(key()) == Some(Status::Imported) {
            d.insert_temp(egui::Id::unique("login-id-draft"), String::new());
        }
        d.remove::<Status>(key());
        if manual {
            d.remove::<bool>(guide_key());
            d.insert_temp(egui::Id::unique("focus-login-id"), true);
        }
    });
    ctx.request_repaint();
}

pub(super) fn guide(ui: &mut egui::Ui, app: &mut crate::app::App, short: bool) {
    let ctx = ui.ctx().clone();
    let palette = app.palette;
    use crate::i18n::gettext;
    let locale = app.locale;
    let status = current(&ctx);
    let saving = matches!(status, Some(Status::Saving { .. }));
    let waiting = saving || matches!(status, Some(Status::Waiting(_) | Status::Importing(_)));
    let draft = ctx.data(|d| d.get_temp::<String>(egui::Id::unique("login-id-draft")));
    let verified_shape = draft.as_deref().and_then(super::registration_input);
    // Only the guided "Continue sign-in" action authorizes starting OAuth.
    // The manual import remains draft-only, and never opens anything.
    if status == Some(Status::Imported)
        && let Some(id) = verified_shape
    {
        super::close_steps(&ctx);
        app.actions
            .push(crate::model::Action::SignIn(id.to_owned()));
        return;
    }
    let (heading, detail, primary) = if saving || status == Some(Status::Done) {
        (
            gettext(locale, "Save the form on Spotify"),
            if saving {
                gettext(
                    locale,
                    "Check the redirect URI and select Web API if offered. Choose Save only if you agree to the terms. If sign-in stalls, click below and return to the saved app.",
                )
            } else {
                gettext(
                    locale,
                    "If the redirect URI is missing, choose Add. Select Web API if offered and choose Save only if you agree to the terms. Then click below and return to your saved app.",
                )
            },
            gettext(locale, "Saved, sign in"),
        )
    } else if waiting {
        (
            gettext(locale, "Switch to your browser"),
            gettext(
                locale,
                "Keep Spotify active in Chrome or Edge for up to 15 seconds.",
            ),
            gettext(locale, "Cancel"),
        )
    } else if status == Some(Status::RetryImport) {
        (
            gettext(locale, "Open your saved app"),
            gettext(
                locale,
                "Open your app in the Spotify dashboard. Click below and return to that tab in Chrome or Edge. You don’t need to fill the form again.",
            ),
            gettext(locale, "Retry sign-in"),
        )
    } else {
        let manual = status == Some(Status::Manual);
        (
            if manual {
                gettext(locale, "Check the Spotify tab")
            } else {
                gettext(locale, "Continue in Spotify")
            },
            gettext(
                locale,
                "Sign in if prompted. Open Create app or your saved app. Click below and switch back to Chrome or Edge.",
            ),
            if manual {
                gettext(locale, "Retry sign-in")
            } else {
                gettext(locale, "Continue sign-in")
            },
        )
    };
    super::wrapped(ui, heading, crate::theme::bold(19.0), palette.text);
    // At high zoom keep the action above the scroll fold. The same
    // instructions remain available below it.
    let instructions = |ui: &mut egui::Ui| {
        super::wrapped(
            ui,
            detail.as_ref(),
            crate::theme::regular(14.0),
            palette.secondary,
        );
    };
    if !short {
        instructions(ui);
        ui.add_space(6.0);
    }
    if let Some(Status::Waiting(start) | Status::Importing(start)) = status {
        // The only action here cancels setup. Keep it secondary and show
        // the time remaining without requesting a continuous animation.
        let remaining = LIMIT.saturating_sub(start.elapsed());
        let seconds = remaining.as_secs_f32().ceil() as u64;
        if seconds > 0 {
            let label = gettext(locale, "Waiting for Spotify · {seconds}s")
                .replace("{seconds}", &seconds.to_string());
            super::wrapped(ui, label, crate::theme::medium(14.0), palette.accent);
            ctx.request_repaint_after(remaining.min(Duration::from_secs(1)));
        }
        if crate::theme::pill_button(ui, &palette, &primary, false).clicked() {
            stop_guided_attempt(&ctx, false);
            return;
        }
    } else if super::big_button(ui, app, &primary) {
        // After Save never modify the form again, even if navigation
        // has not finished by the time the browser receives focus.
        launch(&ctx, retry_mode(status));
        return;
    }
    if let Some(Status::Saving { since, .. }) = status {
        let remaining = SAVE_LIMIT.saturating_sub(since.elapsed());
        let seconds = remaining.as_secs_f32().ceil() as u64;
        if seconds > 0 {
            let label = gettext(locale, "Waiting for Save · {seconds}s")
                .replace("{seconds}", &seconds.to_string());
            super::wrapped(ui, label, crate::theme::medium(14.0), palette.accent);
            ctx.request_repaint_after(remaining.min(Duration::from_secs(1)));
        }
    }
    if short {
        instructions(ui);
    }
    if saving
        && crate::theme::link(
            ui,
            gettext(locale, "Cancel"),
            crate::theme::regular(13.0),
            palette.secondary,
        )
        .clicked()
    {
        stop_guided_attempt(&ctx, false);
        return;
    }
    if !waiting
        && crate::theme::link(
            ui,
            gettext(locale, "Open dashboard"),
            crate::theme::regular(13.0),
            palette.secondary,
        )
        .clicked()
    {
        ctx.open_url(egui::OpenUrl::new_tab(super::DASHBOARD_URL));
    }
    // A listener using another browser can switch immediately. Invalidate
    // the current attempt before giving focus to the manual field.
    if crate::theme::link(
        ui,
        gettext(locale, "Set up manually"),
        crate::theme::regular(13.0),
        palette.secondary,
    )
    .clicked()
    {
        stop_guided_attempt(&ctx, true);
    }
    if !waiting
        && crate::theme::link(
            ui,
            gettext(locale, "Back"),
            crate::theme::regular(13.0),
            palette.secondary,
        )
        .clicked()
    {
        super::close_steps(&ctx);
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Mode {
    NewForm,
    Fill,
    Import,
    Detect,
}

fn launch(ctx: &egui::Context, mode: Mode) {
    let start = Instant::now();
    let pending = if mode == Mode::Import && guided(ctx) {
        Status::Importing(start)
    } else {
        Status::Waiting(start)
    };
    // Replace the waiting attempt atomically. If the automatic import
    // won the race with a click, let the next frame consume its result.
    let started = ctx.data_mut(|d| {
        if mode == Mode::Import && d.get_temp(key()) == Some(Status::Imported) {
            return false;
        }
        d.insert_temp(key(), pending);
        true
    });
    if !started {
        ctx.request_repaint();
        return;
    }
    // Headless tests must not inspect real desktop windows. Their simulated
    // worker completes via finish() or the same cancel action as production.
    if cfg!(test) {
        return;
    }
    let worker = ctx.clone();
    if std::thread::Builder::new()
        .name("registration".into())
        .spawn(move || {
            let active = || start.elapsed() < LIMIT && current(&worker) == Some(pending);
            let result = run(active, mode, &worker, start);
            finish(&worker, start, result);
            worker.request_repaint();
        })
        .is_err()
    {
        finish(ctx, start, None);
    }
}

fn form_allowed(mode: Mode, url: &str) -> bool {
    match mode {
        Mode::NewForm => url.strip_suffix('/').unwrap_or(url) == super::CREATE_APP_URL,
        Mode::Detect | Mode::Fill => create_page(url),
        Mode::Import => false,
    }
}

fn create_page(url: &str) -> bool {
    matches!(
        url.strip_prefix("https://developer.spotify.com/dashboard")
            .map(|p| p.strip_suffix('/').unwrap_or(p)),
        Some("" | "/create" | "/create-app" | "/new")
    )
}

fn field(label: &str) -> Option<usize> {
    let label = label.trim().trim_end_matches('*').trim().to_lowercase();
    // The dashboard includes the required marker in the accessible name.
    let name = label.strip_suffix(" (required)").unwrap_or(&label);
    match name {
        "app name" | "application name" | "название приложения" => Some(0),
        "app description" | "description" | "application description" | "описание приложения" => {
            Some(1)
        }
        "redirect uri" | "redirect uris" | "redirect url" | "адреса перенаправления" => {
            Some(2)
        }
        _ => None,
    }
}

struct Apartment;
impl Drop for Apartment {
    fn drop(&mut self) {
        // SAFETY: constructed only after successful CoInitializeEx on this worker.
        unsafe { CoUninitialize() }
    }
}

fn finish(ctx: &egui::Context, start: Instant, result: Option<Outcome>) {
    ctx.data_mut(|d| {
        let status = d.get_temp(key());
        if !matches!(status, Some(Status::Waiting(t) | Status::Importing(t) | Status::Saving { attempt: t, .. }) if t == start)
        {
            return;
        }
        let draft = egui::Id::unique("login-id-draft");
        let state = match result {
            Some(Outcome::Filled) => Status::Done,
            Some(Outcome::Imported(id))
                if d.get_temp::<String>(draft).is_some_and(|s| s.is_empty()) =>
            {
                d.insert_temp(draft, id);
                d.remove::<bool>(draft.with("invalid-paste"));
                Status::Imported
            }
            None if matches!(status, Some(Status::Importing(_))) => Status::RetryImport,
            _ => Status::Manual,
        };
        d.insert_temp(key(), state);
    });
}

enum Outcome {
    Filled,
    Imported(String),
}

fn saved_id(url: &str) -> Option<&str> {
    url.strip_prefix("https://developer.spotify.com/dashboard/")?;
    super::registration_input(url)
}

fn is_api(label: &str) -> bool {
    label.trim().eq_ignore_ascii_case("Web API")
}

fn is_add(label: &str) -> bool {
    matches!(
        label.trim().to_lowercase().as_str(),
        "add" | "добавить" | "add redirect uri"
    )
}

// Require a single exact accessible name, even if a duplicate is disabled.
fn unique_control(
    items: IUIAutomationElementArray,
    matches: fn(&str) -> bool,
) -> Option<IUIAutomationElement> {
    let mut found = None;
    // SAFETY: the array and its elements belong to this initialized COM worker.
    unsafe {
        for i in 0..items.Length().ok()? {
            let item = items.GetElement(i).ok()?;
            if matches(&item.CurrentName().ok()?.to_string()) && found.replace(item).is_some() {
                return None;
            }
        }
        let item = found?;
        item.CurrentIsEnabled().ok()?.as_bool().then_some(item)
    }
}

// Retry only a missing result, never a conflicting form or a failed UIA call.
// No handles from a partial scan are retained between attempts.
fn wait_for_render<T>(
    active: impl Fn() -> bool,
    scan: impl FnMut() -> Result<Option<T>, ()>,
    pause: impl FnMut(Duration),
) -> Option<T> {
    poll_form(active, scan, Duration::from_millis(150), pause)
}

fn poll_form<T>(
    active: impl Fn() -> bool,
    mut scan: impl FnMut() -> Result<Option<T>, ()>,
    mut delay: Duration,
    mut pause: impl FnMut(Duration),
) -> Option<T> {
    while active() {
        if let Some(fields) = scan().ok()? {
            return active().then_some(fields);
        }
        if !active() {
            break;
        }
        pause(delay);
        delay = (delay * 2).min(Duration::from_millis(900));
    }
    None
}

// Follow only a same-document navigation after a guided fill. Never rediscover
// a tab, inspect other pages, or repeat a write while waiting for Save.
fn after_fill(
    ctx: &egui::Context,
    start: Instant,
    read_url: impl Fn() -> Option<String>,
    pause: impl Fn(Duration),
) -> Option<Outcome> {
    let since = Instant::now();
    let saving = Status::Saving {
        attempt: start,
        since,
    };
    let watch = ctx.data_mut(|d| {
        if d.get_temp(key()) != Some(Status::Waiting(start))
            || d.get_temp::<bool>(guide_key()) != Some(true)
        {
            return false;
        }
        d.insert_temp(key(), saving);
        true
    });
    if !watch {
        return Some(Outcome::Filled);
    }
    ctx.request_repaint();
    let active = || since.elapsed() < SAVE_LIMIT && current(ctx) == Some(saving);
    while active() {
        let Some(url) = read_url() else { break };
        if let Some(id) = saved_id(&url) {
            if active() {
                return Some(Outcome::Imported(id.to_owned()));
            }
            break;
        }
        if !form_allowed(Mode::NewForm, &url) {
            break;
        }
        pause(Duration::from_millis(500));
    }
    Some(Outcome::Filled)
}

fn run(
    active: impl Fn() -> bool,
    mode: Mode,
    ctx: &egui::Context,
    start: Instant,
) -> Option<Outcome> {
    // SAFETY: the foreground handle is borrowed, never closed.
    run_with_window(active, mode, ctx, start, || unsafe {
        GetForegroundWindow()
    })
}

fn run_with_window(
    active: impl Fn() -> bool,
    mode: Mode,
    ctx: &egui::Context,
    start: Instant,
    foreground: impl Fn() -> windows::Win32::Foundation::HWND,
) -> Option<Outcome> {
    // SAFETY: all COM objects stay on this worker and drop before the apartment.
    // The window handle is borrowed, never closed, and rechecked before writes.
    unsafe {
        let hwnd = loop {
            if !active() {
                return None;
            }
            let hwnd = foreground();
            let mut class = [0u16; 64];
            let len = GetClassNameW(hwnd, &mut class);
            if String::from_utf16_lossy(&class[..len as usize]) == "Chrome_WidgetWin_1" {
                break hwnd;
            }
            std::thread::sleep(Duration::from_millis(100));
        };
        // Opening a new tab first focuses the browser's previous document.
        // Allow navigation to settle before the single form-only attempt.
        if mode == Mode::NewForm {
            for _ in 0..20 {
                if !active() || foreground() != hwnd {
                    return None;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        }
        if !active() || foreground() != hwnd {
            return None;
        }
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().ok()?;
        let _apartment = Apartment;
        let api: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let window = api.ElementFromHandle(hwnd).ok()?;
        let find = |root: &IUIAutomationElement, kind: UIA_CONTROLTYPE_ID| {
            let filter = api
                .CreatePropertyCondition(UIA_ControlTypePropertyId, &VARIANT::from(kind.0))
                .ok()?;
            root.FindAll(TreeScope_Descendants, &filter).ok()
        };
        // A fresh Chromium process may start building its accessibility
        // tree only when the first client connects. Wait for the first
        // document in this window. Never choose between documents or
        // replace a document once selected.
        let doc = wait_for_render(
            || active() && foreground() == hwnd,
            || {
                let docs = find(&window, UIA_DocumentControlTypeId).ok_or(())?;
                match docs.Length().map_err(|_| ())? {
                    0 => Ok(None),
                    1 => docs.GetElement(0).map(Some).map_err(|_| ()),
                    _ => Err(()),
                }
            },
            std::thread::sleep,
        )?;
        // Chromium may expose the document URL through its legacy accessibility bridge.
        let address = || {
            if let Ok(value) =
                doc.GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                && let Ok(url) = value.CurrentValue()
                && !url.is_empty()
            {
                return Some(url);
            }
            doc.GetCurrentPatternAs::<IUIAutomationLegacyIAccessiblePattern>(
                UIA_LegacyIAccessiblePatternId,
            )
            .ok()?
            .CurrentValue()
            .ok()
        };
        if matches!(mode, Mode::Detect | Mode::Import) {
            if !active() || foreground() != hwnd || doc.CurrentIsOffscreen().ok()?.as_bool() {
                return None;
            }
            let url = address()?.to_string();
            if let Some(id) = saved_id(&url) {
                return (active() && foreground() == hwnd)
                    .then(|| Outcome::Imported(id.to_owned()));
            }
            if mode == Mode::Import || !create_page(&url) {
                return None;
            }
        }
        let ready = || {
            active()
                && foreground() == hwnd
                && doc.CurrentIsOffscreen().is_ok_and(|v| !v.as_bool())
                && address().is_some_and(|url| form_allowed(mode, &url.to_string()))
                && active()
                && foreground() == hwnd
        };
        // Stay bound to the initial document. A slow render can populate the
        // controls later. Never rediscover documents or retry any write.
        let (fields, redirect_field) = wait_for_render(
            ready,
            || {
                let edits = find(&doc, UIA_EditControlTypeId).ok_or(())?;
                let mut redirect_field = None;
                let mut fields: [Option<IUIAutomationValuePattern>; 3] = [None, None, None];
                let count = edits.Length().map_err(|_| ())?;
                for i in 0..count {
                    if !active() || foreground() != hwnd {
                        return Err(());
                    }
                    let edit = edits.GetElement(i).map_err(|_| ())?;
                    if edit.CurrentIsPassword().map_err(|_| ())?.as_bool() {
                        return Err(());
                    }
                    let Some(index) = field(&edit.CurrentName().map_err(|_| ())?.to_string())
                    else {
                        continue;
                    };
                    if !edit.CurrentIsEnabled().map_err(|_| ())?.as_bool() {
                        return Ok(None);
                    }
                    if index == 2 {
                        redirect_field = Some(edit.clone());
                    }
                    let value: IUIAutomationValuePattern = edit
                        .GetCurrentPatternAs(UIA_ValuePatternId)
                        .map_err(|_| ())?;
                    if value.CurrentIsReadOnly().map_err(|_| ())?.as_bool()
                        || fields[index].replace(value).is_some()
                    {
                        return Err(());
                    }
                }
                match fields {
                    [Some(name), Some(description), Some(uri)] => {
                        Ok(Some(([name, description, uri], redirect_field)))
                    }
                    _ => Ok(None),
                }
            },
            std::thread::sleep,
        )?;
        let new_redirect = fill(
            ready,
            |i| fields[i].CurrentValue().ok().map(|s| s.to_string()),
            |i, text| fields[i].SetValue(&BSTR::from(text)).ok(),
        )?;
        // Optional controls vary between Dashboard versions. Never invoke Save,
        // select agreements or toggle an already-selected product.
        if ready()
            && let Some(control) =
                find(&doc, UIA_CheckBoxControlTypeId).and_then(|list| unique_control(list, is_api))
            && let Ok(toggle) =
                control.GetCurrentPatternAs::<IUIAutomationTogglePattern>(UIA_TogglePatternId)
            && toggle.CurrentToggleState().ok() == Some(ToggleState_Off)
            && ready()
            && control.CurrentName().is_ok_and(|s| is_api(&s.to_string()))
        {
            let _ = toggle.Toggle();
        }
        // Only add an address we just supplied, in an isolated single-input row.
        if new_redirect
            && ready()
            && let Some(input) = redirect_field
            && let Ok(walker) = api.ControlViewWalker()
            && let Ok(row) = walker.GetParentElement(&input)
            && let Some(inputs) = find(&row, UIA_EditControlTypeId)
            && inputs.Length().ok() == Some(1)
            && let Ok(only) = inputs.GetElement(0)
            && api
                .CompareElements(&only, &input)
                .is_ok_and(|v| v.as_bool())
            && let Some(buttons) = find(&row, UIA_ButtonControlTypeId)
            && buttons.Length().ok() == Some(1)
            && let Some(button) = unique_control(buttons, is_add)
            && let Ok(invoke) =
                button.GetCurrentPatternAs::<IUIAutomationInvokePattern>(UIA_InvokePatternId)
            && fields[2]
                .CurrentValue()
                .is_ok_and(|s| s == crate::auth::personal_redirect_uri().as_str())
            && ready()
            && button.CurrentName().is_ok_and(|s| is_add(&s.to_string()))
        {
            let _ = invoke.Invoke();
        }
        if matches!(mode, Mode::NewForm | Mode::Detect) && ready() {
            return after_fill(
                ctx,
                start,
                || {
                    let visible = || {
                        foreground() == hwnd && doc.CurrentIsOffscreen().is_ok_and(|v| !v.as_bool())
                    };
                    if !visible() {
                        return None;
                    }
                    let url = address()?.to_string();
                    visible().then_some(url)
                },
                std::thread::sleep,
            );
        }
        Some(Outcome::Filled)
    }
}

fn fill(
    ready: impl Fn() -> bool,
    read: impl Fn(usize) -> Option<String>,
    write: impl Fn(usize, &str) -> Option<()>,
) -> Option<bool> {
    let redirect = crate::auth::personal_redirect_uri();
    let existing = read(2)?;
    if !existing.is_empty() && existing != redirect {
        return None;
    }
    let mut new_redirect = false;
    for (i, text) in [
        "Personal music library",
        "My personal desktop music player",
        &redirect,
    ]
    .into_iter()
    .enumerate()
    {
        if read(i)?.is_empty() {
            if !ready() {
                return None;
            }
            write(i, text)?;
            new_redirect |= i == 2;
        }
    }
    // Edge can apply the change before UI Automation reports it. Use the
    // remaining attempt time, with the original window and document guards.
    // Only read these same controls again. Never repeat a write.
    confirm_form(ready, read, &redirect, std::thread::sleep).map(|()| new_redirect)
}

fn confirm_form(
    ready: impl Fn() -> bool,
    read: impl Fn(usize) -> Option<String>,
    redirect: &str,
    pause: impl FnMut(Duration),
) -> Option<()> {
    poll_form(
        ready,
        || {
            let uri = read(2).ok_or(())?;
            if !uri.is_empty() && uri != redirect {
                return Err(());
            }
            let complete =
                uri == redirect && !read(0).ok_or(())?.is_empty() && !read(1).ok_or(())?.is_empty();
            Ok(complete.then_some(()))
        },
        Duration::from_millis(40),
        pause,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires a private desktop and the offline browser fixture"]
    fn isolated_browser_form() {
        use windows::Win32::Foundation::HWND;
        let env = |name| std::env::var(name).expect("start the Windows browser test runner");
        let hwnd = HWND(env("SPOTIRUST_QA_WINDOW").parse::<usize>().unwrap() as *mut _);
        let nonce = env("SPOTIRUST_QA_TITLE");
        assert!(nonce.len() == 32 && nonce.bytes().all(|c| c.is_ascii_hexdigit()));
        let expected = format!("Spotirust QA {nonce}");
        let start = Instant::now();
        let mode = env("SPOTIRUST_QA_MODE");
        let ctx = egui::Context::default();
        let action = match mode.as_str() {
            "import" => Mode::Import,
            "guided" | "away" | "address" => {
                ctx.data_mut(|d| {
                    d.insert_temp(guide_key(), true);
                    d.insert_temp(key(), Status::Waiting(start));
                    d.insert_temp(egui::Id::unique("login-id-draft"), String::new());
                });
                Mode::NewForm
            }
            "fill" | "reject" => Mode::Fill,
            _ => panic!("unexpected fixture mode"),
        };
        let result = run_with_window(
            || start.elapsed() < LIMIT,
            action,
            &ctx,
            start,
            || {
                let mut title = [0; 256];
                // SAFETY: the runner owns this temporary window and passes
                // its random title. Never inspect the user's foreground app.
                let len = unsafe { GetWindowTextW(hwnd, &mut title) };
                if String::from_utf16_lossy(&title[..len as usize]).starts_with(&expected) {
                    hwnd
                } else {
                    HWND::default()
                }
            },
        );
        match mode.as_str() {
            "fill" => assert!(matches!(result, Some(Outcome::Filled))),
            "guided" | "away" | "address" => {
                assert!(
                    matches!(current(&ctx),Some(Status::Saving { attempt, .. }) if attempt == start)
                );
                finish(&ctx, start, result);
                let draft = ctx.data(|d| d.get_temp::<String>(egui::Id::unique("login-id-draft")));
                // Chromium can defer exposing a URL-only history change
                // until the document changes. Focus loss must then stop
                // the watch with an empty draft.
                if mode == "guided"
                    || (mode == "address" && current(&ctx) == Some(Status::Imported))
                {
                    assert!(current(&ctx) == Some(Status::Imported));
                    assert_eq!(draft.as_deref(), Some("0123456789abcdef0123456789abcdef"));
                } else {
                    assert!(current(&ctx) == Some(Status::Done));
                    assert_eq!(draft.as_deref(), Some(""));
                }
            }
            "import" => assert!(
                matches!(result, Some(Outcome::Imported(id)) if id == "0123456789abcdef0123456789abcdef")
            ),
            "reject" => assert!(result.is_none()),
            _ => panic!("unexpected fixture mode"),
        }
    }

    fn signed_out(name: &str) -> (egui::Context, crate::app::App) {
        use crate::backend::{AuthStatus, Waker};
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        ctx.enable_accesskit();
        let mut app = crate::app::tests::isolated_app(&Waker::default(), name);
        app.backend.set_offline(true);
        app.auth = AuthStatus::SignedOut;
        app.actions.clear();
        (ctx, app)
    }

    #[test]
    fn saved_button_is_available_while_waiting_and_ignores_a_late_import() {
        use crate::i18n::{LOCALES, Locale, gettext};
        for &locale in LOCALES {
            let label = gettext(locale, "Saved, sign in");
            match locale {
                Locale::English => assert_eq!(label, "Saved, sign in"),
                Locale::Russian => assert_eq!(label, "Сохранил, войти"),
                _ => assert_ne!(label, "Saved, sign in", "{locale:?}"),
            }
            for palette in [
                crate::theme::Palette::dark(),
                crate::theme::Palette::light(),
            ] {
                check_saved_button(locale, &label, palette);
            }
        }
    }

    fn check_saved_button(
        locale: crate::i18n::Locale,
        label: &str,
        palette: crate::theme::Palette,
    ) {
        use egui::accesskit::{Action, ActionRequest, Role, TreeId};
        let (ctx, mut app) = signed_out(locale.tag());
        app.locale = locale;
        app.palette = palette;
        crate::theme::apply(&ctx, &palette);
        let old = Instant::now() - Duration::from_secs(2);
        super::super::open_steps(&ctx);
        ctx.data_mut(|d| {
            d.insert_temp(guide_key(), true);
            d.insert_temp(
                key(),
                Status::Saving {
                    attempt: old,
                    since: old,
                },
            );
        });
        let mut draw = |size, events| {
            let mut out = ctx.run_ui(
                egui::RawInput {
                    events,
                    screen_rect: Some(egui::Rect::from_min_size(egui::Pos2::ZERO, size)),
                    ..Default::default()
                },
                |ui| super::super::show(&mut app, ui, false),
            );
            out.textures_delta.clear();
            out.platform_output.accesskit_update.unwrap()
        };
        let normal = egui::vec2(760.0, 520.0);
        let zoomed = normal / 2.5;
        let mut visible_button = |size, label: &str| {
            draw(size, vec![]);
            let tree = draw(size, vec![]);
            let (id, button) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.role() == Role::Button && node.label() == Some(label))
                .unwrap();
            let bounds = button.bounds().unwrap();
            let area = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
            let card = super::super::layout::Card::new(area, false, 400.0, Some(size.y));
            let viewport = (card.rect - card.padding).shrink(1.0);
            assert!(
                bounds.x0 >= f64::from(viewport.left()) - 0.5
                    && bounds.x1 <= f64::from(viewport.right()) + 0.5
                    && bounds.y0 >= f64::from(viewport.top()) - 0.5
                    && bounds.y1 <= f64::from(viewport.bottom()) + 0.5,
                "{label} {size:?} {bounds:?}"
            );
            *id
        };
        visible_button(egui::vec2(3840.0, 2160.0), label);
        for zoom in [1.0, 1.25, 1.5, 1.75, 2.0, 2.25] {
            visible_button(normal / zoom, label);
        }
        // The helper may time out or be cancelled while the window is small.
        // Every recovery path needs a visible button before scrolling.
        for (status, action) in [
            (None, "Continue sign-in"),
            (Some(Status::Waiting(old)), "Cancel"),
            (Some(Status::Importing(old)), "Cancel"),
            (Some(Status::Manual), "Retry sign-in"),
            (Some(Status::RetryImport), "Retry sign-in"),
            (Some(Status::Done), "Saved, sign in"),
        ] {
            reset(&ctx);
            if let Some(state) = status {
                ctx.data_mut(|d| d.insert_temp(key(), state));
            }
            let translated = crate::i18n::gettext(locale, action);
            visible_button(normal, &translated);
            visible_button(zoomed, &translated);
        }
        ctx.data_mut(|d| {
            d.insert_temp(
                key(),
                Status::Saving {
                    attempt: old,
                    since: old,
                },
            )
        });
        let id = visible_button(zoomed, label);
        draw(
            zoomed,
            vec![egui::Event::AccessKitActionRequest(ActionRequest {
                target_tree: TreeId::ROOT,
                target_node: id,
                action: Action::Click,
                data: None,
            })],
        );
        let Some(Status::Importing(next)) = current(&ctx) else {
            panic!("expected an import attempt")
        };
        finish(&ctx, old, Some(Outcome::Imported("old".into())));
        assert!(current(&ctx) == Some(Status::Importing(next)));
        let id = "0123456789abcdef0123456789abcdef";
        finish(&ctx, next, Some(Outcome::Imported(id.into())));
        launch(&ctx, Mode::Import);
        draw(zoomed, vec![]);
        draw(zoomed, vec![]);
        assert!(
            matches!(app.actions.as_slice(), [crate::model::Action::SignIn(value)] if value == id)
        );
        assert!(app.settings.web_client_id.is_none());
        app.backend.shutdown();
    }

    #[test]
    fn missing_the_saved_tab_keeps_guided_retries_read_only() {
        let ctx = egui::Context::default();
        ctx.data_mut(|d| d.insert_temp(guide_key(), true));
        launch(&ctx, Mode::Import);
        for _ in 0..2 {
            let Some(Status::Importing(start)) = current(&ctx) else {
                panic!("expected a read-only lookup");
            };
            finish(&ctx, start, None);
            assert!(current(&ctx) == Some(Status::RetryImport));
            let mode = retry_mode(current(&ctx));
            assert!(!form_allowed(mode, super::super::CREATE_APP_URL));
            launch(&ctx, mode);
        }
        assert!(cancel_active(&ctx));
        assert!(current(&ctx).is_none());
    }

    #[test]
    fn escape_cancels_a_ready_import_before_going_back() {
        let (ctx, mut app) = signed_out("guide-back");
        super::super::open_steps(&ctx);
        ctx.data_mut(|d| {
            d.insert_temp(guide_key(), true);
            d.insert_temp(key(), Status::Imported);
            d.insert_temp(
                egui::Id::unique("login-id-draft"),
                "0123456789abcdef0123456789abcdef".to_owned(),
            );
        });
        for (pressed, still_open) in [(true, true), (false, true), (true, false)] {
            let input = egui::RawInput {
                events: vec![egui::Event::Key {
                    key: egui::Key::Escape,
                    physical_key: None,
                    pressed,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                }],
                ..Default::default()
            };
            let mut out = ctx.run_ui(input, |ui| super::super::show(&mut app, ui, false));
            out.textures_delta.clear();
            assert!(current(&ctx).is_none());
            assert_eq!(guided(&ctx), still_open);
            assert_eq!(super::super::show_steps(&app, &ctx), still_open);
            assert!(app.actions.is_empty());
        }
        app.backend.shutdown();
    }

    #[test]
    fn rejected_registration_can_import_a_replacement_without_typing_first() {
        use crate::backend::{AuthStatus, SignInProblem};
        use egui::accesskit::{Action, ActionRequest, Role, TreeId};

        for problem in [
            SignInProblem::UnknownClient,
            SignInProblem::MalformedClientId,
            SignInProblem::SharedRetired,
        ] {
            let (ctx, mut app) = signed_out("rejected-registration");
            app.locale = crate::i18n::Locale::English;
            app.auth = AuthStatus::Refused(problem);
            let draw = |app: &mut crate::app::App, events| {
                let mut out = ctx.run_ui(
                    egui::RawInput {
                        events,
                        ..Default::default()
                    },
                    |ui| super::super::show(app, ui, false),
                );
                out.textures_delta.clear();
                assert!(out.platform_output.commands.is_empty());
                out.platform_output.accesskit_update.unwrap()
            };
            let find = |tree: &egui::accesskit::TreeUpdate, role, label: &str| {
                tree.nodes
                    .iter()
                    .find(|(_, node)| node.role() == role && node.label() == Some(label))
                    .map(|(id, _)| *id)
            };
            draw(&mut app, vec![]);
            let empty = draw(&mut app, vec![]);
            let import = find(&empty, Role::Link, "Get ID after saving")
                .unwrap_or_else(|| panic!("missing import after {problem:?}"));
            draw(
                &mut app,
                vec![egui::Event::AccessKitActionRequest(ActionRequest {
                    target_tree: TreeId::ROOT,
                    target_node: import,
                    action: Action::Click,
                    data: None,
                })],
            );
            let Some(Status::Waiting(start)) = current(&ctx) else {
                panic!("expected a manual lookup");
            };
            let id = "0123456789abcdef0123456789abcdef";
            finish(&ctx, start, Some(Outcome::Imported(id.into())));
            let ready = draw(&mut app, vec![]);
            assert!(find(&ready, Role::Button, "Sign in with Spotify").is_some());
            assert!(find(&ready, Role::Link, "Get ID after saving").is_none());
            assert!(app.actions.is_empty());
            assert!(app.settings.web_client_id.is_none());
            assert!(!guided(&ctx));
            app.backend.shutdown();
        }
    }

    #[test]
    fn guided_import_starts_one_authorization_without_persisting_the_id() {
        let (ctx, mut app) = signed_out("guide");
        let id = "0123456789abcdef0123456789abcdef";
        let start = Instant::now();
        super::super::open_steps(&ctx);
        ctx.data_mut(|d| {
            d.insert_temp(guide_key(), true);
            d.insert_temp(key(), Status::Waiting(start));
        });
        let result = after_fill(
            &ctx,
            start,
            || Some(format!("https://developer.spotify.com/dashboard/{id}")),
            |_| panic!("already saved"),
        );
        finish(&ctx, start, result);
        for _ in 0..3 {
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                super::super::show(&mut app, ui, false)
            });
            output.textures_delta.clear();
        }
        assert!(
            matches!(app.actions.as_slice(), [crate::model::Action::SignIn(value)] if value == id)
        );
        assert!(app.settings.web_client_id.is_none());
        assert!(!guided(&ctx));
        app.backend.shutdown();
    }

    #[test]
    fn save_watch_stops_on_cancel_tab_change_or_foreign_url() {
        let ctx = egui::Context::default();
        for url in [
            None,
            Some("https://example.com/dashboard/create"),
            Some(super::super::CREATE_APP_URL),
        ] {
            let start = Instant::now();
            ctx.data_mut(|d| {
                d.insert_temp(guide_key(), true);
                d.insert_temp(key(), Status::Waiting(start));
            });
            let calls = std::cell::Cell::new(0);
            let result = after_fill(
                &ctx,
                start,
                || {
                    calls.set(calls.get() + 1);
                    assert_eq!(calls.get(), 1);
                    url.map(str::to_owned)
                },
                |_| reset(&ctx),
            );
            finish(&ctx, start, result);
            if url == Some(super::super::CREATE_APP_URL) {
                assert!(current(&ctx).is_none());
            } else {
                assert!(current(&ctx) == Some(Status::Done));
            }
        }
    }

    #[test]
    fn cancelling_the_guide_handles_both_orders_of_a_late_import() {
        let draft = egui::Id::unique("login-id-draft");
        let focus = egui::Id::unique("focus-login-id");
        for manual in [true, false] {
            for worker_first in [true, false] {
                let ctx = egui::Context::default();
                let start = Instant::now();
                ctx.data_mut(|d| {
                    d.insert_temp(draft, String::new());
                    d.insert_temp(guide_key(), true);
                    d.insert_temp(
                        key(),
                        Status::Saving {
                            attempt: start,
                            since: start,
                        },
                    );
                });
                let import = || finish(&ctx, start, Some(Outcome::Imported("old".into())));
                if worker_first {
                    import();
                }
                stop_guided_attempt(&ctx, manual);
                assert!(current(&ctx).is_none());
                assert_eq!(guided(&ctx), !manual);
                assert_eq!(
                    ctx.data(|d| d.get_temp::<bool>(focus)),
                    manual.then_some(true)
                );
                let value = || ctx.data(|d| d.get_temp::<String>(draft)).unwrap();
                assert!(value().is_empty());
                let next = start + Duration::from_secs(1);
                if manual {
                    ctx.data_mut(|d| d.insert_temp(draft, "typed".to_owned()));
                } else {
                    ctx.data_mut(|d| d.insert_temp(key(), Status::Waiting(next)));
                }
                if !worker_first {
                    import();
                }
                if manual {
                    assert_eq!(value(), "typed");
                    assert!(current(&ctx).is_none());
                } else {
                    assert!(current(&ctx) == Some(Status::Waiting(next)));
                    finish(&ctx, next, Some(Outcome::Imported("new".into())));
                    assert_eq!(value(), "new");
                }
            }
        }
    }

    #[test]
    fn import_is_draft_only_and_respects_cancellation_and_typing() {
        let ctx = egui::Context::default();
        let draft = egui::Id::unique("login-id-draft");
        let start = Instant::now();
        let begin = |text: &str| {
            ctx.data_mut(|d| {
                d.insert_temp(key(), Status::Waiting(start));
                d.insert_temp(draft, text.to_owned());
            })
        };
        let value = || ctx.data(|d| d.get_temp::<String>(draft)).unwrap();
        let import = || finish(&ctx, start, Some(Outcome::Imported("new".into())));
        begin("");
        reset(&ctx);
        import();
        assert_eq!(value(), "");
        begin("typed");
        import();
        assert_eq!(value(), "typed");
        begin("");
        import();
        assert_eq!(value(), "new");
        assert!(current(&ctx) == Some(Status::Imported));
    }

    #[test]
    fn import_requires_a_saved_dashboard_app() {
        let id = "0123456789abcdef0123456789abcdef";
        let url = format!("{}/{id}", super::super::DASHBOARD_URL);
        assert_eq!(saved_id(&url), Some(id));
        assert_eq!(saved_id(&format!("{url}/settings")), Some(id));
        for invalid in [
            id,
            &format!("{url}?next=x"),
            &format!("{url}#x"),
            &format!("https://example.org/dashboard/{id}"),
            super::super::DASHBOARD_URL,
        ] {
            assert_eq!(saved_id(invalid), None);
        }
    }
    #[test]
    fn delayed_redirect_confirmation_does_not_repeat_the_write() {
        let reads = std::cell::Cell::new(0);
        let writes = std::cell::Cell::new(0);
        let read = |index| {
            if index != 2 {
                return Some("preserved".to_owned());
            }
            reads.set(reads.get() + 1);
            Some(if reads.get() < 4 {
                String::new()
            } else {
                crate::auth::personal_redirect_uri()
            })
        };
        let write = |index, _: &str| {
            assert_eq!(index, 2);
            writes.set(writes.get() + 1);
            Some(())
        };
        assert_eq!(fill(|| true, read, write), Some(true));
        assert_eq!(fill(|| true, read, write), Some(false));
        assert_eq!(writes.get(), 1);
    }

    #[test]
    fn delayed_edge_readback_uses_the_remaining_attempt_time() {
        let elapsed = std::cell::Cell::new(Duration::from_secs(8));
        let confirm = |lag| {
            elapsed.set(Duration::from_secs(8));
            confirm_form(
                || elapsed.get() < LIMIT,
                |index| {
                    Some(match index {
                        2 if elapsed.get() < Duration::from_secs(8) + lag => String::new(),
                        2 => "expected".into(),
                        _ => "filled".into(),
                    })
                },
                "expected",
                |delay| elapsed.set(elapsed.get() + delay),
            )
        };
        assert_eq!(confirm(Duration::from_secs(2)), Some(()));
        assert_eq!(confirm(Duration::from_secs(8)), None);
        assert!(elapsed.get() < LIMIT + Duration::from_secs(1));
    }

    #[test]
    fn redirect_confirmation_stops_on_focus_loss_conflict_or_read_failure() {
        for value in [None, Some("other".to_owned())] {
            assert_eq!(
                confirm_form(
                    || true,
                    |_| value.clone(),
                    "expected",
                    |_| panic!("unexpected retry"),
                ),
                None
            );
        }
        let active = std::cell::Cell::new(true);
        assert_eq!(
            confirm_form(
                || active.get(),
                |_| {
                    assert!(active.get());
                    Some(String::new())
                },
                "expected",
                |_| active.set(false),
            ),
            None
        );
    }

    #[test]
    fn preserves_user_input_and_stops_on_focus_loss() {
        let data = std::cell::RefCell::new([String::from("My App"), String::new(), String::new()]);
        let read = |i: usize| Some(data.borrow()[i].clone());
        let write = |i: usize, text: &str| {
            data.borrow_mut()[i] = text.into();
            Some(())
        };
        assert!(fill(|| false, read, write).is_none());
        assert!(read(1).unwrap().is_empty());
        write(2, "https://example.org");
        assert!(fill(|| true, read, write).is_none());
        assert!(read(1).unwrap().is_empty());
        write(2, "");
        assert!(fill(|| read(1).unwrap().is_empty(), read, write).is_none());
        assert!(read(2).unwrap().is_empty());
        assert!(fill(|| true, read, write).is_some());
        assert_eq!(read(0).unwrap(), "My App");
        assert_eq!(read(2).unwrap(), crate::auth::personal_redirect_uri());
    }

    #[test]
    fn delayed_render_retries_only_until_the_first_complete_form() {
        let mut scans = 0;
        let mut pauses = Vec::new();
        let fields = wait_for_render(
            || true,
            || {
                scans += 1;
                assert!(scans <= 7);
                Ok((scans == 7).then_some("ready"))
            },
            |delay| pauses.push(delay.as_millis()),
        );
        assert_eq!(fields, Some("ready"));
        assert_eq!(pauses, [150, 300, 600, 900, 900, 900]);
    }

    #[test]
    fn cancelled_or_ambiguous_scans_never_supply_fields() {
        let active = std::cell::Cell::new(true);
        assert_eq!(
            wait_for_render(
                || active.get(),
                || {
                    active.set(false);
                    Ok(Some(1))
                },
                |_| panic!("unexpected retry")
            ),
            None
        );
        assert_eq!(
            wait_for_render::<i32>(|| true, || Err(()), |_| panic!("ambiguous form")),
            None
        );
        active.set(true);
        let mut scans = 0;
        assert_eq!(
            wait_for_render::<i32>(
                || active.get(),
                || {
                    scans += 1;
                    Ok(None)
                },
                |_| active.set(false)
            ),
            None
        );
        assert_eq!(scans, 1);
    }

    #[test]
    fn first_click_only_fills_the_direct_creation_page() {
        let form = super::super::CREATE_APP_URL;
        assert!(form_allowed(Mode::NewForm, form));
        assert!(form_allowed(Mode::NewForm, &format!("{form}/")));
        assert!(!form_allowed(Mode::Import, form));
        for url in [
            super::super::DASHBOARD_URL,
            "https://accounts.spotify.com/login",
            "https://developer.spotify.com/dashboard/0123456789abcdef0123456789abcdef",
            "https://developer.spotify.com/dashboard/create?x=1",
            "https://developer.spotify.com.example.org/dashboard/create",
        ] {
            assert!(!form_allowed(Mode::NewForm, url));
        }
    }

    #[test]
    fn only_creation_routes() {
        for path in ["", "/", "/create", "/create-app/", "/new"] {
            assert!(create_page(&format!(
                "{}{path}",
                super::super::DASHBOARD_URL
            )));
        }
        for path in [
            "/settings",
            "/create?next=x",
            "/create#test",
            "/app/create",
            "evil",
        ] {
            assert!(!create_page(&format!(
                "{}{path}",
                super::super::DASHBOARD_URL
            )));
        }
        assert!(!create_page(
            "https://developer.spotify.com.example.org/dashboard/create"
        ));
    }

    #[test]
    fn setup_controls_never_match_consent_or_submit() {
        assert!(is_api(" Web API "));
        assert!(is_add("Add"));
        assert!(is_add("Добавить"));
        for other in [
            "Save",
            "Create app",
            "I accept",
            "Web API terms",
            "Add user",
            "Web Playback SDK",
            "Сохранить",
        ] {
            assert!(!is_api(other) && !is_add(other));
        }
    }

    #[test]
    fn only_public_form_labels() {
        assert_eq!(field("App name (required)"), Some(0));
        assert_eq!(field("App description (required)"), Some(1));
        assert_eq!(field("Redirect URI (required)"), Some(2));
        assert_eq!(field("App name *"), Some(0));
        assert_eq!(field("App description"), Some(1));
        assert_eq!(field("Redirect URIs *"), Some(2));
        for other in [
            "Client Secret",
            "Client Secret (required)",
            "App name (required) copy",
            "Website (required)",
            "Account name",
            "Password",
            "Email",
            "Website",
            "Name",
        ] {
            assert_eq!(field(other), None);
        }
    }
}
