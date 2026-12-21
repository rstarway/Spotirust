//! Navigation arrows, search, and the account menu above every page.

use std::sync::Arc;

use egui::{Align, CornerRadius, Galley, Layout, Sense, Vec2, pos2, vec2};

use crate::api::models::pick_image;
use crate::app::App;
use crate::i18n::gettext;
use crate::model::{Action, BackgroundActivity, Page};
use crate::theme::{self, Icon, Palette};

/// The gap the bar keeps between everything it lays out.
const ITEM_SPACING: f32 = 8.0;
/// The account avatar, and the icon in each of the three buttons beside it.
const AVATAR_SIZE: f32 = 36.0;
const ICON_BUTTON_ICON: f32 = 19.0;
/// `theme::icon_button` pads its icon by 12 px.
const ICON_BUTTON_SIZE: f32 = ICON_BUTTON_ICON + 12.0;
const SPINNER_SIZE: f32 = 15.0;
/// A badge is as tall as its text plus this, and as wide as its text plus
/// the padding its own label needs.
const BADGE_PADDING_Y: f32 = 12.0;
/// The text starts 24 px in; leave 8 px after it to match the space before
/// the icon.
const UPDATE_BADGE_PADDING: f32 = 32.0;
/// The width the search field aims for, the most it ever takes, and the
/// least it shrinks to before the badges give up their labels instead.
const SEARCH_IDEAL: f32 = 200.0;
const SEARCH_MAX: f32 = 440.0;
const SEARCH_FLOOR: f32 = 130.0;
// The compact field still has a caret and a single trailing action.
const SEARCH_MIN: f32 = 80.0;
const SEARCH_ROW_HEIGHT: f32 = 48.0;

/// How the top bar divides itself for one window width.
#[derive(Clone, Copy, Debug, PartialEq)]
struct TopbarFit {
    /// How wide the search field may be.
    search: f32,
    /// Whether the badges have the room to spell themselves out.
    labels: bool,
}

/// Divide the bar. The search field keeps the half it has always had, but
/// never so much that the right end has to reach over it, and the badges
/// fall back to their icons before the field shrinks past reading size.
///
/// `labelled` and `icons` are what the badges ask for with and without their
/// text, each already including the spacing that precedes it.
fn topbar_fit(room: f32, controls: f32, labelled: f32, icons: f32) -> TopbarFit {
    // SEARCH_IDEAL is above SEARCH_FLOOR, so the clamp below is well ordered.
    let ideal = (room * 0.5).clamp(SEARCH_IDEAL, SEARCH_MAX);
    let labels = room - controls - labelled >= SEARCH_FLOOR;
    let badges = if labels { labelled } else { icons };
    TopbarFit {
        search: (room - controls - badges).clamp(SEARCH_MIN, ideal),
        labels,
    }
}

/// What a badge asks of the bar, including the spacing before it.
fn badge_width(galley: Option<&Arc<Galley>>, padding: f32, labels: bool) -> f32 {
    galley.map_or(0.0, |galley| {
        ITEM_SPACING
            + if labels {
                galley.size().x + padding
            } else {
                galley.size().y + BADGE_PADDING_Y
            }
    })
}

/// A pill at the right end of the bar: an icon with its label, or the icon
/// alone once the bar is too narrow to spare the room for words.
fn badge(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    galley: Arc<Galley>,
    padding: f32,
    labels: bool,
) -> egui::Response {
    let height = galley.size().y + BADGE_PADDING_Y;
    let size = if labels {
        vec2(galley.size().x + padding, height)
    } else {
        Vec2::splat(height)
    };
    let (rect, response) = ui.allocate_exact_size(size, Sense::click());
    // Collapsed to its icon the badge has no text on screen, so its label
    // reaches a screen reader as the widget's name.
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), galley.text())
    });
    ui.painter().rect_filled(
        rect,
        CornerRadius::same(14),
        palette.accent.gamma_multiply(0.16),
    );
    let icon_center = if labels {
        pos2(rect.left() + 14.0, rect.center().y)
    } else {
        rect.center()
    };
    icon.image(palette.accent, 13.0).paint_at(
        ui,
        egui::Rect::from_center_size(icon_center, Vec2::splat(13.0)),
    );
    if labels {
        ui.painter().galley(
            pos2(rect.left() + 24.0, rect.center().y - galley.size().y / 2.0),
            galley,
            palette.accent,
        );
    }
    response
}

