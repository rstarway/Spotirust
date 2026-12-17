//! The sign-in screen.

#[cfg(windows)]
mod autofill;
mod layout;

use egui::{Align, CornerRadius, Frame, Layout, Margin, Rect, Stroke, Vec2, pos2};

use crate::app::App;
use crate::backend::{AuthStatus, SignInProblem};
use crate::i18n::gettext;
use crate::model::Action;
use crate::settings::ProxyMode;
use crate::theme;

/// Where listeners create their own Spotify app. Shown as a link they
/// click; Spotifast never opens it by itself.
pub const DASHBOARD_URL: &str = "https://developer.spotify.com/dashboard";
#[cfg(windows)]
pub const CREATE_APP_URL: &str = "https://developer.spotify.com/dashboard/create";

/// The first screen needs only an account choice. A registered build can
/// offer its public OAuth ID, but must never override a personal ID.
fn sign_in_id<'a>(personal: Option<&'a str>, public: Option<&'a str>) -> Option<&'a str> {
    personal
        .or(public)
        .map(str::trim)
        .filter(|id| crate::auth::looks_like_client_id(id))
}

/// A copied Dashboard address is a convenience input, never a URL to open.
/// Accept only the app overview and settings pages, without query or fragment.
fn registration_input(value: &str) -> Option<&str> {
    let value = value.trim();
    if let Some(path) = value.strip_prefix("https://developer.spotify.com/dashboard/") {
        let path = path.strip_suffix('/').unwrap_or(path);
        let id = path.strip_suffix("/settings").unwrap_or(path);
        return (id.len() == 32 && crate::auth::looks_like_client_id(id)).then_some(id);
    }
    sign_in_id(Some(value), None)
}

fn available_id(app: &App) -> Option<&str> {
    sign_in_id(
        app.retry_client_id
            .as_deref()
            .or(app.settings.web_client_id.as_deref()),
        option_env!("SPOTIRUST_CLIENT_ID"),
    )
}

fn requires_setup(app: &App) -> bool {
    match app.auth {
        AuthStatus::Refused(SignInProblem::AccountNotAllowed | SignInProblem::Browser(_)) => {
            available_id(app).is_none()
        }
        AuthStatus::Refused(problem) if problem != SignInProblem::Expired => true,
        _ => app.settings.web_client_id.is_some() && available_id(app).is_none(),
    }
}

fn show_steps(app: &App, ctx: &egui::Context) -> bool {
    requires_setup(app)
        || ctx
            .data(|d| d.get_temp::<bool>(egui::Id::unique(STEPS_OPEN)))
            .unwrap_or(false)
}

fn start_registration(ctx: &egui::Context) {
    ctx.copy_text(crate::auth::personal_redirect_uri());
    ctx.open_url(egui::OpenUrl::new_tab(DASHBOARD_URL));
}

fn request_id_paste(ctx: &egui::Context) {
    // Only on explicit user action. Never poll the clipboard.
    ctx.data_mut(|d| {
        d.insert_temp(
            egui::Id::unique("login-paste-request"),
            std::time::Instant::now(),
        )
    });
    ctx.send_viewport_cmd(egui::ViewportCommand::RequestPaste);
}

fn open_steps(ctx: &egui::Context) {
    ctx.data_mut(|data| {
        data.insert_temp(egui::Id::unique(STEPS_OPEN), true);
        data.insert_temp(egui::Id::unique("focus-login-id"), true);
        // Explicitly choosing another registration starts an empty draft.
        // Back still restores the last verified registration.
        data.insert_temp(egui::Id::unique("login-id-draft"), String::new());
        data.remove::<bool>(egui::Id::unique("login-id-draft").with("invalid-paste"));
    });
    ctx.request_repaint();
}

fn close_steps(ctx: &egui::Context) {
    #[cfg(windows)]
    autofill::end_setup(ctx);
    ctx.data_mut(|d| {
        let draft = egui::Id::unique("login-id-draft");
        d.remove::<bool>(egui::Id::unique(STEPS_OPEN));
        d.remove::<String>(draft);
        d.remove::<bool>(draft.with("invalid-paste"));
        d.remove::<bool>(egui::Id::unique("focus-login-id"));
        d.remove::<std::time::Instant>(egui::Id::unique("login-paste-request"));
    });
    ctx.request_repaint();
}

const STEPS_OPEN: &str = "login-steps-open";

fn escape_pressed(ctx: &egui::Context) -> bool {
    ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
}