fn nav_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    icon: Icon,
    enabled: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(
        Vec2::splat(32.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, enabled, tooltip));
    if ui.is_rect_visible(rect) {
        let fill = if palette.dark {
            egui::Color32::from_black_alpha(90)
        } else {
            egui::Color32::from_black_alpha(20)
        };
        ui.painter().circle_filled(rect.center(), 16.0, fill);
        let color = if !enabled {
            palette.dim
        } else if response.hovered() || response.has_focus() {
            palette.text
        } else {
            palette.secondary
        };
        theme::paint_icon(ui, icon, rect, 20.0, color);
    }
    theme::focus_ring(ui, &response);
    if enabled {
        response.on_hover_text(tooltip)
    } else {
        response
    }
}

fn home_circle_button(
    ui: &mut egui::Ui,
    palette: &Palette,
    active: bool,
    tooltip: &str,
) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(Vec2::splat(44.0), Sense::click());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, tooltip));
    if ui.is_rect_visible(rect) {
        let fill = if response.hovered() || response.has_focus() {
            palette.surface_hover
        } else {
            palette.surface
        };
        ui.painter().circle_filled(rect.center(), 22.0, fill);
        let color = if active || response.hovered() || response.has_focus() {
            palette.text
        } else {
            palette.secondary
        };
        theme::paint_icon(ui, Icon::House, rect, 21.0, color);
    }
    theme::focus_ring(ui, &response);
    response.on_hover_text(tooltip)
}

#[derive(Clone, Copy, PartialEq)]
enum Header {
    Inline,
    Stacked,
    Compact,
}

/// Global full-width Spotify-style top bar sitting above all three columns.
/// Returns true during a discarded application menu measurement.
pub fn panel(app: &mut App, ui: &mut egui::Ui) -> bool {
    let palette = app.palette;
    let inset = theme::titlebar_inset(ui.ctx());
    let width = ui.available_width();
    let controls = super::window_controls_reservation(ui.ctx(), false, false, width);
    let height = theme::top_bar_height() + inset;
    // At 250% zoom the minimum window can be only 208 points high. Keep
    // room for a content row even with the remote device footer visible.
    let stacked_height = height + SEARCH_ROW_HEIGHT;
    // Give standalone panels enough space for the heading and a row
    // before using a second header row for navigation.
    let content = if super::page_obscured(app, ui.ctx()) {
        152.0
    } else {
        56.0
    };
    let reserved = theme::PLAYER_BAR_HEIGHT + super::player_bar::CONNECT_FOOTER_HEIGHT + content;
    let (mode, height, caption) =
        if controls.topbar_top == 0.0 && width >= super::TOPBAR_MIN_CONTENT {
            (Header::Inline, height, controls.topbar_width)
        } else if ui.available_height() >= stacked_height + reserved {
            (Header::Stacked, stacked_height, 0.0)
        } else {
            let caption = fastframe_titlebar::footprint(ui.ctx(), theme::CUSTOM_TOP_BAR_HEIGHT);
            (Header::Compact, height, caption.right)
        };
    egui::Panel::top("global-topbar")
        .exact_size(height)
        .resizable(false)
        .show_separator_line(false)
        .frame(egui::Frame::new().fill(palette.window))
        .show(ui, |ui| show(app, ui, mode, caption))
        .inner
}