pub fn show(app: &mut App, ui: &mut egui::Ui, connecting: bool) {
    if !matches!(app.auth, AuthStatus::WaitingForBrowser { .. }) {
        ui.ctx().data_mut(|data| data.remove::<bool>(help_id()));
    }
    #[cfg(windows)]
    if connecting || matches!(app.auth, AuthStatus::WaitingForBrowser { .. }) {
        autofill::reset(ui.ctx());
    }
    let soloist = app.is_connected() && app.soloist_waiting();
    let palette = app.palette;
    let ctx = ui.ctx().clone();
    egui::CentralPanel::default()
        .frame(Frame::new().fill(palette.window))
        .show(ui, |ui| {
            let rect = ui.max_rect();
            // The native double-click action belongs to the top bar, not the empty login background.
            let drag_rect = if cfg!(target_os = "macos") {
                Rect::from_min_size(
                    rect.min,
                    Vec2::new(
                        rect.width(),
                        theme::TOP_BAR_HEIGHT + theme::titlebar_inset(ui.ctx()),
                    ),
                )
            } else {
                rect
            };
            fastframe_titlebar::drag(ui, drag_rect);
            let top = super::blend(palette.window, palette.accent, 0.10);
            super::widgets::paint_vertical_gradient(ui, rect, top, palette.window);

            // Clean Spotify-style startup splash while connecting / loading session.
            if connecting && !matches!(app.auth, AuthStatus::WaitingForBrowser { .. }) {
                let message = if soloist {
                    app.soloist_wait_message()
                } else {
                    gettext(app.locale, "Connecting to Spotify…")
                };
                startup_splash(ui, &palette, &message, app.budget);
                return;
            }

            let waiting = connecting || matches!(app.auth, AuthStatus::WaitingForBrowser { .. });
            let proxy_id = egui::Id::unique("login-proxy-open");
            let mut proxy_open = !soloist
                && ui
                    .ctx()
                    .data(|data| data.get_temp::<bool>(proxy_id))
                    .unwrap_or(false);
            // Escape belongs to the active helper first. Otherwise go back before
            // the editor can submit a delayed paste, and draw the new card immediately.
            if !waiting && (proxy_open || show_steps(app, &ctx)) && escape_pressed(&ctx) {
                #[cfg(windows)]
                let cancelled = autofill::cancel_active(&ctx);
                #[cfg(not(windows))]
                let cancelled = false;
                if !cancelled && proxy_open {
                    proxy_open = false;
                    ctx.data_mut(|d| d.remove::<bool>(proxy_id));
                } else if !cancelled && !requires_setup(app) {
                    close_steps(&ctx);
                }
            }
            let steps = !waiting && show_steps(app, &ctx);
            #[cfg(windows)]
            let guided = steps && autofill::guided(&ctx);
            #[cfg(not(windows))]
            let guided = false;
            #[cfg(windows)]
            if !steps && !waiting {
                autofill::reset(&ctx);
            }
            let steps = steps && !guided;
            let card_height: f32 = if !proxy_open {
                400.0
            } else if app.settings.proxy_mode.is_manual() {
                720.0
            } else {
                500.0
            };
            // The card keeps its place, and grows down to fit what it holds
            // when that is taller, such as while waiting for the browser
            // (#782). It only scrolls when the window is too short for it.
            let mode = (steps, guided, waiting);
            let content_id = egui::Id::unique("login-card-content").with((mode, proxy_open));
            let content = ui.ctx().data(|data| data.get_temp::<f32>(content_id));
            let card = layout::Card::new(rect, steps, card_height, content);
            let mut card_ui = ui.new_child(
                egui::UiBuilder::new()
                    .max_rect(card.rect)
                    .layout(Layout::top_down(Align::Center)),
            );
            Frame::new()
                .fill(palette.panel)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(theme::RADIUS + 8))
                .inner_margin(card.padding)
                .shadow(egui::epaint::Shadow {
                    offset: [0, 16],
                    blur: 48,
                    spread: 0,
                    color: palette.shadow,
                })
                .show(&mut card_ui, |ui| {
                    let scroll = egui::ScrollArea::vertical()
                        .id_salt(("login-card-scroll", mode, card.columns))
                        .max_height(card.content.y)
                        .auto_shrink([false, true])
                        .show(ui, |ui| {
                            ui.set_width(card.content.x);
                            if card.columns {
                                ui.horizontal_top(|ui| {
                                    ui.spacing_mut().item_spacing.x = 0.0;
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(card.column, 0.0),
                                        Layout::top_down(Align::Center),
                                        |ui| sign_in_column(app, ui, true),
                                    );
                                    ui.add_space(layout::GUTTER);
                                    ui.allocate_ui_with_layout(
                                        Vec2::new(card.column, 0.0),
                                        Layout::top_down(Align::Min),
                                        |ui| setup_steps(app, ui, card.column),
                                    );
                                });
                            } else {
                                sign_in_column(app, ui, steps);
                                if steps {
                                    ui.separator();
                                    ui.vertical(|ui| setup_steps(app, ui, card.column));
                                }
                            }
                        });
                    let measured = scroll.content_size.y;
                    if content != Some(measured) {
                        ui.ctx()
                            .data_mut(|data| data.insert_temp(content_id, measured));
                        ui.ctx().request_repaint();
                    }
                });
            ui.painter().text(
                pos2(rect.center().x, card.footer_y),
                egui::Align2::CENTER_BOTTOM,
                // Translators: {version} is the app's version number, such as 1.2.0.
                gettext(
                    app.locale,
                    "Spotifast {version} • not affiliated with Spotify",
                )
                .replace("{version}", env!("CARGO_PKG_VERSION")),
                theme::regular(12.0),
                palette.secondary,
            );
        });
}