fn show(app: &mut App, ui: &mut egui::Ui, mode: Header, caption_width: f32) -> bool {
    let palette = app.palette;
    let locale = app.locale;
    let width = ui.available_width();
    let origin = ui.cursor().min;
    let compact = mode == Header::Compact;
    let stacked = mode == Header::Stacked;
    let overflow = compact || width < 420.0;
    let show_home = !compact || width - caption_width >= 260.0;
    let right_padding = if overflow {
        8.0
    } else {
        super::widgets::PAGE_PADDING
    };
    // The parent registers the caption drag area before drawing this panel.
    let inset = theme::titlebar_inset(ui.ctx());
    let content_height = theme::top_bar_height() + inset;
    let left_inset = super::linux_left_controls_inset(ui.ctx());
    let top_padding = if cfg!(windows) && fastframe_titlebar::enabled() {
        2.0
    } else {
        inset
    };
    ui.add_space(top_padding);
    ui.allocate_ui_with_layout(
        vec2(width, (content_height - top_padding).max(44.0)),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.add_space(if mode == Header::Inline { 12.0 } else { 8.0 } + left_inset);
            ui.spacing_mut().item_spacing.x = if mode == Header::Inline {
                ITEM_SPACING
            } else {
                4.0
            };
            // Official Spotify Desktop top-left `...` app menu button.
            let menu_btn = theme::icon_button(
                ui,
                Icon::Ellipsis,
                18.0,
                palette.secondary,
                palette.text,
                "Spotirust",
            );
            let measuring_menu = super::app_menu::show(&menu_btn, |menu| {
                if compact {
                    if !show_home
                        && super::widgets::menu_item(
                            menu,
                            &palette,
                            Some(Icon::House),
                            &gettext(locale, "Home"),
                        )
                    {
                        app.actions.push(Action::Open(Page::Home));
                    }
                    for (icon, label, enabled, action) in [
                        (
                            Icon::ChevronLeft,
                            gettext(locale, "Back"),
                            app.can_go_back(),
                            Action::Back,
                        ),
                        (
                            Icon::ChevronRight,
                            gettext(locale, "Forward"),
                            app.can_go_forward(),
                            Action::Forward,
                        ),
                    ] {
                        if super::widgets::menu_item_enabled(
                            menu,
                            &palette,
                            Some(icon),
                            &label,
                            enabled,
                        ) {
                            app.actions.push(action);
                        }
                    }
                    let sidebar = if app.compact_library
                        || (app.settings.sidebar_visible && super::library_fits(app, ui.ctx()))
                    {
                        gettext(locale, "Hide sidebar (Ctrl+B)")
                    } else {
                        gettext(locale, "Show sidebar (Ctrl+B)")
                    };
                    if super::widgets::menu_item(menu, &palette, Some(Icon::PanelLeft), &sidebar) {
                        app.actions.push(Action::ToggleSidebar);
                    }
                    if let Some(update) = &app.update
                        && super::widgets::menu_item(
                            menu,
                            &palette,
                            Some(Icon::Info),
                            &gettext(locale, "Update to {version}")
                                .replace("{version}", &update.version),
                        )
                    {
                        app.actions.push(Action::ShowUpdate);
                    }
                    super::widgets::menu_separator(menu, &palette);
                }
                if let Some(ram) = working_set(ui.ctx()) {
                    // Fastframe derives focus identity from the label. Keep the
                    // changing working set in the trailing hint instead.
                    let label = gettext(locale, "Clear cache");
                    let usage =
                        gettext(locale, "RAM {size} MiB").replace("{size}", &format!("{ram:.0}"));
                    if menu
                        .add(
                            fastframe_ui::MenuItem::new(label.as_ref())
                                .icon(Icon::Trash.image(palette.secondary, 16.0))
                                .accessibility_label(format!("{label} · {usage}"))
                                .shortcut_text(usage),
                        )
                        .clicked()
                    {
                        app.trim_memory_caches(true);
                    }
                    super::widgets::menu_separator(menu, &palette);
                }
                if super::widgets::menu_item(
                    menu,
                    &palette,
                    Some(Icon::Search),
                    &gettext(locale, "Command Palette (Ctrl+K)"),
                ) {
                    // The palette is drawn later in this pass. Enter belongs to
                    // the menu item, not the first command in the new palette.
                    ui.input_mut(|input| {
                        input.consume_key(egui::Modifiers::NONE, egui::Key::Enter)
                    });
                    super::palette::toggle(ui.ctx());
                }
                if overflow {
                    if super::widgets::menu_item(
                        menu,
                        &palette,
                        Some(Icon::Users),
                        &gettext(locale, "Listening activity"),
                    ) {
                        app.actions.push(Action::ToggleFriendsPanel);
                    }
                    if super::widgets::menu_item(
                        menu,
                        &palette,
                        Some(Icon::Sparkles),
                        &gettext(locale, "New releases"),
                    ) {
                        app.actions.push(Action::Open(Page::NewReleases));
                    }
                }
                if menu
                    .add(
                        fastframe_ui::MenuItem::new(gettext(locale, "Local only until exit"))
                            .icon(Icon::Speaker.image(palette.secondary, 16.0))
                            .checked(app.backend.local_output_only),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleLocalOutputOnly);
                }
                super::widgets::menu_separator(menu, &palette);
                if super::widgets::menu_item(
                    menu,
                    &palette,
                    Some(Icon::Settings),
                    &gettext(locale, "Settings"),
                ) {
                    app.actions.push(Action::Open(Page::Settings));
                }
                if super::widgets::menu_item(
                    menu,
                    &palette,
                    Some(Icon::Shrink),
                    &gettext(locale, "Mini player"),
                ) {
                    app.actions.push(Action::ToggleMiniPlayer);
                }
                if super::widgets::menu_item(
                    menu,
                    &palette,
                    Some(Icon::Info),
                    &gettext(locale, "Keyboard shortcuts"),
                ) {
                    app.actions
                        .push(Action::ShowDialog(crate::model::Dialog::Shortcuts));
                }
                super::widgets::menu_separator(menu, &palette);
                if super::widgets::menu_item(
                    menu,
                    &palette,
                    Some(Icon::LogOut),
                    &gettext(locale, "Quit"),
                ) {
                    app.actions.push(Action::Quit);
                }
            });
            if !compact
                && !super::library_visible(app, ui.ctx())
                && nav_button(
                    ui,
                    &palette,
                    Icon::PanelLeft,
                    true,
                    super::keys::platform_shortcut(
                        &gettext(locale, "Show sidebar (Ctrl+B)"),
                        &gettext(locale, "Show sidebar (Cmd+B)"),
                    ),
                )
                .clicked()
            {
                app.actions.push(Action::ToggleSidebar);
            }
            if !compact
                && nav_button(
                    ui,
                    &palette,
                    Icon::ChevronLeft,
                    app.can_go_back(),
                    &gettext(locale, "Back"),
                )
                .clicked()
            {
                app.actions.push(Action::Back);
            }
            if !compact
                && nav_button(
                    ui,
                    &palette,
                    Icon::ChevronRight,
                    app.can_go_forward(),
                    &gettext(locale, "Forward"),
                )
                .clicked()
            {
                app.actions.push(Action::Forward);
            }
            // Keep navigation and the caption on the first row. The second
            // row can use the entire viewport, including the caption's width.
            let mut lower;
            let ui = if stacked {
                let area = egui::Rect::from_min_size(
                    origin + vec2(0.0, content_height),
                    vec2(width, SEARCH_ROW_HEIGHT),
                );
                lower = ui.new_child(
                    egui::UiBuilder::new()
                        .max_rect(area)
                        .layout(Layout::left_to_right(Align::Center)),
                );
                lower.spacing_mut().item_spacing.x = ITEM_SPACING;
                lower.add_space(8.0);
                &mut lower
            } else {
                ui.add_space(6.0);
                ui
            };

            // The badges sit at the right end but grow with their text, so
            // measure them here, before the search field takes its share.
            let update_galley = app.update.as_ref().filter(|_| !compact).map(|update| {
                let label = match &app.update_download {
                    crate::updates::DownloadState::Ready(_) => {
                        gettext(locale, "Update ready").into_owned()
                    }
                    crate::updates::DownloadState::Downloading { .. } => {
                        gettext(locale, "Downloading update…").into_owned()
                    }
                    _ => {
                        // Translators: {version} is a version number such as 1.2.0.
                        gettext(locale, "Update to {version}").replace("{version}", &update.version)
                    }
                };
                ui.painter()
                    .layout_no_wrap(label, theme::medium(12.5), palette.accent)
            });
            // Ask once, so the bar reserves room for exactly the spinner it
            // then draws.
            let activity = app.background_activity().filter(|_| !compact);
            let busy = activity.is_some();
            let badges =
                |labels: bool| badge_width(update_galley.as_ref(), UPDATE_BADGE_PADDING, labels);
            let show_visualizer =
                !compact && cfg!(feature = "milkdrop") && app.visualizers_available();
            let offline_icon =
                !app.network_reachable && (!compact || width - caption_width >= 300.0);
            let icons = usize::from(!overflow) * 2 + usize::from(show_visualizer);
            let controls = right_padding
                + AVATAR_SIZE
                + 4.0
                + icons as f32
                    * (theme::icon_button_side(ui.ctx(), ICON_BUTTON_ICON) + ITEM_SPACING)
                + if offline_icon {
                    ICON_BUTTON_SIZE + ITEM_SPACING + 4.0
                } else {
                    0.0
                }
                + if busy {
                    SPINNER_SIZE + ITEM_SPACING
                } else {
                    0.0
                };

            let home_width = if show_home {
                44.0 + ui.spacing().item_spacing.x
            } else {
                0.0
            };
            let search_room =
                (ui.available_width() - caption_width - home_width - ITEM_SPACING).max(0.0);
            let fit = topbar_fit(search_room, controls, badges(true), badges(false));
            let search_width = fit.search;
            // Center the Home + Search cluster dead-center in the window (like official Spotify Desktop).
            let cluster_width = home_width + search_width;
            let ideal_left = origin.x + (width - cluster_width) * 0.5;
            let current_left = ui.cursor().left();
            let actual_right = controls + badges(fit.labels) + caption_width + ITEM_SPACING;
            let max_left = (origin.x + width - actual_right - cluster_width).max(current_left);
            let center_pad = (ideal_left.min(max_left) - current_left).max(0.0);
            if center_pad > 0.0 {
                ui.add_space(center_pad);
            }

            if show_home
                && home_circle_button(
                    ui,
                    &palette,
                    matches!(app.page(), Page::Home | Page::HomeSection(_)),
                    &gettext(locale, "Home"),
                )
                .clicked()
            {
                app.actions.push(Action::Open(Page::Home));
            }

            let id = egui::Id::unique("global-search");
            let was_empty = app.search.query.is_empty();
            if app.search.focus_requested {
                app.search.focus_requested = false;
                let mut state = egui::TextEdit::load_state(ui.ctx(), id).unwrap_or_default();
                let end = app.search.query.chars().count();
                if end > 0 {
                    state
                        .cursor
                        .set_char_range(Some(egui::text::CCursorRange::two(
                            egui::text::CCursor::new(0),
                            egui::text::CCursor::new(end),
                        )));
                    state.store(ui.ctx(), id);
                }
                ui.memory_mut(|memory| memory.request_focus(id));
            }
            let selected = egui::TextEdit::load_state(ui.ctx(), id)
                .and_then(|state| state.cursor.char_range())
                .is_some_and(|range| !range.is_empty());
            let on_search_page =
                matches!(app.page(), Page::Search) && !super::page_obscured(app, ui.ctx());
            let (response, browse_clicked) = super::widgets::global_search_bar(
                ui,
                &palette,
                app.locale,
                id,
                &mut app.search.query,
                &gettext(locale, "What do you want to play?"),
                search_width,
                on_search_page,
            );
            if browse_clicked {
                app.actions.push(Action::Open(Page::Search));
            }
            // Clear empties the field and hands it focus in the same frame.
            // Neither should leave the page: only typing a query does.
            let cleared = app.search.query.is_empty() && !was_empty;
            if (response.gained_focus() || response.changed()) && !cleared && !on_search_page {
                app.actions.push(Action::Open(Page::Search));
            }
            if response.changed() {
                // Typing over a selection, or emptying the field, starts a
                // new query rather than editing the last one.
                if selected || app.search.query.is_empty() {
                    app.actions.push(Action::EndSearchRun);
                }
                app.search_field_edited();
            }
            if response.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter)) {
                let query = app.search.query.clone();
                app.actions.push(Action::Search(query));
            }
            if response.has_focus() && ui.input(|input| input.key_pressed(egui::Key::Escape)) {
                response.surrender_focus();
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_space(caption_width);
                ui.add_space(right_padding);
                // Account.
                let (name, avatar) = app
                    .user
                    .as_ref()
                    .map(|user| {
                        (
                            user.name().to_string(),
                            pick_image(&user.images, app.art_px(28.0)).map(str::to_string),
                        )
                    })
                    .unwrap_or_default();
                let (rect, response) =
                    ui.allocate_exact_size(Vec2::splat(AVATAR_SIZE), Sense::click());
                let account_label = if name.is_empty() {
                    gettext(locale, "Account")
                } else {
                    name.as_str().into()
                };
                response.widget_info(|| {
                    egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &account_label)
                });
                if ui.is_rect_visible(rect) {
                    let fill = if response.hovered() || response.has_focus() {
                        palette.surface_hover
                    } else {
                        palette.surface
                    };
                    ui.painter().circle_filled(rect.center(), 18.0, fill);
                    let inner = egui::Rect::from_center_size(rect.center(), Vec2::splat(28.0));
                    match avatar.as_deref() {
                        Some(url) => super::widgets::paint_cover(
                            ui,
                            &palette,
                            Some(url),
                            inner,
                            14.0,
                            Icon::User,
                            Some(app.backend.art()),
                        ),
                        None => {
                            let initial = name
                                .chars()
                                .next()
                                .unwrap_or('?')
                                .to_uppercase()
                                .to_string();
                            ui.painter()
                                .circle_filled(inner.center(), 14.0, palette.accent);
                            ui.painter().text(
                                inner.center(),
                                egui::Align2::CENTER_CENTER,
                                initial,
                                theme::bold(13.0),
                                palette.on_accent,
                            );
                        }
                    }
                }
                theme::focus_ring(ui, &response);
                let response = response.on_hover_text(&name);
                fastframe_ui::Menu::new()
                    .min_width(200.0)
                    .max_width(200.0)
                    .placement(fastframe_ui::PopoverPlacement::BottomEnd)
                    .show(&response, |menu| {
                        let ui = menu.ui();
                        ui.add_space(4.0);
                        // The plan sits right under the name, as one block:
                        // a row of its own each would put a control's height
                        // between them (#1038).
                        ui.horizontal(|ui| {
                            ui.add_space(10.0);
                            ui.vertical(|ui| {
                                ui.spacing_mut().item_spacing.y = 2.0;
                                theme::text(ui, &name, theme::semibold(14.0), palette.text);
                                if let Some(product) =
                                    app.user.as_ref().and_then(|user| user.product.clone())
                                {
                                    theme::text(
                                        ui,
                                        capitalize(&product),
                                        theme::regular(12.0),
                                        palette.secondary,
                                    );
                                }
                            });
                        });
                        let ui = menu;
                        super::widgets::menu_separator(ui, &palette);
                        if let Some(id) = app.user_id().filter(|id| crate::link::user_id(id))
                            && super::widgets::menu_item(
                                ui,
                                &palette,
                                Some(Icon::User),
                                &gettext(locale, "Profile"),
                            )
                        {
                            app.actions.push(Action::Open(Page::User(id.to_owned())));
                        }
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::Settings),
                            &gettext(locale, "Settings"),
                        ) {
                            app.actions.push(Action::Open(Page::Settings));
                        }
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::Info),
                            &gettext(locale, "Keyboard shortcuts"),
                        ) {
                            app.actions
                                .push(Action::ShowDialog(crate::model::Dialog::Shortcuts));
                        }
                        super::widgets::menu_separator(ui, &palette);
                        if super::widgets::menu_item(
                            ui,
                            &palette,
                            Some(Icon::LogOut),
                            &gettext(locale, "Sign out"),
                        ) {
                            app.actions.push(Action::SignOut);
                        }
                    });
                if offline_icon {
                    ui.add_space(4.0);
                    let (rect, response) =
                        ui.allocate_exact_size(Vec2::splat(ICON_BUTTON_SIZE), Sense::hover());
                    if ui.is_rect_visible(rect) {
                        let fill = if response.hovered() {
                            if palette.dark {
                                egui::Color32::from_rgb(38, 110, 205)
                            } else {
                                egui::Color32::from_rgb(66, 133, 244)
                            }
                        } else if palette.dark {
                            egui::Color32::from_rgb(28, 92, 178)
                        } else {
                            egui::Color32::from_rgb(41, 121, 255)
                        };
                        ui.painter().circle_filled(rect.center(), 14.5, fill);
                        theme::paint_icon(
                            ui,
                            Icon::WifiOff,
                            rect,
                            ICON_BUTTON_ICON,
                            egui::Color32::WHITE,
                        );
                    }
                    response.on_hover_text(gettext(
                        locale,
                        "Spotifast is offline. Reconnecting automatically when connection returns.",
                    ));
                }
                ui.add_space(4.0);
                if !overflow
                    && theme::icon_button(
                        ui,
                        Icon::Users,
                        ICON_BUTTON_ICON,
                        if app.show_friends_panel {
                            palette.text
                        } else {
                            palette.secondary
                        },
                        palette.text,
                        &gettext(locale, "Listening activity"),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleFriendsPanel);
                }
                if !overflow
                    && theme::icon_button(
                        ui,
                        Icon::Sparkles,
                        ICON_BUTTON_ICON,
                        if matches!(app.page(), Page::NewReleases) {
                            palette.text
                        } else {
                            palette.secondary
                        },
                        palette.text,
                        &gettext(locale, "New releases"),
                    )
                    .clicked()
                {
                    app.actions.push(Action::Open(Page::NewReleases));
                }
                if show_visualizer
                    && theme::icon_button(
                        ui,
                        Icon::AudioLines,
                        ICON_BUTTON_ICON,
                        if app.settings.milkdrop_open {
                            palette.accent
                        } else {
                            palette.secondary
                        },
                        palette.text,
                        super::keys::platform_shortcut(
                            &gettext(locale, "MilkDrop visualiser (Ctrl+Shift+K)"),
                            &gettext(locale, "MilkDrop visualiser (Cmd+Shift+K)"),
                        ),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ToggleWinampMilkdrop);
                }
                // A quiet spinner once the app has been at something in the
                // background for a while, long enough that fast requests
                // never flash it.
                if let Some(activity) = activity {
                    let hint = match activity {
                        BackgroundActivity::Library => gettext(locale, "Updating your library…"),
                        BackgroundActivity::Updates => gettext(locale, "Checking for updates…"),
                        BackgroundActivity::Spotify => gettext(locale, "Waiting for Spotify…"),
                    };
                    theme::spinner(ui, SPINNER_SIZE, palette.secondary)
                        .on_hover_text(hint.as_ref());
                }
                // A newer release. Most people never visit a releases page,
                // so the app says so, quietly, until they do.
                if let (Some(galley), Some(update)) = (update_galley, &app.update)
                    && badge(
                        ui,
                        &palette,
                        Icon::Info,
                        galley,
                        UPDATE_BADGE_PADDING,
                        fit.labels,
                    )
                    .on_hover_text(
                        // Translators: {version} is a version number such as 1.2.0.
                        gettext(locale, "Version {version} is available.")
                            .replace("{version}", &update.version),
                    )
                    .clicked()
                {
                    app.actions.push(Action::ShowUpdate);
                }
            });
            measuring_menu
        },
    )
    .inner
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