/// What Spotify's refusal means, and what to do about it.
fn problem_text(locale: crate::i18n::Locale, problem: SignInProblem) -> String {
    match problem {
        SignInProblem::Browser(reason) => {
            use crate::auth::BrowserInterruption::*;
            let ru = locale.tag().starts_with("ru");
            match (reason, ru) {
                (Declined, true) => "Доступ не предоставлен. Вход можно повторить, когда будешь готов.",
                (Declined, false) => "Access wasn’t granted. You can try again when you’re ready.",
                (TimedOut, true) => "Время ожидания истекло. Закрой старую вкладку Spotify и повтори вход.",
                (TimedOut, false) => "Sign-in timed out. Close the old Spotify tab and try again.",
                (Unavailable, true) => "Spotify не завершил вход. Попробуй ещё раз чуть позже.",
                (Unavailable, false) => "Spotify couldn’t finish signing you in. Try again in a moment.",
            }.into()
        }
        SignInProblem::MalformedClientId => gettext(
            locale,
            "That doesn't look like a Client ID. It is 32 letters and digits, shown on Spotify's page for your registration.",
        ),
        SignInProblem::UnknownClient => gettext(
            locale,
            "Spotify doesn't know this Client ID. Copy it again from Spotify's developer dashboard.",
        ),
        SignInProblem::AccountNotAllowed => gettext(
            locale,
            "Spotify didn't let this account use this Client ID. Sign in with the Spotify account that registered it, which needs Premium.",
        ),
        SignInProblem::SharedRetired => gettext(
            locale,
            "Spotify no longer accepts the shared sign-in Spotifast used before. Register Spotifast to keep listening.",
        ),
        SignInProblem::Expired => {
            gettext(locale, "Your Spotify sign-in expired. Please sign in again.")
        }
    }
    .into_owned()
}

fn wrapped(ui: &mut egui::Ui, text: impl Into<String>, font: egui::FontId, color: egui::Color32) {
    ui.add(egui::Label::new(egui::RichText::new(text.into()).font(font).color(color)).wrap());
}

fn help_id() -> egui::Id {
    egui::Id::unique("login-redirect-help")
}

// Only render a known type. Never include a share code, search term or ID.
fn link_heading(locale: crate::i18n::Locale, uri: &str) -> std::borrow::Cow<'static, str> {
    use crate::i18n::Locale;
    let kind = uri
        .strip_prefix("spotify:")
        .and_then(|s| s.split_once(':'))
        .map(|(kind, _)| kind);
    let labels = match kind {
        Some("playlist") => (
            "Войди, чтобы открыть плейлист",
            "Sign in to open this playlist",
        ),
        Some("track") => ("Войди, чтобы открыть трек", "Sign in to open this track"),
        Some("album") => ("Войди, чтобы открыть альбом", "Sign in to open this album"),
        Some("artist") => (
            "Войди, чтобы открыть страницу исполнителя",
            "Sign in to view this artist",
        ),
        Some("show") => (
            "Войди, чтобы открыть подкаст",
            "Sign in to open this podcast",
        ),
        Some("episode") => (
            "Войди, чтобы открыть выпуск",
            "Sign in to open this episode",
        ),
        Some("collection") if uri == "spotify:collection:tracks" => (
            "Войди, чтобы открыть любимые треки",
            "Sign in to open Liked Songs",
        ),
        _ => return gettext(locale, "Sign in to open this link"),
    };
    match locale {
        Locale::Russian => labels.0.into(),
        Locale::English => labels.1.into(),
        _ => gettext(locale, "Sign in to open this link"),
    }
}

/// The logo, account choice and primary action. Manual setup can also show the ID field.
fn sign_in_column(app: &mut App, ui: &mut egui::Ui, steps: bool) {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    ui.set_width(ui.available_width());
    let short = ctx.content_rect().height() < 400.0;
    ui.spacing_mut().item_spacing.y = if short {
        4.0
    } else if steps {
        5.0
    } else {
        8.0
    };
    // At high zoom the branding alone can fill the scroll viewport.
    // The version line still names the app in the compact layout.
    if !short {
        let logo_size = if steps { 56.0 } else { 72.0 };
        let (logo, _) = ui.allocate_exact_size(Vec2::splat(logo_size), egui::Sense::hover());
        theme::logo(ui, logo.center(), logo_size);
        ui.add_space(6.0);
        theme::text(
            ui,
            "Spotirust",
            theme::bold(if steps { 26.0 } else { 30.0 }),
            palette.text,
        );
    }
    #[cfg(windows)]
    if !steps
        && show_steps(app, &ctx)
        && autofill::guided(&ctx)
        && !matches!(app.auth, AuthStatus::WaitingForBrowser { .. })
    {
        autofill::guide(ui, app, short);
        return;
    }
    let pending = app
        .pending_spotify_link()
        .filter(|_| !steps && app.user.is_none())
        .map(|uri| link_heading(locale, uri));
    let intro = !short && !steps && matches!(app.auth, AuthStatus::SignedOut);
    if intro && let Some(title) = &pending {
        wrapped(ui, title.as_ref(), theme::bold(18.0), palette.text);
        wrapped(
            ui,
            gettext(
                locale,
                "Opening the link won’t start playback or switch devices.",
            ),
            theme::regular(14.0),
            palette.secondary,
        );
    } else if intro {
        wrapped(
            ui,
            gettext(locale, "Switching from Spotify?"),
            theme::bold(18.0),
            palette.text,
        );
        wrapped(
            ui,
            gettext(
                locale,
                "Sign in with the same account. Your playlists, liked songs, albums and artists will appear automatically.",
            ),
            theme::regular(14.0),
            palette.secondary,
        );
    }
    if !short {
        ui.add_space(if steps { 8.0 } else { 10.0 });
    }
    match &app.auth {
        AuthStatus::WaitingForBrowser { url } => {
            let url = url.clone();
            let animate =
                app.budget == crate::power::Budget::Normal && !crate::motion::reduced(&ctx);
            if animate && !short {
                theme::spinner(ui, 18.0, palette.accent);
            }
            wrapped(
                ui,
                gettext(locale, "Waiting for Spotify in your browser…"),
                theme::medium(14.0),
                palette.text,
            );
            ui.add_space(6.0);
            if theme::link(
                ui,
                gettext(locale, "Didn't open? Open the sign-in page again"),
                theme::regular(13.0),
                palette.secondary,
            )
            .clicked()
            {
                ctx.open_url(egui::OpenUrl::new_tab(url));
            }
            ui.add_space(2.0);
            if theme::pill_button(ui, &palette, &gettext(locale, "Cancel"), false).clicked()
                || escape_pressed(&ctx)
            {
                app.actions.push(Action::CancelSignIn);
            }
            ui.add_space(6.0);
            let mut help = ctx.data(|d| d.get_temp::<bool>(help_id())).unwrap_or(false);
            let labels = match locale {
                crate::i18n::Locale::Russian => Some(("Не получается войти?", "Скрыть подсказку")),
                crate::i18n::Locale::English => Some(("Trouble signing in?", "Hide help")),
                _ => None,
            };
            if let Some((show, hide)) = labels
                && theme::link(
                    ui,
                    if help { hide } else { show },
                    theme::regular(13.0),
                    palette.secondary,
                )
                .clicked()
            {
                help = !help;
                ctx.data_mut(|d| d.insert_temp(help_id(), help));
            }
            if help {
                let info = if locale == crate::i18n::Locale::Russian {
                    "Если Spotify пишет «Invalid redirect URI», добавь этот адрес в Redirect URIs, сохрани изменения и повтори вход."
                } else {
                    "If Spotify shows “Invalid redirect URI”, add this address to Redirect URIs, save and try signing in again."
                };
                wrapped(ui, info, theme::regular(12.5), palette.secondary);
                redirect_uri_row(app, ui);
            } else if labels.is_none() {
                let message = gettext(
                    locale,
                    "If Spotify says “Invalid redirect URI”, add {uri} to your registration exactly, save, and sign in again.",
                ).replace("{uri}", &crate::auth::personal_redirect_uri());
                wrapped(ui, message, theme::regular(12.5), palette.secondary);
            }
        }
        status => {
            let problem = match status {
                AuthStatus::Failed(message) => Some(message.clone()),
                AuthStatus::Refused(problem) => Some(problem_text(locale, *problem)),
                _ => None,
            };
            if let Some(problem) = problem {
                let color = if matches!(
                    status,
                    AuthStatus::Refused(SignInProblem::Browser(
                        crate::auth::BrowserInterruption::Declined
                    ))
                ) {
                    palette.secondary
                } else {
                    palette.danger
                };
                wrapped(ui, problem, theme::regular(13.0), color);
                ui.add_space(4.0);
            }
            let (id, enter) = if steps {
                wrapped(
                    ui,
                    if short {
                        if locale.tag().starts_with("ru") {
                            "Вставь адрес приложения или Client ID. Client Secret не нужен."
                        } else {
                            "Paste the app URL or Client ID. Never paste Client Secret."
                        }
                    } else if !cfg!(windows) {
                        if locale.tag().starts_with("ru") {
                            "После сохранения скопируй адрес приложения или Client ID. Client Secret не нужен."
                        } else {
                            "After saving, copy the app’s Dashboard URL or Client ID. Never copy Client Secret."
                        }
                    } else if locale.tag().starts_with("ru") {
                        "После Save получи ID через помощник или вставь адрес приложения. Client Secret не нужен."
                    } else {
                        "After saving, use the Windows helper or paste the app’s Dashboard URL. Never copy Client Secret."
                    },
                    theme::regular(13.0),
                    palette.secondary,
                );
                client_id_field(app, ui)
            } else {
                (available_id(app).map(str::to_owned), false)
            };
            let retry = !steps && app.retry_client_id.is_some() && id.is_some();
            let needs_setup = !steps && id.is_none();
            let paste_and_sign_in = steps && id.is_none();
            if needs_setup {
                wrapped(
                    ui,
                    if cfg!(windows) && locale.tag().starts_with("ru") {
                        "Нужен Premium. Заполним форму в Chrome или Edge и подождём до 90 секунд. Проверь условия и нажми Save, если согласен."
                    } else if cfg!(windows) {
                        "Premium required. We’ll fill the form in Chrome or Edge and wait up to 90 seconds. Review the terms and select Save if you agree."
                    } else if locale.tag().starts_with("ru") {
                        "Нужен Premium. Скопируем адрес возврата и откроем Spotify. Следуй инструкции в приложении."
                    } else {
                        "Premium required. We’ll copy the redirect URI and open Spotify. Follow the setup steps in the app."
                    },
                    theme::regular(12.5),
                    palette.secondary,
                );
            }
            if !short {
                ui.add_space(4.0);
            }
            let label = if retry {
                if locale.tag().starts_with("ru") {
                    "Продолжить вход".into()
                } else {
                    "Resume sign-in".into()
                }
            } else if needs_setup && cfg!(windows) {
                if locale.tag().starts_with("ru") {
                    "Подключить Spotify".into()
                } else {
                    "Connect Spotify".into()
                }
            } else if needs_setup {
                gettext(locale, "Copy URI and open Spotify")
            } else if paste_and_sign_in {
                if locale.tag().starts_with("ru") {
                    "Вставить и войти".into()
                } else {
                    gettext(locale, "Paste Client ID and sign in")
                }
            } else {
                gettext(locale, "Sign in with Spotify")
            };
            let clicked = big_button(ui, app, &label);
            if paste_and_sign_in && clicked {
                request_id_paste(&ctx);
            } else if needs_setup && clicked {
                #[cfg(windows)]
                autofill::begin(&ctx);
                #[cfg(not(windows))]
                {
                    open_steps(&ctx);
                    start_registration(&ctx);
                }
            } else if (clicked || enter)
                && let Some(id) = id
            {
                app.actions.push(Action::SignIn(id));
                close_steps(&ctx);
            }
            if retry {
                let ru = locale.tag().starts_with("ru");
                wrapped(
                    ui,
                    if matches!(
                        status,
                        AuthStatus::Refused(SignInProblem::AccountNotAllowed)
                    ) {
                        if ru {
                            "Сначала смени аккаунт на сайте Spotify. Заполнять форму заново не нужно."
                        } else {
                            "Switch accounts on the Spotify website first. You can reuse the same registration."
                        }
                    } else if ru {
                        "Повторно заполнять форму не нужно. Подтверди доступ в браузере."
                    } else {
                        "Continue in your browser with the same registration. You don’t need to create another app."
                    },
                    theme::regular(12.5),
                    palette.secondary,
                );
                let reset = if ru {
                    "Начать заново"
                } else {
                    "Start over"
                };
                if theme::link(ui, reset, theme::regular(13.0), palette.secondary).clicked() {
                    app.actions.push(Action::ForgetSignInAttempt);
                }
            } else if !steps {
                let secondary = if needs_setup {
                    gettext(locale, "Paste Client ID and sign in")
                } else {
                    wrapped(
                        ui,
                        gettext(
                            locale,
                            "You sign in on Spotify’s website. The Spotify app stays installed.",
                        ),
                        theme::regular(12.5),
                        palette.secondary,
                    );
                    gettext(locale, "Use a different Client ID")
                };
                if theme::link(ui, secondary, theme::regular(13.0), palette.secondary).clicked() {
                    open_steps(&ctx);
                    if needs_setup {
                        request_id_paste(&ctx);
                    }
                }
            } else if !requires_setup(app)
                && theme::link(
                    ui,
                    gettext(locale, "Back"),
                    theme::regular(13.0),
                    palette.secondary,
                )
                .clicked()
            {
                close_steps(&ctx);
            }
        }
    }
    // Waiting for Soloist is brief, and the app opens by itself if it isn't.
    if app.is_connected() && app.soloist_waiting() {
        return;
    }
    // Keep the main action visible at high zoom. Never display raw share
    // codes, search terms or account identifiers on a signed-out screen.
    if let Some(title) = pending {
        if !intro {
            wrapped(ui, title, theme::medium(14.0), palette.text);
        }
        if theme::link(
            ui,
            gettext(locale, "Ignore link"),
            theme::regular(13.0),
            palette.secondary,
        )
        .clicked()
            && let Some(uri) = app.pending_spotify_link()
        {
            app.actions.push(Action::DismissLoginLink(uri.to_owned()));
        }
    }
    let proxy_id = egui::Id::unique("login-proxy-open");
    let mut proxy_open = ui
        .data(|data| data.get_temp::<bool>(proxy_id))
        .unwrap_or(false);
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.with_layout(Layout::top_down(Align::Center), |ui| {
            if theme::link(
                ui,
                gettext(locale, "Proxy Settings"),
                theme::regular(13.0),
                palette.secondary,
            )
            .clicked()
            {
                proxy_open = !proxy_open;
            }
        });
    });
    ui.add_space(4.0);
    if proxy_open {
        proxy_fields(ui, app);
    }
    ui.data_mut(|data| data.insert_temp(proxy_id, proxy_open));
}