/// No polling timer: sample on demand at most once per second while open.
fn working_set(ctx: &egui::Context) -> Option<f64> {
    use std::time::{Duration, Instant};
    let id = egui::Id::unique("menu-working-set");
    if let Some((at, value)) = ctx.data(|d| d.get_temp::<(Instant, Option<f64>)>(id))
        && at.elapsed() < Duration::from_secs(1)
    {
        return value;
    }
    let value = theme::process_ram_mb();
    ctx.data_mut(|d| d.insert_temp(id, (Instant::now(), value)));
    value
}

#[cfg(test)]
mod topbar_fit_tests {
    use super::*;

    // Exercise the three-icon layout, including the optional visualizer.
    const RIGHT_CONTROLS_WIDTH: f32 = super::super::widgets::PAGE_PADDING
        + AVATAR_SIZE
        + 4.0
        + 3.0 * (ICON_BUTTON_SIZE + ITEM_SPACING);
    // What the badges measure on a bar showing "Playing on MacBook de Luis"
    // and "Update to 0.7.1", each including the spacing before it.
    const DEVICE: f32 = ITEM_SPACING + 176.0;
    const UPDATE: f32 = ITEM_SPACING + 152.0;
    // Collapsed, a badge is a square chip as tall as its text.
    const CHIP: f32 = ITEM_SPACING + 15.0 + BADGE_PADDING_Y;