/// Only consume the explicit paste button's next response. Manual paste
/// stays in the text editor and waits for Enter or a click.
fn requested_paste(ui: &mut egui::Ui) -> Option<String> {
    let request = egui::Id::unique("login-paste-request");
    let started = ui.data(|d| d.get_temp::<std::time::Instant>(request))?;
    let cancelled = started.elapsed() > std::time::Duration::from_secs(1)
        || ui.input(|i| {
            !i.focused
                || i.pointer.any_pressed()
                || i.events.iter().any(|e| {
                    matches!(
                        e,
                        egui::Event::Key { pressed: true, .. } | egui::Event::Text(_)
                    )
                })
        });
    if cancelled {
        ui.data_mut(|d| d.remove::<std::time::Instant>(request));
        return None;
    }
    let text = ui.input_mut(|i| {
        let pos = i
            .events
            .iter()
            .position(|event| matches!(event, egui::Event::Paste(_)))?;
        match i.events.remove(pos) {
            egui::Event::Paste(value) => Some(value),
            _ => None,
        }
    })?;
    ui.data_mut(|d| d.remove::<std::time::Instant>(request));
    Some(text)
}

/// Keep partial input out of settings. A paste alone must never open OAuth.
fn client_id_field(app: &App, ui: &mut egui::Ui) -> (Option<String>, bool) {
    let palette = app.palette;
    let locale = app.locale;
    let draft = egui::Id::unique("login-id-draft");
    let invalid = draft.with("invalid-paste");
    if let Some(text) = requested_paste(ui) {
        if let Some(id) = registration_input(&text) {
            ui.data_mut(|d| d.remove::<bool>(invalid));
            return (Some(id.to_owned()), true);
        }
        ui.data_mut(|d| d.insert_temp(invalid, true));
    }
    let mut client_id = ui
        .data(|d| d.get_temp::<String>(draft))
        .or_else(|| app.settings.web_client_id.clone())
        .unwrap_or_default();
    let response = Frame::new()
        .fill(palette.surface)
        .corner_radius(CornerRadius::same(8))
        .inner_margin(Margin::symmetric(12, 9))
        .show(ui, |ui| {
            super::widgets::text_edit(
                ui,
                locale,
                egui::TextEdit::singleline(&mut client_id)
                    .id(egui::Id::unique("login-client-id"))
                    .char_limit(128)
                    .hint_text(egui::RichText::new(gettext(locale, "Client ID")).color(palette.dim))
                    .font(theme::regular(14.0))
                    .frame(egui::Frame::NONE)
                    .desired_width(ui.available_width()),
            )
        })
        .inner;
    if ui
        .data_mut(|d| d.remove_temp::<bool>(egui::Id::unique("focus-login-id")))
        .is_some()
    {
        response.request_focus();
    }
    if response.changed() {
        #[cfg(windows)]
        autofill::reset(ui.ctx());
        ui.data_mut(|d| {
            d.remove::<bool>(invalid);
            d.insert_temp(draft, client_id.clone());
        });
    }
    let typed = client_id.trim();
    if ui.data(|d| d.get_temp::<bool>(invalid)).unwrap_or(false)
        || (!typed.is_empty() && registration_input(typed).is_none())
    {
        wrapped(
            ui,
            gettext(
                locale,
                "A Client ID is 32 letters and digits. Copy it from Spotify's developer dashboard.",
            ),
            theme::regular(12.0),
            palette.danger,
        );
    }
    let enter = response.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter));
    (registration_input(typed).map(str::to_owned), enter)
}

/// One numbered step of a setup.
pub(super) fn step(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    number: usize,
    text: &str,
    extra: impl FnOnce(&mut egui::Ui),
) {
    ui.horizontal_top(|ui| {
        ui.spacing_mut().item_spacing.x = 10.0;
        let (badge, _) = ui.allocate_exact_size(Vec2::splat(22.0), egui::Sense::hover());
        ui.painter().circle_filled(
            badge.center(),
            11.0,
            super::blend(palette.panel, palette.accent, 0.18),
        );
        ui.painter().text(
            badge.center(),
            egui::Align2::CENTER_CENTER,
            number.to_string(),
            theme::bold(12.0),
            palette.accent,
        );
        ui.vertical(|ui| {
            ui.spacing_mut().item_spacing.y = ui.spacing().item_spacing.y.min(6.0);
            ui.add_space(2.0);
            wrapped(ui, text, theme::regular(13.5), palette.text);
            extra(ui);
        });
    });
    ui.add_space(4.0);
}

/// How to create the app Spotifast signs in with, the same steps the
/// guide gives (make-it-even-faster.md, Make a Spotify app).
fn setup_steps(app: &mut App, ui: &mut egui::Ui, width: f32) {
    let palette = app.palette;
    let locale = app.locale;
    let ctx = ui.ctx().clone();
    ui.set_width(width);
    ui.spacing_mut().item_spacing.y = if ui.ctx().content_rect().height() < 600.0 {
        3.0
    } else {
        6.0
    };
    ui.add_space(4.0);
    let ru = locale.tag().starts_with("ru");
    let title = if ru {
        "Подключение аккаунта"
    } else {
        "Connect your account"
    };
    theme::text(ui, title, theme::bold(18.0), palette.text);
    ui.add_space(6.0);
    step(
        ui,
        &palette,
        1,
        &gettext(
            locale,
            "Open Spotify’s dashboard. We’ll copy your redirect URI.",
        ),
        |ui| {
            ui.add_space(4.0);
            let label = gettext(locale, "Copy URI and open Spotify");
            if big_button_painted(ui, app, &label, false)
                .on_hover_text(DASHBOARD_URL)
                .clicked()
            {
                start_registration(&ctx);
            }
        },
    );
    step(
        ui,
        &palette,
        2,
        if ru {
            "Нажми Create app. Укажи название и описание для своего плеера."
        } else {
            "Choose Create app. Enter a name and description for your player."
        },
        |ui| {
            #[cfg(windows)]
            autofill::show(ui, &palette, ru);
            #[cfg(not(windows))]
            let _ = ui;
        },
    );
    step(
        ui,
        &palette,
        3,
        if ru {
            "В Redirect URIs добавь этот адрес"
        } else {
            "Add this address under Redirect URIs"
        },
        |ui| redirect_uri_row(app, ui),
    );
    step(
        ui,
        &palette,
        4,
        if ru {
            "Выбери Web API, если есть выбор. Проверь условия Spotify и нажми Save."
        } else {
            "Select Web API if offered. Review Spotify’s terms and choose Save."
        },
        |_| {},
    );
}

/// The redirect URI to paste, with a button that copies it.
fn redirect_uri_row(app: &App, ui: &mut egui::Ui) {
    let uri = crate::auth::personal_redirect_uri();
    crate::ui::widgets::copyable_text(
        ui,
        &app.palette,
        app.locale,
        egui::Id::unique("login-redirect-copied"),
        &uri,
        12.5,
        crate::ui::widgets::CopyFit::Wrap,
    );
}