    /// Room for the field and the right controls after navigation.
    const NARROWEST_BAR: f32 = 398.0;

    fn right_end(room: f32, labelled: f32, icons: f32) -> f32 {
        let fit = topbar_fit(room, RIGHT_CONTROLS_WIDTH, labelled, icons);
        let badges = if fit.labels { labelled } else { icons };
        RIGHT_CONTROLS_WIDTH + badges - (room - fit.search)
    }

    #[test]
    fn a_wide_bar_keeps_the_field_it_always_had() {
        let fit = topbar_fit(2000.0, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0);
        assert_eq!(fit.search, SEARCH_MAX);
        assert!(fit.labels);
        // Half the room, as before, while half still fits.
        let fit = topbar_fit(700.0, RIGHT_CONTROLS_WIDTH, 0.0, 0.0);
        assert_eq!(fit.search, 350.0);
    }

    #[test]
    fn the_right_end_never_reaches_over_the_search_field() {
        let mut room = NARROWEST_BAR;
        while room <= 2400.0 {
            for (labelled, icons) in [
                (0.0, 0.0),
                (DEVICE, CHIP),
                (UPDATE, CHIP),
                (DEVICE + UPDATE, CHIP * 2.0),
            ] {
                let over = right_end(room, labelled, icons);
                assert!(
                    over <= 0.0,
                    "badges overlap the field by {over} px on a {room} px bar"
                );
            }
            room += 1.0;
        }
    }