fn proxy_fields(ui: &mut egui::Ui, app: &mut App) {
    let palette = app.palette;
    let mut changed = false;
    let mut apply = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let row_width: f32 = ProxyMode::ALL
            .iter()
            .map(|choice| {
                let galley = ui.painter().layout_no_wrap(
                    choice.label(app.locale).into_owned(),
                    theme::medium(13.0),
                    palette.text,
                );
                galley.size().x + 24.0
            })
            .sum::<f32>()
            + 6.0 * (ProxyMode::ALL.len() - 1) as f32;
        ui.add_space((ui.available_width() - row_width).max(0.0) / 2.0);
        for choice in ProxyMode::ALL {
            if theme::soft_button(
                ui,
                &palette,
                None,
                &choice.label(app.locale),
                app.settings.proxy_mode == choice,
            )
            .clicked()
                && app.settings.proxy_mode != choice
            {
                app.settings.proxy_mode = choice;
                changed = true;
                apply = !choice.is_manual();
            }
        }
    });
    if app.settings.proxy_mode.is_manual() {
        ui.add_space(10.0);
        if super::widgets::proxy_manual_form(
            ui,
            &palette,
            app.locale,
            &mut app.settings.proxy_host,
            &mut app.settings.proxy_port,
            &mut app.settings.proxy_username,
            &mut app.settings.proxy_password,
        ) {
            changed = true;
        }
        ui.add_space(6.0);
        super::widgets::proxy_scope_note(ui, &palette, app.locale, app.settings.proxy_mode);
        ui.add_space(8.0);
        ui.horizontal(|ui| {
            if theme::pill_button(ui, &palette, &gettext(app.locale, "Apply settings"), true)
                .clicked()
            {
                apply = true;
            }
        });
    }
    if changed {
        app.actions.push(Action::ProxyEdited);
        app.mark_settings_dirty();
    }
    if apply {
        app.actions.push(Action::ApplyProxy);
    }
}

pub(super) fn big_button(ui: &mut egui::Ui, app: &App, label: &str) -> bool {
    big_button_painted(ui, app, label, false).clicked()
}

/// `big_button` whose label stays readable while it is disabled.
pub(super) fn step_button(ui: &mut egui::Ui, app: &App, label: &str) -> bool {
    big_button_painted(ui, app, label, true).clicked()
}

fn big_button_painted(ui: &mut egui::Ui, app: &App, label: &str, readable: bool) -> egui::Response {
    let palette = app.palette;
    let muted = readable && !ui.is_enabled();
    let color = if muted {
        palette.secondary
    } else {
        palette.on_accent
    };
    let width = ui.available_width().min(300.0);
    let galley = crate::bidi::layout(
        ui.painter(),
        label,
        theme::bold(15.0),
        color,
        (width - 24.0).max(0.0),
        usize::MAX,
        None,
    );
    let size = Vec2::new(width, (galley.size().y + 16.0).max(46.0));
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label));
    let fill = if muted {
        palette.surface_active
    } else if !ui.is_enabled() {
        palette.accent.gamma_multiply(0.45)
    } else if response.hovered() {
        palette.accent_hover
    } else {
        palette.accent
    };
    ui.painter().rect_filled(rect, 23.0, fill);
    ui.painter().galley(
        rect.center() - galley.rect.center().to_vec2(),
        galley,
        color,
    );
    theme::focus_ring(ui, &response);
    response
}

/// Keep the current connection stage visible below the animated dots.
fn startup_splash(
    ui: &mut egui::Ui,
    palette: &theme::Palette,
    message: &str,
    budget: crate::power::Budget,
) {
    let rect = ui.max_rect();
    let center = rect.center();
    let ctx = ui.ctx();
    let interval = layout::splash_interval(budget, crate::motion::reduced(ctx));
    let t = if let Some(interval) = interval {
        ctx.request_repaint_after(interval);
        ctx.input(|i| i.time)
    } else {
        0.0
    };

    // Subtle breathing glow behind the logo.
    let breathe = ((t * 2.2).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
    let splash = layout::Splash::new(rect);
    let logo_center = pos2(center.x, splash.logo_y);
    ui.painter().circle_filled(
        logo_center,
        splash.glow_radius - (1.0 - breathe) * 6.0,
        palette.accent.gamma_multiply(0.10 + breathe * 0.06),
    );

    theme::logo(ui, logo_center, splash.diameter);

    // "Spotirust" display title.
    ui.painter().text(
        pos2(center.x, splash.title_y),
        egui::Align2::CENTER_CENTER,
        "Spotirust",
        theme::bold(26.0),
        palette.text,
    );

    let status = crate::bidi::layout(
        ui.painter(),
        message,
        theme::medium(14.0),
        palette.secondary,
        (rect.width() - 32.0).max(0.0),
        1,
        Some(crate::bidi::ELLIPSIS),
    );
    let bounds = Rect::from_center_size(pos2(center.x, splash.status_y), status.size());
    ui.put(bounds, egui::Label::new(status).selectable(false));
    for i in 0..3 {
        let phase = (t * 4.2 - i as f64 * 0.55).sin() as f32 * 0.5 + 0.5;
        let radius = 3.5 + phase * 2.0;
        let alpha = (95.0 + phase * 160.0) as u8;
        let x = center.x + (i as f32 - 1.0) * 16.0;
        ui.painter().circle_filled(
            pos2(x, splash.dots_y),
            radius,
            egui::Color32::from_rgba_unmultiplied(
                palette.accent.r(),
                palette.accent.g(),
                palette.accent.b(),
                alpha,
            ),
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{app::AppOptions, backend::Waker, paths::AppDirs, settings::Settings};

    #[test]
    fn pending_heading_shows_only_the_destination_kind() {
        use crate::i18n::Locale;
        for locale in [Locale::English, Locale::Russian] {
            let generic = gettext(locale, "Sign in to open this link");
            for kind in ["track", "album", "artist", "playlist", "episode", "show"] {
                let heading = link_heading(locale, &format!("spotify:{kind}:PrivateCode"));
                assert_ne!(heading, generic);
                assert!(!heading.contains("PrivateCode"));
            }
            assert_ne!(link_heading(locale, "spotify:collection:tracks"), generic);
            for uri in ["spotify:search:PrivateTerm", "https://spoti.fi/PrivateCode"] {
                assert_eq!(link_heading(locale, uri), generic);
            }
        }
    }

    #[test]
    fn registration_accepts_only_an_id_or_an_exact_dashboard_address() {
        let id = "0123456789abcdef0123456789abcdef";
        assert_eq!(registration_input(id), Some(id));
        for suffix in ["", "/", "/settings", "/settings/"] {
            assert_eq!(
                registration_input(&format!("{DASHBOARD_URL}/{id}{suffix}")),
                Some(id)
            );
        }
        for value in [
            format!("{DASHBOARD_URL}/{id}?token=ignored"),
            format!("{DASHBOARD_URL}/{id}#fragment"),
            format!("{DASHBOARD_URL}/{id}/users"),
            format!("{DASHBOARD_URL}/ {id}/"),
            format!("https://developer.spotify.com.example.org/dashboard/{id}"),
            format!("http://developer.spotify.com/dashboard/{id}"),
            format!("https://accounts.spotify.com/authorize?client_id={id}"),
            format!("Client Secret: {id}"),
        ] {
            assert_eq!(registration_input(&value), None);
        }
    }

    #[test]
    fn login_prefers_personal_registration_and_never_substitutes_a_malformed_one() {
        let personal = "0123456789abcdef0123456789abcdef";
        let public = "fedcba9876543210fedcba9876543210";
        assert_eq!(sign_in_id(Some(personal), Some(public)), Some(personal));
        assert_eq!(sign_in_id(Some("invalid"), Some(public)), None);
        assert_eq!(sign_in_id(None, Some(public)), Some(public));
        assert_eq!(sign_in_id(None, Some("bad")), None);
        assert_eq!(sign_in_id(None, None), None);
    }

    #[test]
    fn expanded_proxy_settings_remain_reachable_in_a_short_window() {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let root = std::env::temp_dir().join(format!(
            "spotifast-proxy-short-login-{}",
            std::process::id()
        ));
        let mut app = App::new(
            &Waker::default(),
            AppDirs {
                config: root.join("config"),
                state: root.join("state"),
                cache: root.join("cache"),
            },
            Settings {
                proxy_mode: ProxyMode::Http,
                ..Default::default()
            },
            AppOptions {
                media_controls: false,
                restore_sign_in: false,
                tray: false,
                autostart: false,
            },
        );
        app.auth = AuthStatus::SignedOut;
        ctx.data_mut(|data| data.insert_temp(egui::Id::unique("login-proxy-open"), true));
        let screen = Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(760.0, 520.0));
        let mut frame = |events| {
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(screen),
                    events,
                    ..Default::default()
                },
                |ui| show(&mut app, ui, false),
            );
            output.textures_delta.clear();
            output.platform_output.accesskit_update.unwrap()
        };
        let visible_button = |tree: &egui::accesskit::TreeUpdate, label: &str| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(label) && node.role() == egui::accesskit::Role::Button
                })
                .unwrap_or_else(|| panic!("missing accessible {label}"))
                .1
                .bounds()
                .unwrap();
            bounds.y0 >= 0.0 && bounds.y1 <= 480.0
        };
        let first = frame(vec![]);
        let primary =
            if option_env!("SPOTIRUST_CLIENT_ID").is_some_and(crate::auth::looks_like_client_id) {
                "Sign in with Spotify"
            } else if cfg!(windows) {
                "Connect Spotify"
            } else {
                "Copy URI and open Spotify"
            };
        assert!(visible_button(&first, primary));
        let center = |label: &str| {
            let bounds = first
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap_or_else(|| panic!("missing accessible {label}"))
                .1
                .bounds()
                .unwrap();
            (bounds.x0 + bounds.x1) / 2.0
        };
        assert!(
            (center("Proxy Settings") - center(primary)).abs() < 1.0,
            "the proxy link stays centered under sign-in"
        );
        frame(vec![
            egui::Event::PointerMoved(egui::pos2(400.0, 250.0)),
            egui::Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                phase: egui::TouchPhase::Move,
                delta: egui::vec2(0.0, -1000.0),
                source: egui::MouseWheelSource::Unknown,
                modifiers: egui::Modifiers::NONE,
            },
        ]);
        for _ in 0..30 {
            frame(vec![]);
        }
        assert!(
            visible_button(&frame(vec![]), "Apply settings"),
            "scrolling must reach Apply above the footer"
        );
    }
}