    #[test]
    fn a_right_panel_can_narrow_search_after_the_badges_collapse() {
        let room = RIGHT_CONTROLS_WIDTH + CHIP * 2.0 + 100.0;
        let fit = topbar_fit(room, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0);
        assert!(!fit.labels);
        assert_eq!(fit.search, 100.0);
        assert_eq!(right_end(room, DEVICE + UPDATE, CHIP * 2.0), 0.0);
    }

    #[test]
    fn a_narrow_bar_trades_the_badge_labels_for_their_icons() {
        assert!(topbar_fit(1400.0, RIGHT_CONTROLS_WIDTH, DEVICE, CHIP).labels);
        // The 1080 px window of the report that started this.
        assert!(topbar_fit(952.0, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0).labels);
        assert!(!topbar_fit(NARROWEST_BAR, RIGHT_CONTROLS_WIDTH, DEVICE, CHIP).labels);
    }

    #[test]
    fn the_minimum_search_fits_beside_the_spinner_and_both_chips() {
        let controls = RIGHT_CONTROLS_WIDTH + SPINNER_SIZE + ITEM_SPACING;
        let room = controls + CHIP * 2.0 + SEARCH_MIN;
        let fit = topbar_fit(room, controls, DEVICE + UPDATE, CHIP * 2.0);
        assert!(!fit.labels);
        assert_eq!(fit.search, SEARCH_MIN);
        assert!(controls + CHIP * 2.0 + fit.search <= room);
    }

    #[test]
    fn the_field_stays_readable_however_tight_the_bar_gets() {
        let mut room = NARROWEST_BAR;
        while room <= 2400.0 {
            let fit = topbar_fit(room, RIGHT_CONTROLS_WIDTH, DEVICE + UPDATE, CHIP * 2.0);
            assert!(fit.search >= SEARCH_FLOOR, "field is {} px", fit.search);
            assert!(fit.search <= SEARCH_MAX);
            room += 1.0;
        }
    }
}
