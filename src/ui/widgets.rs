//! Widgets shared by every view: covers, cards, track rows, menus, sliders.

use egui::{
    Align, Color32, CornerRadius, Frame, Layout, Margin, Rect, Sense, Stroke, Ui, UiBuilder, Vec2,
    pos2, vec2,
};

use crate::api::models::*;
use crate::app::App;
use crate::i18n::{Locale, gettext, ngettext, pgettext};
use crate::model::{Action, Dialog, DragEntry, DragTrack, Page, RowContext, RowPick};
use crate::theme::{self, Icon, Palette};
use crate::util;
use egui::emath::GuiRounding as _;
use fastframe_ui::{MenuItem, MenuUi};

use super::line::{Flow, Line};

pub const CARD_WIDTH: f32 = 172.0;
/// The cover inside a card, within its 12 point padding.
pub const CARD_ART: f32 = CARD_WIDTH - 24.0;
pub const CARD_GAP: f32 = 14.0;
pub const PAGE_PADDING: f32 = 24.0;
pub(super) const WIDE_HOME_MIN: f32 = 1320.0;

/// Draws an image (or a placeholder) in a square.
pub fn cover(
    ui: &mut Ui,
    palette: &Palette,
    url: Option<&str>,
    size: f32,
    radius: f32,
    fallback: Icon,
    art: &crate::images::ArtLoader,
) -> Rect {
    let (rect, _) = ui.allocate_exact_size(Vec2::splat(size), Sense::hover());
    paint_cover(ui, palette, url, rect, radius, fallback, Some(art));
    rect
}

#[derive(Default)]
pub(super) struct CoverSources<'a> {
    pub requested: Option<&'a str>,
    pub previous: Option<&'a str>,
    pub softened: Option<&'a egui::TextureHandle>,
    pub thumbnail: Option<&'a str>,
    pub align_thumbnail: bool,
}

pub fn paint_cover(
    ui: &Ui,
    palette: &Palette,
    url: Option<&str>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
    art: Option<&crate::images::ArtLoader>,
) {
    paint_cover_with_thumbnail(
        ui,
        palette,
        CoverSources {
            requested: url,
            ..Default::default()
        },
        rect,
        radius,
        fallback,
        art,
    );
}

/// Paints the requested cover, keeping a softened thumbnail visible until it
/// is ready.
pub(super) fn paint_cover_with_thumbnail(
    ui: &Ui,
    palette: &Palette,
    sources: CoverSources<'_>,
    rect: Rect,
    radius: f32,
    fallback: Icon,
    art: Option<&crate::images::ArtLoader>,
) {
    if !ui.is_rect_visible(rect) {
        return;
    }
    let corner = CornerRadius::same(radius.min(127.0) as u8);
    let at = |url| CoverAt { url, rect, corner };
    // A copy at this size, or while it is made, the nearest copy of the
    // same artwork already on the GPU.
    let loaded = sources.requested.is_some_and(|url| {
        paint_cover_url(ui, at(url), art, false) || paint_nearest_copy(ui, at(url), art)
    }) || sources
        .previous
        .is_some_and(|url| paint_ready_cover_url(ui, at(url), art))
        || sources.softened.is_some_and(|texture| {
            paint_cover_texture(
                ui,
                egui::load::SizedTexture::from_handle(texture),
                rect,
                corner,
                sources.align_thumbnail,
            );
            true
        })
        || sources
            .thumbnail
            .is_some_and(|url| paint_cover_url(ui, at(url), art, sources.align_thumbnail));
    if !loaded {
        let painter = ui.painter();
        let fill = if palette.dark {
            palette.surface_hover
        } else {
            palette.surface_active
        };
        if radius >= rect.width() / 2.0 - 0.5 {
            painter.circle_filled(rect.center(), rect.width() / 2.0, fill);
        } else {
            painter.rect_filled(rect, corner, fill);
        }
        let icon_size = (rect.width() * 0.42).clamp(12.0, 64.0);
        theme::paint_icon(ui, fallback, rect, icon_size, palette.dim);
    }
}

/// A cover to paint: its artwork, where it goes, and its corners.
#[derive(Clone, Copy)]
struct CoverAt<'a> {
    url: &'a str,
    rect: Rect,
    corner: CornerRadius,
}

/// Paints `cover`'s artwork only if it needs no wait on the network: a
/// copy made from bytes already loaded, or one already on the GPU.
fn paint_ready_cover_url(
    ui: &Ui,
    cover: CoverAt<'_>,
    art: Option<&crate::images::ArtLoader>,
) -> bool {
    art.is_some_and(|art| art.is_ready(cover.url)) && paint_cover_url(ui, cover, art, false)
        || paint_nearest_copy(ui, cover, art)
}

/// The size of the copy of a cover drawn at `rect`.
fn cover_copy_pixels(ui: &Ui, rect: Rect) -> u32 {
    crate::images::cover_pixels(rect.width().max(rect.height()) * ui.ctx().pixels_per_point())
}

/// Paints the copy of `cover`'s artwork already on the GPU that is nearest
/// the size it is drawn at, without asking for one to be made. The artwork
/// loader's bytes may be on their way back from the disk for another size
/// meanwhile; the copy is the texture egui already holds.
fn paint_nearest_copy(ui: &Ui, cover: CoverAt<'_>, art: Option<&crate::images::ArtLoader>) -> bool {
    let Some(art) = art else {
        return false;
    };
    let Some(uri) = art.nearest_copy(cover.url, cover_copy_pixels(ui, cover.rect)) else {
        return false;
    };
    let image = egui::Image::new(uri.as_str())
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) =
        image.load_for_size(ui.ctx(), cover.rect.size())
    else {
        return false;
    };
    art.touch(cover.url);
    let [width, height] = [texture.size.x, texture.size.y].map(|side| side.round() as usize);
    art.note_texture(cover.url, &uri, width, height);
    paint_cover_texture(ui, texture, cover.rect, cover.corner, false);
    true
}

/// How long after it was last the playing song's the last song's cover may
/// stand in for the next one's: long enough for a cover to load, short enough
/// that one which cannot be had, or a song after a gap, shows the placeholder.
const PLAYING_COVER_HOLD: f64 = 2.0;

/// The playing song's cover last shown whole in one place, and the input
/// time it was last the one asked for there.
#[derive(Clone)]
struct ShownCover {
    url: std::sync::Arc<str>,
    seen: f64,
}

/// The cover that stands in for `url`'s while it loads: the last one shown,
/// if it was another song's and it was the one asked for a moment ago.
fn stand_in(
    shown: Option<&ShownCover>,
    url: Option<&str>,
    now: f64,
) -> Option<std::sync::Arc<str>> {
    let shown = shown?;
    (url.is_some_and(|url| *shown.url != *url) && now - shown.seen < PLAYING_COVER_HOLD)
        .then(|| std::sync::Arc::clone(&shown.url))
}

/// Paints the playing song's cover. A new song's cover still being made
/// keeps the last song's in its place for a moment, so a change of song
/// does not pass through the placeholder. `key` tells apart the places that
/// show it.
pub fn playing_cover(
    ui: &Ui,
    palette: &Palette,
    art: &crate::images::ArtLoader,
    key: &str,
    url: Option<&str>,
    rect: Rect,
    radius: f32,
) {
    let id = egui::Id::unique(("playing-cover", key));
    let now = ui.input(|input| input.time);
    let shown = ui.ctx().data(|data| data.get_temp::<ShownCover>(id));
    let previous = stand_in(shown.as_ref(), url, now);
    paint_cover_with_thumbnail(
        ui,
        palette,
        CoverSources {
            requested: url,
            previous: previous.as_deref(),
            ..Default::default()
        },
        rect,
        radius,
        Icon::Music,
        Some(art),
    );
    // Remembered while its own cover has a copy, from the frame it shows.
    if let Some(url) = url
        && art.has_copy(url)
    {
        let url = match shown {
            Some(shown) if *shown.url == *url => shown.url,
            _ => std::sync::Arc::from(url),
        };
        ui.ctx()
            .data_mut(|data| data.insert_temp(id, ShownCover { url, seen: now }));
    }
}

/// Paints `cover`'s artwork from a copy scaled on the CPU to the pixels it
/// covers, so the GPU holds no more than the screen shows and fine detail
/// survives. Artwork that is not fetched over the network is drawn as it is.
fn paint_cover_url(
    ui: &Ui,
    cover: CoverAt<'_>,
    art: Option<&crate::images::ArtLoader>,
    shift_thumbnail: bool,
) -> bool {
    let CoverAt { url, rect, corner } = cover;
    let scaled = (url.starts_with("https://") || url.starts_with("http://")).then(|| {
        let pixels = cover_copy_pixels(ui, rect);
        art.and_then(|art| art.cached_scaled_uri(url, pixels))
            .unwrap_or_else(|| crate::images::scaled_uri(url, pixels))
    });
    let uri = scaled.as_deref().unwrap_or(url);
    let image = egui::Image::new(uri)
        .texture_options(crate::images::COVER_TEXTURE)
        .show_loading_spinner(false);
    let Ok(egui::load::TexturePoll::Ready { texture }) = image.load_for_size(ui.ctx(), rect.size())
    else {
        // Keep the source warm until the decoder can paint this size.
        // A ready texture records its own last paint below.
        if let Some(art) = art {
            art.touch(url);
        }
        return false;
    };
    match art {
        Some(art) => {
            let [width, height] =
                [texture.size.x, texture.size.y].map(|side| side.round() as usize);
            // Only on the frame this copy's texture first appears: the same
            // artwork can be wanted at another size, a row's and a page
            // header's, and releasing the bytes on every frame of the one
            // already made would snatch them from the other each time they
            // came back from the disk, so it never got made.
            if art.note_texture(url, uri, width, height) {
                art.release_bytes(url);
                crate::images::forget_decoded(ui.ctx(), uri);
            }
        }
        // Nothing tracks this cover's copies, so let go of the decoded one
        // as soon as egui holds the texture.
        None => crate::images::forget_decoded(ui.ctx(), uri),
    }
    paint_cover_texture(ui, texture, rect, corner, shift_thumbnail);
    true
}

fn paint_cover_texture(
    ui: &Ui,
    texture: egui::load::SizedTexture,
    rect: Rect,
    corner: CornerRadius,
    shift_thumbnail: bool,
) {
    let image_aspect = texture.size.x / texture.size.y;
    let rect_aspect = rect.width() / rect.height();
    let mut uv = if image_aspect > rect_aspect {
        let visible_width = rect_aspect / image_aspect;
        let inset = (1.0 - visible_width) / 2.0;
        Rect::from_min_max(pos2(inset, 0.0), pos2(1.0 - inset, 1.0))
    } else {
        let visible_height = image_aspect / rect_aspect;
        let inset = (1.0 - visible_height) / 2.0;
        Rect::from_min_max(pos2(0.0, inset), pos2(1.0, 1.0 - inset))
    };
    if shift_thumbnail {
        // Spotify's larger rendition lands about one thumbnail texel down
        // and right. Crop the preview's last row and column so it starts in
        // that same position and holds still when the full cover replaces it.
        uv.max -= uv.size() / 64.0;
    }
    egui::Image::new(texture)
        .uv(uv)
        .corner_radius(corner)
        .paint_at(ui, rect);
}

/// Match the desktop photo height while leaving the first controls on screen.
pub(super) fn banner_height(ui: &Ui, minimum: f32) -> f32 {
    let inner_w = ui.available_width();
    // The banner spans the clipped page, even on a capped content column.
    let width = ui.clip_rect().width().min(inner_w + 320.0);
    let height_limit = (ui.clip_rect().height() * 0.47).clamp(208.0, 558.0);
    (width * 0.33 - 12.0).max(minimum).min(height_limit)
}

pub(super) enum Banner {
    Artist,
    Playlist,
}

pub(super) fn paint_banner(
    app: &App,
    ui: &Ui,
    rect: Rect,
    url: Option<&str>,
    banner: Banner,
    wash: Option<super::Wash>,
) {
    let fallback = match banner {
        Banner::Artist => Icon::User,
        Banner::Playlist => Icon::Music,
    };
    let rect = rect
        .with_min_x(ui.clip_rect().left())
        .with_max_x(ui.clip_rect().right());
    paint_cover(
        ui,
        &app.palette,
        url,
        rect,
        0.0,
        fallback,
        Some(app.backend.art()),
    );
    // Keep the upper photograph clear and darken the title area. The last
    // few points sit below the white metadata even with the light theme.
    let split = rect.bottom() - (rect.height() * 0.60).min(246.0);
    let shade = Color32::from_black_alpha(140);
    paint_vertical_gradient(ui, rect.with_max_y(split), Color32::TRANSPARENT, shade);
    paint_vertical_gradient(
        ui,
        rect.with_min_y(split),
        shade,
        Color32::from_black_alpha(204),
    );

    // Artist photos end at a sharp edge. The colored wash starts below
    // the photograph. Only playlist artwork blends into that wash.
    let panel = app.palette.panel;
    let (top, bottom) = wash.unwrap_or((panel, panel));
    let edge = panel.blend(top.lerp_to_gamma(bottom, 0.5));
    let base = panel.blend(bottom);
    let actions = Rect::from_min_size(rect.left_bottom(), vec2(rect.width(), 170.0));
    if ui.is_rect_visible(actions) {
        paint_vertical_gradient(ui, actions, edge, base);
    }
    if matches!(banner, Banner::Playlist) && ui.is_rect_visible(rect) {
        let reach = if app.palette.dark {
            (rect.height() * 0.32).min(154.0)
        } else {
            23.0
        };
        let fade = rect.with_min_y(rect.bottom() - reach);
        paint_vertical_gradient(ui, fade, Color32::TRANSPARENT, edge);
    }
}

/// A soft drop shadow under a cover or card.
pub fn paint_shadow(ui: &Ui, palette: &Palette, rect: Rect, radius: f32) {
    if !palette.dark {
        return;
    }
    let shadow = egui::epaint::Shadow {
        offset: [0, 10],
        blur: 28,
        spread: 0,
        color: Color32::from_black_alpha(120),
    };
    ui.painter()
        .add(shadow.as_shape(rect, CornerRadius::same(radius as u8)));
}

/// Keep the gradient and its rounded end in one mesh. A separately painted
/// rectangle snaps and feathers its boundary, exposing a line of unshaded
/// pixels when the photo sits at a fractional scroll offset.
pub(super) fn cover_shade(ui: &Ui, rect: Rect, edge: Align, alpha: u8) {
    if rect.is_positive() && ui.is_rect_visible(rect) {
        ui.painter().add(egui::Shape::mesh(cover_shade_mesh(
            rect,
            edge,
            alpha,
            ui.pixels_per_point(),
        )));
    }
}

fn cover_shade_mesh(rect: Rect, edge: Align, alpha: u8, pixels_per_point: f32) -> egui::Mesh {
    // Match Image::paint_at, including at non-integer Windows display scales.
    let rect = rect.round_to_pixels(pixels_per_point);
    const STEPS: usize = 6;
    let radius = 8.0_f32.min(rect.width() * 0.5).min(rect.height() * 0.5);
    let mut mesh = egui::Mesh::default();
    mesh.vertices.reserve(2 * (STEPS + 2));
    mesh.indices.reserve(6 * (STEPS + 1));
    let mut row = |y, inset, color| {
        let n = mesh.vertices.len() as u32;
        mesh.colored_vertex(pos2(rect.left() + inset, y), color);
        mesh.colored_vertex(pos2(rect.right() - inset, y), color);
        if n >= 2 {
            mesh.add_triangle(n - 2, n - 1, n);
            mesh.add_triangle(n, n - 1, n + 1);
        }
    };
    let top = edge == Align::TOP;
    if !top {
        row(rect.top(), 0.0, Color32::TRANSPARENT);
    }
    for i in 0..=STEPS {
        let step = if top { i } else { STEPS - i };
        let angle = std::f32::consts::FRAC_PI_2 * step as f32 / STEPS as f32;
        let (sin, cos) = angle.sin_cos();
        let depth = radius * (1.0 - cos);
        let y = if top {
            rect.top() + depth
        } else {
            rect.bottom() - depth
        };
        row(y, radius * (1.0 - sin), Color32::from_black_alpha(alpha));
    }
    if top {
        row(rect.bottom(), 0.0, Color32::TRANSPARENT);
    }
    mesh
}

/// Fills `rect` with a vertical gradient from `top` to `bottom`.
pub fn paint_vertical_gradient(ui: &Ui, rect: Rect, top: Color32, bottom: Color32) {
    ui.painter().add(vertical_gradient(rect, top, bottom));
}

pub(super) fn paint_horizontal_gradient(ui: &Ui, rect: Rect, left: Color32, right: Color32) {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), left);
    mesh.colored_vertex(rect.right_top(), right);
    mesh.colored_vertex(rect.right_bottom(), right);
    mesh.colored_vertex(rect.left_bottom(), left);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    ui.painter().add(egui::Shape::mesh(mesh));
}

/// A gradient shape whose bounds can be set after laying out its content.
pub fn vertical_gradient(rect: Rect, top: Color32, bottom: Color32) -> egui::Shape {
    let mut mesh = egui::Mesh::default();
    mesh.colored_vertex(rect.left_top(), top);
    mesh.colored_vertex(rect.right_top(), top);
    mesh.colored_vertex(rect.right_bottom(), bottom);
    mesh.colored_vertex(rect.left_bottom(), bottom);
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    egui::Shape::mesh(mesh)
}

/// Lays out only the rows that intersect the visible area of the enclosing
/// scroll view. Every row must occupy exactly `row_height`.
pub fn virtual_rows(
    ui: &mut Ui,
    count: usize,
    row_height: f32,
    mut row: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let clip = ui.clip_rect();
    let start_y = ui.cursor().top();
    let width = ui.available_width();
    // Retain a neighbour on either side so Tab can focus it and scroll it in.
    let first = (((clip.top() - start_y) / row_height).floor().max(0.0) as usize)
        .min(count)
        .saturating_sub(1);
    let last = (((clip.bottom() - start_y) / row_height).ceil().max(0.0) as usize + 1).min(count);
    if first > 0 {
        ui.allocate_space(vec2(width, first as f32 * row_height));
    }
    for index in first..last {
        row(ui, index);
    }
    if last < count {
        ui.allocate_space(vec2(width, (count - last) as f32 * row_height));
    }
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// A wrapping grid of cards, laid out row by row so only visible cards are
/// measured and painted.
pub fn virtual_wrapped_cards(
    ui: &mut Ui,
    count: usize,
    card_height: f32,
    mut card: impl FnMut(&mut Ui, usize),
) {
    if count == 0 {
        return;
    }
    let spacing = CARD_GAP / 2.0;
    let row_width = ui.available_width().max(CARD_WIDTH);
    let cards_per_row = ((row_width + spacing) / (CARD_WIDTH + spacing))
        .floor()
        .max(1.0) as usize;
    let row_count = count.div_ceil(cards_per_row);
    // CARD_GAP is already in the row height. Do not also inherit item_spacing.y.
    let previous_spacing = ui.spacing().item_spacing;
    ui.spacing_mut().item_spacing.y = 0.0;
    let grid_id = ui.unique_id().with("virtual-card");
    virtual_rows(ui, row_count, card_height + CARD_GAP, |ui, row| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(spacing, CARD_GAP);
            let start = row * cards_per_row;
            let end = (start + cards_per_row).min(count);
            for index in start..end {
                ui.scope_builder(UiBuilder::new().scope_id(grid_id.with(index)), |ui| {
                    card(ui, index);
                });
            }
        });
        ui.allocate_space(vec2(row_width, CARD_GAP));
    });
    ui.spacing_mut().item_spacing = previous_spacing;
}

/// Asks for the next page when the user scrolls near the end of a list.
pub fn load_more_when_near_end(ui: &Ui, app: &mut App, page: Page, can_load: bool) {
    if !can_load {
        return;
    }
    let clip = ui.clip_rect();
    let cursor = ui.cursor().top();
    if cursor - clip.bottom() < 900.0 {
        app.actions.push(Action::LoadMore(page));
    }
}

/// One entry in a popup menu: a fastframe-ui menu row. Closes the menu
/// when chosen.
pub fn menu_item(ui: &mut MenuUi<'_>, palette: &Palette, icon: Option<Icon>, label: &str) -> bool {
    menu_item_enabled(ui, palette, icon, label, true)
}

pub fn menu_item_enabled(
    ui: &mut MenuUi<'_>,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
) -> bool {
    let mut item = MenuItem::new(label).disabled(!enabled);
    if let Some(icon) = icon {
        item = item.icon(icon.image(palette.secondary, 16.0));
    }
    ui.add(item).clicked() && enabled
}

/// One entry in a popup menu that opens a child submenu.
pub fn menu_submenu<R>(
    ui: &mut MenuUi<'_>,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    add_contents: impl FnOnce(&mut MenuUi<'_>) -> R,
) -> Option<R> {
    let mut item = MenuItem::new(label);
    if let Some(icon) = icon {
        item = item.icon(icon.image(palette.secondary, 16.0));
    }
    ui.submenu(item, add_contents).inner
}

pub fn menu_separator(ui: &mut MenuUi<'_>, _palette: &Palette) {
    ui.separator();
}

/// Draws `add` in a fastframe-ui menu that is already open, for tests
/// that read or click a menu's rows without opening it from a control.
#[cfg(any(test, feature = "demo"))]
pub fn open_menu<R>(ui: &mut Ui, add: impl FnOnce(&mut MenuUi<'_>) -> R) -> Option<R> {
    let trigger = ui.allocate_response(vec2(1.0, 1.0), Sense::click());
    fastframe_ui::Menu::new()
        .id(egui::Id::unique("spotifast-test-menu"))
        .default_open(true)
        .show(&trigger, add)
}

/// A submenu that holds a field to type in, with its contents in the
/// submenu's own `Ui`: a click inside it focuses the field or scrolls its
/// list instead of closing the menu.
fn menu_submenu_with_field<R>(
    ui: &mut MenuUi<'_>,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    add_contents: impl FnOnce(&mut Ui) -> R,
) -> Option<R> {
    menu_submenu(ui, palette, icon, label, |menu| add_contents(menu.ui()))
}

/// A row of a list drawn inside a menu but outside fastframe-ui's rows
/// (the playlist picker's scrolling, filterable list), in the menu's
/// geometry. Closes the menu when chosen.
pub fn picker_item(ui: &mut Ui, palette: &Palette, icon: Option<Icon>, label: &str) -> bool {
    menu_item_response(ui, palette, icon, label, true, false).1
}

/// The line between groups of [`picker_item`]s.
pub fn picker_separator(ui: &mut Ui, palette: &Palette) {
    let (rect, _) = ui.allocate_exact_size(vec2(ui.available_width(), 9.0), Sense::hover());
    ui.painter().hline(
        rect.x_range().shrink(6.0),
        rect.center().y,
        Stroke::new(1.0, palette.outline),
    );
}

/// A menu item that may be highlighted as the keyboard's choice, as the
/// pointer would highlight it. Returns its response and whether it was
/// clicked.
fn menu_item_response(
    ui: &mut Ui,
    palette: &Palette,
    icon: Option<Icon>,
    label: &str,
    enabled: bool,
    highlighted: bool,
) -> (egui::Response, bool) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(
        vec2(width, 28.0),
        if enabled {
            Sense::click()
        } else {
            Sense::hover()
        },
    );
    if ui.is_rect_visible(rect) {
        if (response.hovered() || highlighted) && enabled {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let color = if enabled { palette.text } else { palette.dim };
        let mut x = rect.left() + 10.0;
        if let Some(icon) = icon {
            let icon_rect =
                Rect::from_center_size(pos2(x + 8.0, rect.center().y), Vec2::splat(16.0));
            icon.image(
                if enabled {
                    palette.secondary
                } else {
                    palette.dim
                },
                16.0,
            )
            .paint_at(ui, icon_rect);
            x += 26.0;
        }
        // A playlist can be named a paragraph; the label ends at the menu's
        // edge instead of running past it.
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            color,
            (rect.right() - 10.0 - x).max(0.0),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(rect.right() - 10.0, rect.center().y + galley.size().y / 2.0),
        );
        ui.painter()
            .galley(crate::bidi::galley_pos(text_rect, &galley), galley, color);
    }
    response.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::Role::Button, enabled && ui.is_enabled(), label);
        if highlighted {
            info.selected = Some(true);
        }
        info
    });
    theme::focus_ring(ui, &response);
    if enabled {
        crate::autoscroll::row(ui, &response);
    }
    let clicked = enabled && response.clicked();
    if clicked {
        ui.close();
    }
    (response, clicked)
}

/// The frame of a popup that is not a menu (the device picker's panel),
/// in the menus' colours.
pub fn menu_frame(palette: &Palette) -> egui::Frame {
    egui::Frame::new()
        .fill(palette.overlay)
        .stroke(Stroke::new(1.0, palette.outline))
        .corner_radius(CornerRadius::same(theme::RADIUS))
        .inner_margin(egui::Margin::same(6))
        .shadow(egui::epaint::Shadow {
            offset: [0, 6],
            blur: 20,
            spread: 0,
            color: palette.shadow,
        })
}

/// Context menu for actions on selected tracks.
///
/// Tracks stay in table order rather than selection order.
pub fn picked_menu(
    ui: &mut MenuUi<'_>,
    app: &mut App,
    songs: &[PlayableItem],
    positions: &[u32],
    editable_playlist: Option<&(String, Option<String>)>,
) {
    let palette = app.palette;
    let locale = app.locale;
    ui.ui().set_min_width(220.0);
    ui.ui().set_max_width(300.0);
    let count = songs.len();
    let uris: Vec<String> = songs.iter().map(|item| item.uri().to_string()).collect();
    ui.label(
        ngettext(
            locale,
            // Translators: Keep {count} exactly as written. It becomes the number of selected songs.
            "{count} song",
            "{count} songs",
            count as u32,
        )
        .replace("{count}", &count.to_string()),
    );
    menu_separator(ui, &palette);
    // Local files queue only on this computer's player (#1002); the
    // others in the selection still go.
    let queueable = songs.iter().any(|item| app.can_queue(item.uri()));
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::SkipForward),
        &gettext(locale, "Play next"),
        app.queue_locally_reorderable() && queueable,
    ) {
        app.actions.push(Action::PlayNext {
            items: songs.to_vec(),
        });
    }
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::ListEnd),
        &gettext(locale, "Add to queue"),
        queueable,
    ) {
        app.actions.push(Action::QueueMany {
            songs: songs
                .iter()
                .map(|item| (item.uri().to_string(), item.name().to_string()))
                .collect(),
        });
    }
    // Set one explicit saved state for the full selection.
    let all_saved = uris.iter().all(|uri| app.is_saved(uri).unwrap_or(false));
    let (icon, text) = if all_saved {
        (
            Icon::HeartFilled,
            gettext(locale, "Remove from Liked Songs"),
        )
    } else {
        (Icon::Heart, gettext(locale, "Save to Liked Songs"))
    };
    if menu_item(ui, &palette, Some(icon), &text) {
        app.actions.push(Action::SetSavedMany {
            uris: uris.clone(),
            saved: !all_saved,
        });
    }
    // One entry covers the whole selection on both the unsorted context and
    // a sorted or filtered view. The caller only passes a playlist when
    // every picked row shares it.
    if let Some((playlist_id, _)) = editable_playlist
        && menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from this playlist"),
        )
    {
        app.actions.push(Action::RemoveFromPlaylist {
            playlist_id: playlist_id.clone(),
            uris: uris.clone(),
            positions: positions.to_vec(),
        });
    }
    add_to_playlist_menu(ui, app, songs);
}

#[derive(Clone)]
pub(super) struct PlaylistQuery(u64, String);

fn add_to_playlist_menu(ui: &mut MenuUi<'_>, app: &mut App, items: &[PlayableItem]) {
    let query_id = ui.ui().make_persistent_id("add-to-playlist-query");
    let palette = app.palette;
    let opened = menu_submenu_with_field(
        ui,
        &palette,
        Some(Icon::ListPlus),
        &gettext(app.locale, "Add to playlist"),
        |ui| {
            let frame = ui.ctx().cumulative_frame_nr();
            let previous = ui
                .data(|data| data.get_temp::<PlaylistQuery>(query_id))
                .filter(|PlaylistQuery(last_frame, _)| frame.saturating_sub(*last_frame) <= 1);
            let fresh = previous.is_none();
            let mut query = previous
                .map(|PlaylistQuery(_, query)| query)
                .unwrap_or_default();
            let field = playlist_picker(ui, app, items, &mut query, None);
            if fresh {
                field.request_focus();
            }
            ui.data_mut(|data| data.insert_temp(query_id, PlaylistQuery(frame, query)));
        },
    );
    if opened.is_none() {
        ui.ui()
            .data_mut(|data| data.remove::<PlaylistQuery>(query_id));
    }
}

/// The heart's choices while its menu is open: whether the playing song
/// stays in Liked Songs and which playlists should hold it. Nothing changes
/// until Done.
#[derive(Clone, Default)]
pub(crate) struct PlaylistChecks {
    /// The song the menu opened for.
    pub uri: String,
    pub liked: bool,
    /// The playlists known to hold the song when the menu opened.
    holding: std::collections::BTreeSet<String>,
    /// The playlists not read far enough to tell. Done never takes the song
    /// out of one, and adding to one first looks for it there.
    unread: std::collections::BTreeSet<String>,
    chosen: std::collections::BTreeSet<String>,
}

/// The mark at the end of a checklist row.
#[derive(Clone, Copy, PartialEq, Debug)]
pub(crate) enum Mark {
    Checked,
    Unchecked,
    /// Unchecked, though the playlist may already hold the song.
    Unknown,
}

impl PlaylistChecks {
    /// A liked song, with a check on each playlist known to hold it.
    pub(crate) fn new(app: &App, item: &PlayableItem) -> Self {
        let mut holding = std::collections::BTreeSet::new();
        let mut unread = std::collections::BTreeSet::new();
        for (id, _) in app.editable_playlists() {
            match app.local_playlist_duplicates(&id, std::slice::from_ref(item)) {
                Some(found) if found.is_empty() => {}
                Some(_) => {
                    holding.insert(id);
                }
                None => {
                    unread.insert(id);
                }
            }
        }
        Self {
            uri: item.uri().to_string(),
            liked: true,
            chosen: holding.clone(),
            holding,
            unread,
        }
    }

    pub(crate) fn mark(&self, id: &str) -> Mark {
        if self.chosen.contains(id) {
            Mark::Checked
        } else if self.unread.contains(id) {
            Mark::Unknown
        } else {
            Mark::Unchecked
        }
    }

    fn toggle(&mut self, id: &str) {
        if !self.chosen.remove(id) {
            self.chosen.insert(id.to_string());
        }
    }

    /// What Done asks of the playlists, as one action: `item` added to each
    /// newly checked one and taken out of each unchecked one that held it.
    /// None when no playlist changes.
    pub(crate) fn changes(&self, app: &App, item: &PlayableItem) -> Option<Action> {
        let mut add = Vec::new();
        let mut remove = Vec::new();
        for (id, name) in app.editable_playlists() {
            match (self.holding.contains(&id), self.chosen.contains(&id)) {
                (false, true) => add.push((id, name)),
                (true, false) => remove.push(id),
                _ => {}
            }
        }
        if add.is_empty() && remove.is_empty() {
            return None;
        }
        Some(Action::UpdatePlaylists {
            item: Box::new(item.clone()),
            add,
            remove,
        })
    }
}

/// Shared by single-item and selection menus. Filtering is local and keeps
/// the existing playlist edit permissions and library order. With `checks`,
/// as the heart's menu, Liked Songs leads the list and a click or Enter
/// checks a playlist instead of adding to it.
pub(crate) fn playlist_picker(
    ui: &mut Ui,
    app: &mut App,
    items: &[PlayableItem],
    query: &mut String,
    mut checks: Option<&mut PlaylistChecks>,
) -> egui::Response {
    let palette = app.palette;
    let locale = app.locale;
    // Leave room for the menu frame and the window margins on both sides.
    // The minimum Windows window at 250% zoom is 304 by 208 points.
    let screen = ui.ctx().content_rect().size();
    let inset = 32.0;
    let width = (screen.x - inset).clamp(1.0, 300.0);
    ui.set_width(width);
    let start_y = ui.cursor().top();
    let field_id = ui.make_persistent_id("playlist-filter");
    let highlight_id = ui.make_persistent_id("playlist-highlight");
    // Remember the actual playlist. The library may reorder or remove
    // entries while a menu is open, including on the frame Enter arrives.
    let frame = ui.ctx().cumulative_frame_nr();
    let previous = ui
        .data_mut(|data| data.remove_temp::<PickerChoice>(highlight_id))
        .filter(|choice| frame.saturating_sub(choice.frame) <= 1);
    let mut choice = previous.unwrap_or_default();
    let (down, up, enter) = if ui.memory(|memory| memory.has_focus(field_id)) {
        ui.input_mut(|input| {
            (
                input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowDown),
                input.count_and_consume_key(egui::Modifiers::NONE, egui::Key::ArrowUp),
                choice.playlist.is_some()
                    && input.consume_key(egui::Modifiers::NONE, egui::Key::Enter),
            )
        })
    } else {
        (0, 0, false)
    };
    let field = search_field(
        ui,
        &palette,
        locale,
        field_id,
        query,
        &gettext(locale, "Filter playlists"),
        width,
    );
    ui.add_space(4.0);
    if picker_item(
        ui,
        &palette,
        Some(Icon::Plus),
        &gettext(locale, "New playlist"),
    ) {
        app.actions.push(Action::ShowDialog(Dialog::CreatePlaylist {
            name: String::new(),
            public: false,
            add_uris: items
                .iter()
                .map(|item| item.uri().to_string())
                .collect::<Vec<_>>()
                .into(),
        }));
    }
    picker_separator(ui, &palette);
    let needle = query.trim().to_lowercase();
    // Borrow the matching library entries. Only the selected row needs
    // owned strings when an action leaves the picker.
    let matches: Vec<_> = app
        .editable_playlist_entries()
        .filter(|playlist| needle.is_empty() || playlist.name.to_lowercase().contains(&needle))
        .collect();
    let edited = *query != choice.query;
    let mut highlighted = if edited {
        crate::autoscroll::reset(ui, "filtered-playlists");
        (!needle.is_empty() && !matches.is_empty()).then_some(0)
    } else {
        choice
            .playlist
            .as_ref()
            .and_then(|id| matches.iter().position(|playlist| &playlist.id == id))
    };
    let moved = !edited && (down > 0 || up > 0);
    if moved && let Some(last) = matches.len().checked_sub(1) {
        for _ in 0..down {
            highlighted = Some(highlighted.map_or(0, |index| (index + 1).min(last)));
        }
        for _ in 0..up {
            highlighted = Some(highlighted.map_or(last, |index| index.saturating_sub(1)));
        }
    }
    let reveal = moved || (highlighted.is_some() && choice.index != highlighted);
    choice.index = highlighted;
    choice.frame = frame;
    choice.query.clone_from(query);
    if let Some(index) = highlighted {
        choice
            .playlist
            .get_or_insert_default()
            .clone_from(&matches[index].id);
    } else {
        choice.playlist = None;
    }
    ui.data_mut(|data| data.insert_temp(highlight_id, choice));
    let mut selected = highlighted.filter(|_| enter && !edited);
    let liked_row = |ui: &mut Ui, checks: &mut PlaylistChecks| {
        let (_, clicked) = picker_row(
            ui,
            &palette,
            |ui, rect| super::sidebar::liked_cover(ui, rect, 4.0),
            &gettext(locale, "Liked Songs"),
            false,
            Some(if checks.liked {
                Mark::Checked
            } else {
                Mark::Unchecked
            }),
        );
        if clicked {
            checks.liked = !checks.liked;
        }
    };
    // A tall picker pins Liked Songs above the playlist list. On short
    // screens let it scroll with the other rows so Done stays reachable.
    let footer = if checks.is_some() { 48.0 } else { 0.0 };
    let remaining = |ui: &Ui| screen.y - inset - footer - (ui.cursor().top() - start_y);
    let scroll_liked = remaining(ui) < 3.0 * PICKER_ROW_HEIGHT;
    if !scroll_liked && let Some(checks) = checks.as_deref_mut() {
        liked_row(ui, checks);
    }
    // Base the limit on the viewport, not last frame's filtered height.
    let list_height = remaining(ui).clamp(PICKER_ROW_HEIGHT, 320.0);
    let art = app.backend.art();
    crate::autoscroll::show(
        ui,
        "filtered-playlists",
        egui::ScrollArea::vertical()
            .max_height(list_height)
            .min_scrolled_height(list_height),
        egui::Vec2b::new(false, true),
        |ui| {
            if scroll_liked && let Some(checks) = checks.as_deref_mut() {
                liked_row(ui, checks);
            }
            if matches.is_empty() {
                theme::subtle(
                    ui,
                    &palette,
                    &if needle.is_empty() {
                        gettext(locale, "No editable playlists")
                    } else {
                        gettext(locale, "No matching playlists")
                    },
                );
            }
            for (index, playlist) in matches.iter().enumerate() {
                ui.push_id(&playlist.id, |ui| {
                    let chosen = highlighted == Some(index);
                    let (row, clicked) = picker_row(
                        ui,
                        &palette,
                        |ui, rect| {
                            paint_cover(
                                ui,
                                &palette,
                                playlist.cover_image(64),
                                rect,
                                4.0,
                                Icon::Music,
                                Some(art),
                            )
                        },
                        &playlist.name,
                        chosen,
                        checks.as_deref().map(|checks| checks.mark(&playlist.id)),
                    );
                    if chosen && reveal {
                        row.scroll_to_me(None);
                    }
                    if clicked {
                        selected = Some(index);
                    }
                });
            }
        },
    );
    if let Some(playlist) = selected.and_then(|index| matches.get(index)) {
        if let Some(checks) = checks {
            checks.toggle(&playlist.id);
        } else {
            let action = Action::AddToPlaylist {
                playlist_id: playlist.id.clone(),
                playlist_name: playlist.name.clone(),
                items: items.to_vec(),
            };
            app.actions.push(action);
            if enter {
                ui.close();
            }
        }
    }
    field
}

#[derive(Clone, Default)]
struct PickerChoice {
    frame: u64,
    query: String,
    playlist: Option<String>,
    index: Option<usize>,
}

const PICKER_ROW_HEIGHT: f32 = 36.0;

/// A playlist in the picker, with its cover. A row with a `mark` shows a
/// check that a click turns on or off, leaving the menu open; otherwise a
/// click closes the menu.
fn picker_row(
    ui: &mut Ui,
    palette: &Palette,
    cover: impl FnOnce(&Ui, Rect),
    label: &str,
    highlighted: bool,
    mark: Option<Mark>,
) -> (egui::Response, bool) {
    let width = ui.available_width();
    let (rect, response) = ui.allocate_exact_size(vec2(width, PICKER_ROW_HEIGHT), Sense::click());
    if ui.is_rect_visible(rect) {
        if response.hovered() || highlighted {
            ui.painter()
                .rect_filled(rect, CornerRadius::same(6), palette.surface_hover);
        }
        let cover_rect =
            Rect::from_center_size(pos2(rect.left() + 20.0, rect.center().y), Vec2::splat(28.0));
        cover(ui, cover_rect);
        let x = cover_rect.right() + 10.0;
        let right = rect.right() - if mark.is_some() { 36.0 } else { 10.0 };
        let galley = crate::bidi::layout(
            ui.painter(),
            label,
            theme::regular(13.5),
            palette.text,
            (right - x).max(0.0),
            1,
            Some(crate::bidi::ELLIPSIS),
        );
        let text_rect = Rect::from_min_max(
            pos2(x, rect.center().y - galley.size().y / 2.0),
            pos2(right, rect.center().y + galley.size().y / 2.0),
        );
        ui.painter().galley(
            crate::bidi::galley_pos(text_rect, &galley),
            galley,
            palette.text,
        );
        if let Some(mark) = mark {
            let center = pos2(rect.right() - 20.0, rect.center().y);
            match mark {
                Mark::Checked => {
                    ui.painter().circle_filled(center, 9.0, palette.accent);
                    Icon::Check
                        .image(palette.on_accent, 12.0)
                        .paint_at(ui, Rect::from_center_size(center, Vec2::splat(12.0)));
                }
                Mark::Unchecked => {
                    ui.painter()
                        .circle_stroke(center, 8.5, Stroke::new(1.5, palette.secondary));
                }
                Mark::Unknown => {
                    let faint = palette.secondary.gamma_multiply(0.4);
                    ui.painter()
                        .circle_stroke(center, 8.5, Stroke::new(1.5, faint));
                }
            }
        }
    }
    response.widget_info(|| match mark {
        Some(mark) => {
            let checked = mark == Mark::Checked;
            egui::WidgetInfo::selected(egui::Role::CheckBox, ui.is_enabled(), checked, label)
        }
        None => {
            let mut info = egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), label);
            if highlighted {
                info.selected = Some(true);
            }
            info
        }
    });
    theme::focus_ring(ui, &response);
    crate::autoscroll::row(ui, &response);
    let clicked = response.clicked();
    if clicked && mark.is_none() {
        ui.close();
    }
    (response, clicked)
}

pub fn item_menu(
    ui: &mut MenuUi<'_>,
    app: &mut App,
    item: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
) {
    item_menu_at(ui, app, item, context, index, None);
}

/// Local playback usually carries the podcast name without its Spotify ID.
/// Reuse the episode link resolver only on an explicit navigation action.
pub(super) fn episode_destination(show_id: Option<&str>, uri: &str) -> Option<Action> {
    if let Some(id) = show_id.filter(|id| crate::link::is_id(id)) {
        return Some(Action::Open(Page::Show(id.to_owned())));
    }
    uri.strip_prefix("spotify:episode:")
        .filter(|id| crate::link::is_id(id))
        .map(|_| Action::OpenLink(uri.to_owned()))
}

/// [`item_menu`] for a playlist row at `position`, so removing it removes
/// that copy of a song the list holds more than once.
fn item_menu_at(
    ui: &mut MenuUi<'_>,
    app: &mut App,
    item: &PlayableItem,
    context: Option<&RowContext>,
    index: Option<usize>,
    position: Option<u32>,
) {
    let palette = app.palette;
    let locale = app.locale;
    ui.ui().set_min_width(220.0);
    ui.ui().set_max_width(300.0);
    let uri = item.uri().to_string();
    let label = item.name().to_string();
    // A local file queues only on this computer's player (#1002).
    let queueable = app.can_queue(&uri);
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::SkipForward),
        &gettext(locale, "Play next"),
        app.queue_locally_reorderable() && queueable,
    ) {
        app.actions.push(Action::PlayNext {
            items: vec![item.clone()],
        });
    }
    if menu_item_enabled(
        ui,
        &palette,
        Some(Icon::ListEnd),
        &gettext(locale, "Add to queue"),
        queueable,
    ) {
        app.actions.push(Action::AddToQueue {
            uri: uri.clone(),
            label: label.clone(),
        });
    }
    // Only a song the user queued, and only on this computer's queue: the
    // context's rows play themselves, and no other queue can be rewritten.
    if let (Some(RowContext::Queue), Some(index)) = (context, index)
        && app.can_remove_from_queue(index)
        && menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from queue"),
        )
    {
        app.actions.push(Action::RemoveFromQueue {
            rows: vec![(index, uri.clone())],
        });
    }
    if item.is_track() {
        let saved = app.is_saved(&uri).unwrap_or(false);
        let (icon, text) = if saved {
            (
                Icon::HeartFilled,
                gettext(locale, "Remove from Liked Songs"),
            )
        } else {
            (Icon::Heart, gettext(locale, "Save to Liked Songs"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
        add_to_playlist_menu(ui, app, std::slice::from_ref(item));
    } else {
        let (icon, text) = if app.is_saved(&uri) == Some(true) {
            (Icon::CircleX, gettext(locale, "Remove from Your Library"))
        } else {
            (Icon::Bookmark, gettext(locale, "Save episode"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::ToggleSaved(uri.clone()));
        }
    }
    // Removal names the row's song and position, so it stays available on
    // a sorted or filtered view. Moves are positional, so they stay on the unsorted
    // context only, where screen positions match server positions.
    let editable = match context {
        Some(RowContext::Context {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, true)),
        Some(RowContext::View {
            editable_playlist: Some((playlist_id, _)),
            ..
        }) => Some((playlist_id, false)),
        _ => None,
    };
    if let Some((playlist_id, can_move)) = editable {
        if can_move && let Some(index) = index {
            if index > 0
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::ChevronUp),
                    &gettext(locale, "Move up"),
                )
            {
                app.actions.push(Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    from: index as u32,
                    to: index as u32 - 1,
                });
            }
            if menu_item(
                ui,
                &palette,
                Some(Icon::ChevronDown),
                &gettext(locale, "Move down"),
            ) {
                app.actions.push(Action::MoveInPlaylist {
                    playlist_id: playlist_id.clone(),
                    from: index as u32,
                    to: index as u32 + 2,
                });
            }
        }
        if menu_item(
            ui,
            &palette,
            Some(Icon::Minus),
            &gettext(locale, "Remove from this playlist"),
        ) {
            app.actions.push(Action::RemoveFromPlaylist {
                playlist_id: playlist_id.clone(),
                uris: vec![uri.clone()],
                positions: position.into_iter().collect(),
            });
        }
    }
    // Spotify's own mixes hide a song for this listener without removing
    // it from anyone's copy (#779).
    let hide_in = match context {
        Some(RowContext::Context { uri, .. }) => Some(uri),
        Some(RowContext::View { context_uri, .. }) => Some(context_uri),
        _ => None,
    }
    .filter(|playlist| item.is_track() && app.can_hide_in(playlist))
    .cloned();
    if let Some(playlist_uri) = hide_in {
        let hidden = app.hidden_in(&playlist_uri, &uri);
        let (icon, text) = if hidden {
            (Icon::Eye, gettext(locale, "Show in this playlist"))
        } else {
            (Icon::EyeOff, gettext(locale, "Hide in this playlist"))
        };
        if menu_item(ui, &palette, Some(icon), &text) {
            app.actions.push(Action::SetHiddenInPlaylist {
                playlist_uri,
                track_uri: uri.clone(),
                hidden: !hidden,
            });
        }
    }
    menu_separator(ui, &palette);
    match item {
        PlayableItem::Track(track) => {
            if menu_item(
                ui,
                &palette,
                Some(Icon::Radio),
                &gettext(locale, "Go to song radio"),
            ) {
                app.actions.push(Action::OpenSongRadio {
                    uri: uri.clone(),
                    track: Box::new(track.as_ref().clone()),
                });
            }
            let artists: Vec<&ArtistRef> = track
                .artists
                .iter()
                .filter(|artist| artist.id.is_some())
                .collect();
            if artists.len() == 1 {
                if menu_item(
                    ui,
                    &palette,
                    Some(Icon::User),
                    &gettext(locale, "Go to artist"),
                ) {
                    app.actions.push(Action::Open(Page::Artist(
                        artists[0].id.clone().unwrap_or_default(),
                    )));
                }
            } else if artists.len() > 1 {
                let label = gettext(locale, "Go to artist");
                menu_submenu(ui, &palette, Some(Icon::User), &label, |ui| {
                    ui.ui().set_min_width(200.0);
                    for artist in &artists {
                        if menu_item(ui, &palette, Some(Icon::User), &artist.name) {
                            app.actions.push(Action::Open(Page::Artist(
                                artist.id.clone().unwrap_or_default(),
                            )));
                        }
                    }
                });
            }
            if let Some(album) = &track.album
                && !album.id.is_empty()
                && menu_item(
                    ui,
                    &palette,
                    Some(Icon::Disc),
                    &gettext(locale, "Go to album"),
                )
            {
                app.actions
                    .push(Action::Open(Page::Album(album.id.clone())));
            }
        }
        PlayableItem::Episode(episode) => {
            if let Some(action) = episode_destination(
                episode.show.as_ref().map(|show| show.id.as_str()),
                &episode.uri,
            ) && menu_item(
                ui,
                &palette,
                Some(Icon::Mic),
                &gettext(locale, "Go to podcast"),
            ) {
                app.actions.push(action);
            }
        }
    }
    menu_separator(ui, &palette);
    if menu_item(
        ui,
        &palette,
        Some(Icon::Copy),
        &gettext(locale, "Copy link"),
    ) {
        app.actions.push(Action::CopyLink(uri.clone()));
    }
    if let PlayableItem::Track(track) = item {
        let artists = track.artist_names();
        let has_title = !track.name.is_empty();
        let has_artists = !artists.is_empty();
        if has_title || has_artists {
            menu_submenu(
                ui,
                &palette,
                Some(Icon::Copy),
                &gettext(locale, "Copy details"),
                |ui| {
                    ui.ui().set_min_width(200.0);
                    ui.ui().set_max_width(300.0);
                    if has_title && menu_item(ui, &palette, None, &gettext(locale, "Song title")) {
                        app.actions.push(Action::CopyText(track.name.clone()));
                    }
                    if has_artists && menu_item(ui, &palette, None, &gettext(locale, "Artist")) {
                        app.actions.push(Action::CopyText(artists.clone()));
                    }
                    if has_title
                        && has_artists
                        && menu_item(
                            ui,
                            &palette,
                            None,
                            &gettext(locale, "Artist and song title"),
                        )
                    {
                        app.actions
                            .push(Action::CopyText(format!("{artists} - {}", track.name)));
                    }
                },
            );
        }
    }
    if menu_item(
        ui,
        &palette,
        Some(Icon::ExternalLink),
        &gettext(locale, "Open in Spotify"),
    ) {
        app.actions.push(Action::OpenInSpotify(uri));
    }
}

/// Menu for a context (playlist, album, artist, show).
pub fn context_menu_items(
    ui: &mut MenuUi<'_>,
    app: &mut App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
) {
    let actions = context_menu_actions(ui, app, uri, name, owned_playlist);
    app.actions.extend(actions);
}

/// Collect commands while a card borrows its metadata from the app.
pub(super) fn context_menu_actions(
    ui: &mut MenuUi<'_>,
    app: &App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
) -> Vec<Action> {
    card_actions(ui, app, uri, name, owned_playlist, true, None)
}

pub(super) fn profile_card_actions(
    ui: &mut MenuUi<'_>,
    app: &App,
    playlist: &Playlist,
) -> Vec<Action> {
    // The profile shelf can omit the description and privacy settings.
    // Never open the editor with empty defaults for an incomplete card.
    let owned = app
        .user_id()
        .filter(|owner| playlist.owned_by(owner))
        .map(|owner| {
            app.playlist_pages
                .get(&playlist.id)
                .and_then(|page| page.playlist.get())
                .or_else(|| app.known_playlist(&playlist.id))
                .filter(|full| {
                    full.owned_by(owner) && full.description.is_some() && full.public.is_some()
                })
                .unwrap_or(playlist)
        });
    let can_edit = owned.is_some_and(|p| p.description.is_some() && p.public.is_some());
    card_actions(
        ui,
        app,
        &playlist.uri,
        &playlist.name,
        owned,
        can_edit,
        None,
    )
}

pub(super) fn artist_playlist_actions(
    ui: &mut MenuUi<'_>,
    app: &App,
    id: &str,
    card: &crate::session_reads::ArtistPlaylist,
) -> Vec<Action> {
    if let Some(full) = app.known_playlist(id)
        && full.owner.profile_id().is_some()
    {
        return profile_card_actions(ui, app, full);
    }
    // A curator URI is enough for navigation, never for edit or delete permissions.
    card_actions(
        ui,
        app,
        &card.uri,
        &card.name,
        None,
        false,
        card.owner_id.as_deref(),
    )
}

fn card_actions(
    ui: &mut MenuUi<'_>,
    app: &App,
    uri: &str,
    name: &str,
    owned_playlist: Option<&Playlist>,
    can_edit: bool,
    owner_hint: Option<&str>,
) -> Vec<Action> {
    let mut actions = Vec::new();
    let palette = app.palette;
    let locale = app.locale;
    ui.ui().set_min_width(200.0);
    ui.ui().set_max_width(300.0);
    let kind = util::uri_kind(uri).unwrap_or("");
    if menu_item(ui, &palette, Some(Icon::Play), &gettext(locale, "Play")) {
        actions.push(Action::PlayContext {
            uri: uri.to_string(),
            offset_uri: None,
            offset_index: None,
        });
    }
    if kind != "artist"
        && menu_item(
            ui,
            &palette,
            Some(Icon::Shuffle),
            &gettext(locale, "Shuffle play"),
        )
    {
        actions.push(Action::ShufflePlay(uri.to_string()));
    }
    if kind == "album"
        && menu_item(
            ui,
            &palette,
            Some(Icon::ListEnd),
            &gettext(locale, "Add to queue"),
        )
    {
        actions.push(Action::AddToQueue {
            uri: uri.to_string(),
            label: name.to_string(),
        });
    }
    let saved = app.is_saved(uri).unwrap_or(false);
    let (icon, text) = match (kind, saved) {
        ("artist", true) => (Icon::CircleX, pgettext(locale, "artist", "Unfollow")),
        ("artist", false) => (Icon::CirclePlus, pgettext(locale, "artist", "Follow")),
        (_, true) => (Icon::CircleX, gettext(locale, "Remove from Your Library")),
        (_, false) => (Icon::CirclePlus, gettext(locale, "Add to Your Library")),
    };
    if owned_playlist.is_none() && menu_item(ui, &palette, Some(icon), &text) {
        actions.push(Action::ToggleSaved(uri.to_string()));
    }
    if let Some(playlist) = owned_playlist {
        if can_edit
            && menu_item(
                ui,
                &palette,
                Some(Icon::Pencil),
                &gettext(locale, "Edit details"),
            )
        {
            actions.push(Action::ShowDialog(Dialog::EditPlaylist {
                cover: Default::default(),
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                description: playlist
                    .description
                    .as_deref()
                    .map(util::strip_html)
                    .unwrap_or_default(),
                public: playlist.public,
            }));
        }
        if menu_item(ui, &palette, Some(Icon::Trash), &gettext(locale, "Delete")) {
            actions.push(Action::ShowDialog(Dialog::ConfirmDeletePlaylist {
                id: playlist.id.clone(),
                name: playlist.name.clone(),
                owned: true,
            }));
        }
    }
    menu_separator(ui, &palette);
    if let Some(id) = uri
        .strip_prefix("spotify:playlist:")
        .filter(|id| crate::link::is_id(id))
    {
        let owner = owned_playlist
            .into_iter()
            .chain(
                app.playlist_pages
                    .get(id)
                    .and_then(|page| page.playlist.get()),
            )
            .chain(app.known_playlist(id))
            .chain(
                app.profile_page
                    .iter()
                    .flat_map(|profile| &profile.playlists.items),
            )
            .filter(|playlist| playlist.id == id && playlist.uri == uri)
            .find_map(|playlist| playlist.owner.profile_id())
            .or_else(|| owner_hint.map(std::borrow::Cow::Borrowed));
        let target = match owner {
            Some(owner) if matches!(app.page(), Page::User(current) if current == owner.as_ref()) => {
                None
            }
            Some(owner) => Some(Action::Open(Page::User(owner.into_owned()))),
            None if app.user.is_some() && app.network_reachable && !app.offline => {
                Some(Action::OpenPlaylistOwner(id.to_owned()))
            }
            None => None,
        };
        if let Some(action) = target
            && menu_item(
                ui,
                &palette,
                Some(Icon::User),
                &gettext(locale, "View owner’s profile"),
            )
        {
            actions.push(action);
        }
    }
    let radio = match kind {
        "playlist" => Some(gettext(locale, "Go to playlist radio")),
        "album" => Some(gettext(locale, "Go to album radio")),
        "artist" => Some(gettext(locale, "Go to artist radio")),
        _ => None,
    };
    if let Some(label) = radio
        && util::station_uri(uri).is_some()
        && menu_item(ui, &palette, Some(Icon::Radio), &label)
    {
        actions.push(Action::Open(Page::Radio(uri.to_string())));
    }
    if menu_item(
        ui,
        &palette,
        Some(Icon::Copy),
        &gettext(locale, "Copy link"),
    ) {
        actions.push(Action::CopyLink(uri.to_string()));
    }
    if menu_item(
        ui,
        &palette,
        Some(Icon::ExternalLink),
        &gettext(locale, "Open in Spotify"),
    ) {
        actions.push(Action::OpenInSpotify(uri.to_string()));
    }
    actions
}

/// Hiding affects only this playlist, including its filtered and sorted views.
pub(crate) fn playable_in(app: &App, item: &PlayableItem, context: Option<&str>) -> bool {
    app.row_playable(item)
        && !context.is_some_and(
            |uri| matches!(item, PlayableItem::Track(track) if app.hidden_in(uri, &track.uri)),
        )
}

/// Whether a row can start playback through Spotify. Unknown availability
/// remains playable, while local files and missing entries cannot be requested.
pub(crate) fn row_playable(item: &PlayableItem) -> bool {
    !item.uri().is_empty()
        && !item.uri().starts_with("spotify:local:")
        && !matches!(item, PlayableItem::Track(track)
            if track.is_local || track.is_playable == Some(false))
}

/// Describes one row of a track table.
pub struct TrackRow<'a> {
    pub index: usize,
    pub number: Option<usize>,
    pub item: &'a PlayableItem,
    pub context: &'a RowContext,
    pub show_cover: bool,
    pub show_album: bool,
    pub added_at: Option<&'a str>,
    /// Who put the song here, on playlists made together.
    pub added_by: Option<&'a str>,
    pub show_added_by: bool,
    /// Spotify's play count for the song, on album pages and an artist's
    /// popular songs once the counts arrived.
    pub show_plays: bool,
    pub compact: bool,
    /// One line for the name and the artists in a shorter row without the
    /// cover: the compact track list. `compact` stays the queue's narrow row.
    pub thin: bool,
    /// Vertical offset while rows part around the slot a dragged row
    /// would land in; 0.0 everywhere else.
    pub shift: f32,
    /// Whether this row is one of the picked-out ones.
    pub picked: bool,
    /// Every picked-out song in this table, in the order they sit in it, so
    /// the menu can update a destination playlist before Spotify answers.
    /// Empty where a list does not offer picking.
    pub picked_songs: &'a [PlayableItem],
    /// The playlist position of each of `picked_songs`, when the list is a
    /// playlist that knows them; empty otherwise.
    pub picked_positions: &'a [u32],
    /// This row's position in its playlist, whatever the view's order.
    pub position: Option<u32>,
}

/// Draw each credited artist separately so its Spotify id remains clickable.
pub(crate) fn artist_links(
    ui: &mut (impl Flow + ?Sized),
    app: &mut App,
    artists: &[ArtistRef],
    font: egui::FontId,
    color: Color32,
) -> bool {
    let spacing = ui.spacing_x();
    let mut clicked = false;
    ui.set_spacing_x(0.0);
    for (index, artist) in artists.iter().enumerate() {
        if index > 0 {
            // Reserve room for the separator and at least an ellipsis.
            // Zero-width labels would still take focus and push later controls out.
            if ui.available_width() < font.size * 1.6 {
                break;
            }
            ui.text(", ", font.clone(), color);
        }
        // egui advances the cursor with the spacing of the widget just
        // drawn. The final artist needs the surrounding gap before the
        // next metadata separator, while commas between artists stay snug.
        if index + 1 == artists.len() {
            ui.set_spacing_x(spacing);
        }
        if let Some(id) = artist.id.as_ref().filter(|id| !id.is_empty()) {
            if ui.link(&artist.name, font.clone(), color).clicked() {
                app.actions.push(Action::Open(Page::Artist(id.clone())));
                clicked = true;
            }
        } else {
            ui.text(&artist.name, font.clone(), color);
        }
    }
    ui.set_spacing_x(spacing);
    clicked
}

/// Column widths of the track table, computed from the available width.
struct Columns {
    number: f32,
    cover: f32,
    album: f32,
    added_by: f32,
    added: f32,
    plays: f32,
    heart: f32,
    duration: f32,
    more: f32,
}

/// The play count column's width, in rows and in the header alike.
const PLAYS_WIDTH: f32 = 120.0;

/// Whether a list `width` wide has room for play counts.
fn plays_fit(width: f32) -> bool {
    width > 560.0
}

fn columns(width: f32, row: &TrackRow<'_>) -> Columns {
    let extra_wide = width > 920.0;
    let wide = width > 760.0;
    let medium = width > 560.0;
    Columns {
        number: if row.compact { 0.0 } else { 44.0 },
        cover: if row.show_cover {
            if row.compact { 44.0 } else { 52.0 }
        } else {
            0.0
        },
        album: if row.show_album && medium {
            (width * 0.28).clamp(140.0, 360.0)
        } else {
            0.0
        },
        added_by: if row.show_added_by && extra_wide {
            130.0
        } else {
            0.0
        },
        added: if row.added_at.is_some() && wide {
            120.0
        } else {
            0.0
        },
        plays: if row.show_plays && !row.compact && plays_fit(width) {
            PLAYS_WIDTH
        } else {
            0.0
        },
        heart: if row.compact { 0.0 } else { 36.0 },
        duration: if row.compact { 44.0 } else { 56.0 },
        more: if row.compact { 0.0 } else { 36.0 },
    }
}

/// Draws one song in a list.
///
/// Returns the selection behavior for a row-body click. The caller supplies
/// the display index because sorting and filtering change row positions.
pub fn track_row(ui: &mut Ui, app: &mut App, row: TrackRow<'_>) -> Option<RowPick> {
    track_row_response(ui, app, row).1
}

/// Also exposes the row body so a collection can navigate between whole songs.
pub(crate) fn track_row_response(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
) -> (egui::Response, Option<RowPick>) {
    // Virtual lists reuse the visible slots as they scroll. Keep focus and
    // accessibility actions attached to the song and its occurrence instead.
    // Now playing and Next up can both contain the same song at index zero.
    // Their actions have different meanings, so they must not share an ID.
    let id = ui.unique_id().with((
        "track-row",
        std::mem::discriminant(row.context),
        row.item.uri(),
        // Playback can omit unavailable rows; the displayed occurrence keeps
        // a distinct identity even when playback positions are compacted.
        row.number
            .map(|number| number.saturating_sub(1))
            .unwrap_or(row.index),
    ));
    track_row_contents(ui, app, row, &mut ScopeIds::new(id))
}

/// The ids a scope with the id `scope` would hand out, for widgets drawn
/// straight into its parent: a song row drew into a scope of its own,
/// and a Ui per row cost more than the row. The row takes its place as
/// the scope did (one id of the parent's) and its widgets keep the ids
/// the scope gave them.
struct ScopeIds {
    scope: egui::Id,
    next: u64,
}

impl ScopeIds {
    fn new(scope: egui::Id) -> Self {
        Self {
            scope,
            next: scope.value().wrapping_add(1),
        }
    }

    /// The scope's next automatic id, as `Ui::next_auto_id`: the row's,
    /// and those of the title and album cells, which once made child Uis
    /// and took one each.
    fn next(&mut self) -> egui::Id {
        let id = egui::Id::unique(self.next);
        self.next = self.next.wrapping_add(1);
        id
    }

    /// The id of the button the scope's next `new_child` would have held
    /// first, for a button drawn in its cell without that child: it keeps
    /// the id it had.
    fn button_in_child(&mut self) -> egui::Id {
        egui::Id::unique(self.child().value().wrapping_add(1))
    }

    /// The id the scope's next `new_child` would have had, for a child Ui
    /// the row still makes: its widgets keep their ids.
    fn child(&mut self) -> egui::Id {
        let id = self.scope.with(egui::IdSalt::new("child")).with(self.next);
        self.next = self.next.wrapping_add(1);
        id
    }
}

/// A child Ui over `rect` with its content centred, as a cell holds a
/// button or a spinner; `id`, when given, is the id it had as a child
/// of a song row's scope.
fn cell_child(ui: &mut Ui, rect: Rect, id: Option<egui::Id>) -> Ui {
    let builder = UiBuilder::new()
        .max_rect(rect)
        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight));
    ui.new_child(match id {
        Some(id) => builder.scope_id(id),
        None => builder,
    })
}

fn track_row_contents(
    ui: &mut Ui,
    app: &mut App,
    row: TrackRow<'_>,
    ids: &mut ScopeIds,
) -> (egui::Response, Option<RowPick>) {
    let palette = app.palette;
    let row_height = if row.thin {
        theme::THIN_ROW_HEIGHT
    } else if row.compact {
        theme::COMPACT_ROW_HEIGHT
    } else {
        theme::ROW_HEIGHT
    };
    let width = ui.available_width();
    // As `allocate_exact_size` in the scope: the parent's one id for the
    // space, the scope's first for the row.
    let size = vec2(width, row_height);
    let (_, space) = ui.allocate_space(size);
    let mut response = ui.interact(space, ids.next(), Sense::click_and_drag());
    response.set_intrinsic_size(size);
    let rect = ui.layout().align_size_within_rect(size, response.rect);
    let rect = rect.translate(vec2(0.0, row.shift));
    row_widget_info(ui, app, &row, &response);
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let cols = columns(width, &row);
    // The cells' child Uis each took one of the list's automatic ids: a
    // spinner still does, and the Like and More cells' ids stay taken. A row
    // takes as many whether it shows or not, and whether a spinner shows,
    // so a widget after the rows keeps its id as they scroll and start.
    let spinner_slot = cols.number > 0.0 || cols.cover > 0.0;
    let slots = usize::from(spinner_slot)
        + usize::from(cols.heart > 0.0 && row.item.is_track())
        + usize::from(cols.more > 0.0);
    if !ui.is_rect_visible(rect) && !response.has_focus() && !response.clicked() {
        ui.skip_ahead_auto_ids(slots);
        return (response, None);
    }
    // Start a sidebar drag only after egui's drag threshold.
    start_row_drag(ui, app, &row, &response);
    let look = row_look(ui, app, &row, rect, &response);
    paint_row_fill(ui, &palette, rect, row.picked, look.hovered, true);
    // The row highlight also shows keyboard focus. Do not add an outline
    // when a mouse click gives the row focus for arrow-key navigation.
    // Without a spinner its id stays taken all the same (`slots`), as do
    // the Like and More cells'.
    ui.skip_ahead_auto_ids(slots - usize::from(spinner_slot && look.pending));
    let mut x = rect.left() + 8.0;

    // Number / play.
    if cols.number > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.number, row_height));
        let spinner = look.pending.then(|| ids.child());
        number_cell(ui, app, &row, &look, cell, spinner);
        x += cols.number;
    }
    // Cover.
    if cols.cover > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.cover, row_height));
        let play = cols.number == 0.0;
        let spinner = (play && look.pending).then(|| ids.child());
        cover_cell(ui, app, &row, &look, cell, play, spinner);
        x += cols.cover;
    }
    let right_fixed = cols.heart + cols.duration + cols.more + 8.0;
    let text_right =
        rect.right() - right_fixed - cols.plays - cols.added - cols.added_by - cols.album;
    let title_rect = Rect::from_min_max(
        pos2(x, rect.top()),
        pos2((text_right - 12.0).max(x), rect.bottom()),
    );
    let id = ids.next();
    title_cell(ui, id, app, &row, &look, title_rect, cols.added == 0.0);
    x = text_right;

    // Album.
    if cols.album > 0.0 {
        let cell = Rect::from_min_max(
            pos2(x, rect.top()),
            pos2(x + cols.album - 12.0, rect.bottom()),
        );
        let id = ids.next();
        album_cell(ui, id, app, &row, &look, cell);
        x += cols.album;
    }
    // Added by.
    if cols.added_by > 0.0 {
        let cell = Rect::from_min_max(
            pos2(x, rect.top()),
            pos2(x + cols.added_by - 12.0, rect.bottom()),
        );
        added_by_cell(ui, &palette, &row, cell);
        x += cols.added_by;
    }
    // Date added.
    if cols.added > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.added, row_height));
        added_cell(ui, app, &row, cell);
        x += cols.added;
    }
    // Plays.
    if cols.plays > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.plays, row_height));
        plays_cell(ui, app, &row, cell);
        x += cols.plays;
    }

    // Heart.
    if cols.heart > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.heart, row_height));
        if row.item.is_track() {
            let id = ids.button_in_child();
            heart_cell(ui, app, &row, &look, cell, id);
        }
        x += cols.heart;
    }

    // Duration.
    let duration_rect = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.duration, row_height));
    duration_cell(ui, &palette, &row, duration_rect);
    x += cols.duration;

    // More.
    let menu_id = ids.scope.with(("row-menu", row.index));
    if cols.more > 0.0 {
        let cell = Rect::from_min_size(pos2(x, rect.top()), vec2(cols.more, row_height));
        let id = ids.button_in_child();
        more_cell(ui, app, &row, &look, cell, menu_id, id);
    }

    // Row interactions. The cell that holds the play control: the number
    // column when there is one, the cover when there is not.
    let control = if cols.number > 0.0 {
        Some(cols.number)
    } else if cols.cover > 0.0 {
        Some(cols.cover)
    } else {
        None
    }
    .map(|width| Rect::from_min_size(pos2(rect.left() + 8.0, rect.top()), vec2(width, row_height)));
    let pick = row_clicks(ui, app, &row, &look, &response, control);
    crate::autoscroll::row(ui, &response);
    (response, pick)
}

/// How a song row draws this frame: whether it plays, waits to play or
/// cannot play, and whether the pointer or the keyboard is on it.
#[derive(Clone, Copy, Debug)]
pub(crate) struct RowLook {
    pub unavailable: bool,
    pub is_current: bool,
    pub pending: bool,
    pub playing: bool,
    pub hovered: bool,
}

/// What a song row at `rect`, sensing with `response`, shows about playback.
pub(crate) fn row_look(
    ui: &Ui,
    app: &App,
    row: &TrackRow<'_>,
    rect: Rect,
    response: &egui::Response,
) -> RowLook {
    // A queue row is a position, not the song itself: the same song can
    // sit in the queue while it plays (a repeat wrapping around, a song
    // queued twice), and only the Now playing row is the playing one.
    // A song started from one of its copies in this list marks that copy
    // alone: the others are other places in the list.
    let played_copy = app.row_is_played_copy(row.context, row.index, row.item.uri());
    let is_current = !matches!(row.context, RowContext::Queue)
        && played_copy
        && app
            .current_track_uri()
            .is_some_and(|uri| uri == row.item.uri());
    RowLook {
        unavailable: !playable_in(app, row.item, row.context.source_uri()),
        is_current,
        pending: played_copy && app.play_pending(row.item.uri()),
        playing: is_current && app.believed_playing(),
        hovered: ui.is_enabled() && (ui.rect_contains_pointer(rect) || response.has_focus()),
    }
}

/// Names the row for assistive technology: the song it plays.
pub(crate) fn row_widget_info(ui: &Ui, app: &App, row: &TrackRow<'_>, response: &egui::Response) {
    let unavailable = !playable_in(app, row.item, row.context.source_uri());
    response.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            ui.is_enabled() && !unavailable,
            row.picked,
            row_label(app.locale, row.item),
        )
    });
}

/// What a screen reader calls a song row: the song it plays.
pub(crate) fn row_label(locale: Locale, item: &PlayableItem) -> String {
    gettext(
        locale,
        // Translators: {title} is a song or episode name, {subtitle} its artists or podcast.
        "Play {title}, {subtitle}",
    )
    .replace("{title}", item.name())
    .replace("{subtitle}", &item.subtitle())
}

/// Paints a picked row's fill, and a hovered one's when `hover` asks for
/// it (a table that paints its own hovered rows does not).
pub(crate) fn paint_row_fill(
    ui: &Ui,
    palette: &Palette,
    rect: Rect,
    picked: bool,
    hovered: bool,
    hover: bool,
) {
    if picked {
        // Keep the existing translucent selection, using a neutral palette
        // color so selecting a song does not mark it as playing.
        ui.painter().rect_filled(
            rect,
            CornerRadius::same(6),
            palette
                .secondary
                .gamma_multiply(if hovered { 0.30 } else { 0.20 }),
        );
    } else if hovered && hover {
        ui.painter()
            .rect_filled(rect, CornerRadius::same(6), row_hover_fill(palette));
    }
}

/// A hovered song row's fill.
pub(crate) fn row_hover_fill(palette: &Palette) -> Color32 {
    palette
        .surface_hover
        .gamma_multiply(if palette.dark { 0.7 } else { 1.0 })
}

/// Starts dragging the row's song, or the picked songs when the row is
/// one of them, once the drag passes egui's threshold.
pub(crate) fn start_row_drag(ui: &Ui, app: &App, row: &TrackRow<'_>, response: &egui::Response) {
    if ui.is_enabled() {
        set_row_drag(ui.ctx(), app, row, response);
    }
}

/// Puts the row's song, or the picked songs when the row is one of them,
/// in egui's drag and drop, once `response` starts a drag with the
/// primary button: what a song row drags, wherever it is drawn.
pub(crate) fn set_row_drag(
    ctx: &egui::Context,
    app: &App,
    row: &TrackRow<'_>,
    response: &egui::Response,
) {
    if !(row.item.is_track() && response.drag_started_by(egui::PointerButton::Primary)) {
        return;
    }
    let items = dragged_items(row.item, row.picked, row.picked_songs);
    let source_playlist = match row.context {
        RowContext::Context {
            editable_playlist: Some((id, _)),
            ..
        } => Some(id.clone()),
        _ => None,
    };
    // Keep the source index for moves within an editable playlist, or
    // within the manually queued section while it can be rewritten.
    let from = (items.len() == 1)
        .then(|| match row.context {
            RowContext::Context {
                editable_playlist: Some((id, _)),
                ..
            } => Some((id.clone(), row.index as u32)),
            RowContext::Queue
                if row.index < app.queued_rows_len() && app.queue_locally_reorderable() =>
            {
                Some(("queue".to_string(), row.index as u32))
            }
            _ => None,
        })
        .flatten();
    let preview = items.first().unwrap_or(row.item);
    egui::DragAndDrop::set_payload(
        ctx,
        DragTrack {
            title: preview.name().to_string(),
            image: app.item_image(preview, 64),
            items,
            from,
            source_playlist,
        },
    );
}

/// The number cell: the row's number, or the play control under the
/// pointer, the playing bars, or the spinner while it starts.
/// `spinner` names the spinner's Ui, as `cell_child`.
pub(crate) fn number_cell(
    ui: &mut Ui,
    app: &App,
    row: &TrackRow<'_>,
    look: &RowLook,
    cell: Rect,
    spinner: Option<egui::Id>,
) {
    let palette = app.palette;
    if look.pending {
        let mut child = cell_child(ui, cell, spinner);
        theme::spinner(&mut child, 16.0, palette.accent);
    } else if look.hovered && !look.unavailable {
        let icon = if look.playing {
            Icon::PauseFilled
        } else {
            Icon::PlayFilled
        };
        theme::paint_icon(ui, icon, cell, 14.0, palette.text);
    } else if look.playing {
        theme::paint_icon(ui, Icon::AudioLines, cell, 16.0, palette.accent);
    } else {
        let color = if look.is_current {
            palette.accent
        } else {
            palette.secondary
        };
        let label = row.number.unwrap_or(row.index + 1).to_string();
        ui.painter().text(
            cell.center(),
            egui::Align2::CENTER_CENTER,
            label,
            theme::regular(14.0),
            color,
        );
    }
}

/// The cover cell, starting at `cell`'s left. Without a number column
/// (`play`) the cover carries the play control: hover shows it, a click
/// uses it, and what plays shows there.
/// A song row's cover, in points.
pub(crate) const COVER_SIZE: f32 = 40.0;

pub(crate) fn cover_cell(
    ui: &mut Ui,
    app: &App,
    row: &TrackRow<'_>,
    look: &RowLook,
    cell: Rect,
    play: bool,
    spinner: Option<egui::Id>,
) {
    let palette = app.palette;
    let size = if row.compact { 36.0 } else { COVER_SIZE };
    let cover_rect = Rect::from_center_size(
        pos2(cell.left() + size / 2.0 + 2.0, cell.center().y),
        Vec2::splat(size),
    );
    paint_cover(
        ui,
        &palette,
        app.item_image(row.item, app.art_px(size)).as_deref(),
        cover_rect,
        4.0,
        if row.item.is_track() {
            Icon::Music
        } else {
            Icon::Mic
        },
        Some(app.backend.art()),
    );
    if play {
        let painter = ui.painter().clone();
        let scrim = |alpha: u8| {
            painter.rect_filled(
                cover_rect,
                CornerRadius::same(4),
                Color32::from_black_alpha(alpha),
            );
        };
        if look.pending {
            scrim(140);
            let mut child = cell_child(ui, cover_rect, spinner);
            theme::spinner(&mut child, 16.0, Color32::WHITE);
        } else if look.hovered && !look.unavailable {
            scrim(140);
            let icon = if look.playing {
                Icon::PauseFilled
            } else {
                Icon::PlayFilled
            };
            theme::paint_icon(ui, icon, cover_rect, 16.0, Color32::WHITE);
        } else if look.playing {
            scrim(110);
            theme::paint_icon(ui, Icon::AudioLines, cover_rect, 16.0, palette.accent);
        }
    }
}

/// The date a song was added, after its artists, where the list has no
/// column for it.
fn inline_added(line: &mut Line<'_>, palette: &Palette, locale: Locale, added: &str) {
    if line.available_width() <= 0.0 {
        return;
    }
    line.text(
        "•",
        theme::regular(12.0),
        palette.secondary.gamma_multiply(0.6),
    );
    if line.available_width() > 0.0 {
        let (label, next_change) = util::relative_date_label(locale, added, jiff::Timestamp::now());
        let response = line.text(&label, theme::regular(12.0), palette.secondary);
        if let Some(wait) = next_change
            && line.ui().is_rect_visible(response.rect)
        {
            line.ui().ctx().request_repaint_after(wait);
        }
    }
}

/// The title cell: the song's name over its artists (one line in a thin
/// row), and the date it was added when `added` says the list has no
/// column for it. It draws into `ui` itself, its lines laid out where the
/// child Uis it once made put them (`Line`): a child per line cost more
/// than the text in it.
pub(crate) fn title_cell(
    ui: &mut Ui,
    id: egui::Id,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
    title_rect: Rect,
    added: bool,
) {
    let palette = app.palette;
    let locale = app.locale;
    let row_height = title_rect.height();
    let title_color = if look.unavailable {
        palette.dim
    } else if look.is_current {
        palette.accent
    } else {
        palette.text
    };
    let subtitle_color = if look.hovered {
        palette.text
    } else {
        palette.secondary
    };
    let added = row
        .added_at
        .filter(|a| added && !a.starts_with("1970-01-01"));
    let clip = ui.clip_rect();
    ui.set_clip_rect(title_rect.intersect(clip));
    if row.thin {
        let mut line = Line::new(ui, id, title_rect, 6.0);
        line.text(row.item.name(), theme::medium(14.0), title_color);
        match row.item {
            PlayableItem::Track(track) => {
                if track.explicit {
                    explicit_badge(&mut line, &palette);
                }
                line.text(
                    "•",
                    theme::regular(12.0),
                    palette.secondary.gamma_multiply(0.6),
                );
                artist_links(
                    &mut line,
                    app,
                    &track.artists,
                    theme::regular(13.0),
                    subtitle_color,
                );
                if let Some(added) = added {
                    inline_added(&mut line, &palette, locale, added);
                }
            }
            PlayableItem::Episode(episode) => {
                let subtitle = episode
                    .show
                    .as_ref()
                    .map(|show| show.name.clone())
                    .unwrap_or_default();
                if !subtitle.is_empty() {
                    line.text(
                        "•",
                        theme::regular(12.0),
                        palette.secondary.gamma_multiply(0.6),
                    );
                    let show_id = episode.show.as_ref().map(|show| show.id.clone());
                    let response = line.link(&subtitle, theme::regular(13.0), subtitle_color);
                    if response.clicked()
                        && let Some(id) = show_id
                    {
                        app.actions.push(Action::Open(Page::Show(id)));
                    }
                }
                if let Some(added) = added {
                    inline_added(&mut line, &palette, locale, added);
                }
            }
        }
    } else {
        // A column, top down from `title_rect`'s top and its padding, of two
        // `ui.horizontal` lines one point apart, each at least 16 points tall.
        let width = title_rect.width();
        let vertical_pad = ((row_height - 37.0) / 2.0).max(4.0);
        let line_rect = |top: f32| {
            let column = Rect::from_min_max(
                pos2(title_rect.left(), top),
                pos2(title_rect.right(), title_rect.bottom().max(top)),
            );
            let size = vec2(column.round_ui().width(), 16.0);
            let frame = egui::Align2::LEFT_TOP
                .align_size_within_rect(size, column)
                .round_ui();
            egui::Align2::LEFT_TOP
                .align_size_within_rect(size, frame)
                .round_ui()
        };
        let top = title_rect.top() + vertical_pad.round_ui();
        let mut line = Line::new(ui, id.with(0), line_rect(top), 6.0);
        line.set_max_width(width);
        line.text(row.item.name(), theme::medium(14.5), title_color);
        let top = line.bottom() + 1.0;
        let mut line = Line::new(ui, id.with(1), line_rect(top), 6.0);
        line.set_max_width(width);
        match row.item {
            PlayableItem::Track(track) => {
                if track.explicit {
                    explicit_badge(&mut line, &palette);
                }
                artist_links(
                    &mut line,
                    app,
                    &track.artists,
                    theme::regular(12.5),
                    subtitle_color,
                );
                if let Some(added) = added {
                    inline_added(&mut line, &palette, locale, added);
                }
            }
            PlayableItem::Episode(episode) => {
                let subtitle = episode
                    .show
                    .as_ref()
                    .map(|show| show.name.clone())
                    .unwrap_or_default();
                let show_id = episode.show.as_ref().map(|show| show.id.clone());
                let response = line.link(&subtitle, theme::regular(12.5), subtitle_color);
                if response.clicked()
                    && let Some(id) = show_id
                {
                    app.actions.push(Action::Open(Page::Show(id)));
                }
                if let Some(added) = added {
                    inline_added(&mut line, &palette, locale, added);
                }
            }
        }
    }
    ui.set_clip_rect(clip);
}

/// The album cell: a link to the song's album, drawn into `ui` itself
/// where a left-to-right child over `album_rect` would put it (`Line`).
pub(crate) fn album_cell(
    ui: &mut Ui,
    id: egui::Id,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
    album_rect: Rect,
) {
    let clip = ui.clip_rect();
    ui.set_clip_rect(album_rect.intersect(clip));
    let spacing = ui.spacing().item_spacing.x;
    album_link(&mut Line::new(ui, id, album_rect, spacing), app, row, look);
    ui.set_clip_rect(clip);
}

/// The link to the song's album, where `ui` puts it.
fn album_link(ui: &mut impl Flow, app: &mut App, row: &TrackRow<'_>, look: &RowLook) {
    let PlayableItem::Track(track) = row.item else {
        return;
    };
    let Some(album) = &track.album else {
        return;
    };
    let palette = app.palette;
    let subtitle_color = if look.hovered {
        palette.text
    } else {
        palette.secondary
    };
    let response = ui.link(&album.name, theme::regular(13.0), subtitle_color);
    if response.clicked() && !album.id.is_empty() {
        app.actions
            .push(Action::Open(Page::Album(album.id.clone())));
    }
}

/// The cell naming who added the song.
pub(crate) fn added_by_cell(ui: &Ui, palette: &Palette, row: &TrackRow<'_>, cell: Rect) {
    if let Some(adder) = row.added_by {
        let clipped = ui.painter().with_clip_rect(cell.intersect(ui.clip_rect()));
        crate::bidi::paint_line(
            &clipped,
            cell.left(),
            cell.right(),
            cell.center().y,
            adder,
            theme::regular(13.0),
            palette.secondary,
        );
    }
}

/// The date-added cell.
pub(crate) fn added_cell(ui: &Ui, app: &App, row: &TrackRow<'_>, cell: Rect) {
    if !ui.is_rect_visible(cell) {
        return;
    }
    // Spotify stamps the epoch on dates it never recorded; an empty
    // cell is truer than January 1970.
    if let Some(added) = row
        .added_at
        .filter(|added| !added.starts_with("1970-01-01"))
    {
        let (label, next_change) =
            util::relative_date_label(app.locale, added, jiff::Timestamp::now());
        ui.painter().text(
            pos2(cell.left(), cell.center().y),
            egui::Align2::LEFT_CENTER,
            &label,
            theme::regular(13.0),
            app.palette.secondary,
        );
        if let Some(wait) = next_change {
            ui.ctx().request_repaint_after(wait);
        }
    }
}

/// The play-count cell.
pub(crate) fn plays_cell(ui: &Ui, app: &App, row: &TrackRow<'_>, cell: Rect) {
    if let Some(plays) = app.play_counts.get(row.item.uri()) {
        ui.painter().text(
            pos2(cell.left(), cell.center().y),
            egui::Align2::LEFT_CENTER,
            util::format_count_for(app.locale, *plays),
            theme::regular(13.0),
            app.palette.secondary,
        );
    }
}

/// The Like button, shown on a hovered or liked row, in its cell,
/// `heart_rect`: sensed as `id` over the whole cell and drawn in its
/// middle, as a centred child Ui over the cell once held it.
pub(crate) fn heart_cell(
    ui: &Ui,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
    heart_rect: Rect,
    id: egui::Id,
) {
    if !row.item.is_track() {
        return;
    }
    let saved = app.is_saved(row.item.uri());
    let hidden = heart_hidden(ui, look, saved, id);
    let (icon, color, hover, tooltip) = heart_look(app, saved);
    if theme::icon_button_in_cell(
        ui, id, heart_rect, icon, 16.0, color, hover, hidden, &tooltip,
    )
    .clicked()
    {
        app.actions
            .push(Action::ToggleSaved(row.item.uri().to_string()));
    }
}

/// The Like button centred in `rect`, sensed as `id`, for a painted table
/// cell: no Ui of its own, so a row moved aside for a drop only moves
/// `rect`.
pub(crate) fn heart_button_at(
    ui: &Ui,
    id: egui::Id,
    rect: Rect,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
) {
    if !row.item.is_track() {
        return;
    }
    let saved = app.is_saved(row.item.uri());
    let hidden = heart_hidden(ui, look, saved, id);
    let (icon, color, hover, tooltip) = heart_look(app, saved);
    if theme::icon_button_at(ui, id, rect, icon, 16.0, color, hover, hidden, &tooltip).clicked() {
        app.actions
            .push(Action::ToggleSaved(row.item.uri().to_string()));
    }
}

/// A song row button's name, `msgid` in `locale`, looked up once per
/// language: every row names its Like and More buttons every frame. A
/// change of language starts the names over.
fn row_button_name(locale: Locale, msgid: &'static str) -> std::rc::Rc<str> {
    type Names = (Option<Locale>, Vec<(&'static str, std::rc::Rc<str>)>);
    thread_local! {
        static NAMES: std::cell::RefCell<Names> = const { std::cell::RefCell::new((None, Vec::new())) };
    }
    NAMES.with_borrow_mut(|(of, names)| {
        if *of != Some(locale) {
            *of = Some(locale);
            names.clear();
        }
        if let Some((_, name)) = names.iter().find(|(id, _)| *id == msgid) {
            return name.clone();
        }
        let name: std::rc::Rc<str> = gettext(locale, msgid).into();
        names.push((msgid, name.clone()));
        name
    })
}

/// Whether the Like button `id` hides: off hover, unliked and without
/// the focus.
fn heart_hidden(ui: &Ui, look: &RowLook, saved: Option<bool>, id: egui::Id) -> bool {
    !look.hovered && saved != Some(true) && !ui.memory(|memory| memory.has_focus(id))
}

/// The Like button's icon, colour, hover colour and name.
fn heart_look(app: &App, saved: Option<bool>) -> (Icon, Color32, Color32, std::rc::Rc<str>) {
    let palette = app.palette;
    // A liked heart stays green under the pointer.
    if saved == Some(true) {
        (
            Icon::CircleCheck,
            palette.accent,
            palette.accent_hover,
            row_button_name(app.locale, "Remove from Liked Songs"),
        )
    } else {
        (
            Icon::CirclePlus,
            palette.secondary,
            palette.text,
            row_button_name(app.locale, "Save to Liked Songs"),
        )
    }
}

/// The duration cell, right-aligned.
pub(crate) fn duration_cell(ui: &Ui, palette: &Palette, row: &TrackRow<'_>, cell: Rect) {
    ui.painter().text(
        pos2(cell.right() - 6.0, cell.center().y),
        egui::Align2::RIGHT_CENTER,
        util::format_duration_ms(row.item.duration_ms()),
        theme::regular(13.0),
        palette.secondary,
    );
}

/// The More button and its menu, `menu_id`, in its cell, `more_rect`:
/// sensed as `id` over the whole cell and drawn in its middle, as a
/// centred child Ui over the cell once held it.
pub(crate) fn more_cell(
    ui: &Ui,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
    more_rect: Rect,
    menu_id: egui::Id,
    id: egui::Id,
) {
    let hidden = more_hidden(ui, look, menu_id, id);
    let palette = app.palette;
    let more = theme::icon_button_in_cell(
        ui,
        id,
        more_rect,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        hidden,
        &row_button_name(app.locale, "More"),
    );
    more_menu(&more, app, row, menu_id);
}

/// The More button centred in `rect`, sensed as `id`, and its menu,
/// `menu_id`, for a painted table cell.
pub(crate) fn more_button_at(
    ui: &Ui,
    id: egui::Id,
    rect: Rect,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
    menu_id: egui::Id,
) {
    let hidden = more_hidden(ui, look, menu_id, id);
    let palette = app.palette;
    let more = theme::icon_button_at(
        ui,
        id,
        rect,
        Icon::Ellipsis,
        18.0,
        palette.secondary,
        palette.text,
        hidden,
        &row_button_name(app.locale, "More"),
    );
    more_menu(&more, app, row, menu_id);
}

/// Whether the More button `id` hides: off hover, its menu shut, without
/// the focus. The row's menu stays alive while it is open: when the
/// button existed only on a hovered row, the pointer's trip to the menu
/// could leave the row and close it before anything was clicked.
fn more_hidden(ui: &Ui, look: &RowLook, menu_id: egui::Id, id: egui::Id) -> bool {
    !look.hovered
        && !egui::Popup::is_id_open(ui.ctx(), menu_id)
        && !ui.memory(|memory| memory.has_focus(id))
}

/// The row's menu, `menu_id`, on its More button.
fn more_menu(more: &egui::Response, app: &mut App, row: &TrackRow<'_>, menu_id: egui::Id) {
    fastframe_ui::Menu::new().id(menu_id).show(more, |ui| {
        item_menu_at(
            ui,
            app,
            row.item,
            Some(row.context),
            Some(row.index),
            row.position,
        )
    });
}

/// What a click on the row did: a double click (or the keyboard) plays
/// it, a click on its play `control` plays or pauses it, and a click on
/// its body picks it, as the returned pick says. Also opens the row's
/// context menu.
pub(crate) fn row_clicks(
    ui: &Ui,
    app: &mut App,
    row: &TrackRow<'_>,
    look: &RowLook,
    response: &egui::Response,
    control: Option<Rect>,
) -> Option<RowPick> {
    let mut pick = None;
    let unavailable = look.unavailable;
    let accessible_click = response.clicked() && response.interact_pointer_pos().is_none();
    if ui.is_enabled() && (response.double_clicked() || accessible_click) && !unavailable {
        app.actions.push(Action::PlayFromRow {
            context: row.context.clone(),
            uri: row.item.uri().to_string(),
            index: row.index as u32,
        });
    } else if ui.is_enabled() && response.clicked() {
        let on_control = control.is_some_and(|control_rect| {
            response
                .interact_pointer_pos()
                .is_some_and(|pos| control_rect.contains(pos))
        });
        if on_control && !unavailable {
            if look.is_current {
                app.actions.push(Action::TogglePlay);
            } else {
                app.actions.push(Action::PlayFromRow {
                    context: row.context.clone(),
                    uri: row.item.uri().to_string(),
                    index: row.index as u32,
                });
            }
        } else if !on_control {
            // The body of the row, which plays nothing on a single click.
            response.request_focus();
            let modifiers = ui.input(|input| input.modifiers);
            pick = Some(if modifiers.shift {
                RowPick::Range
            } else if modifiers.command {
                RowPick::Toggle
            } else {
                RowPick::Only
            });
        }
    }
    fastframe_ui::Menu::new().show_context(response, |ui| {
        // Right-clicking one of several picked rows acts on all of
        // them; on anything else it is the ordinary single-song menu,
        // including a picked row that is the only one picked.
        if row.picked && row.picked_songs.len() > 1 {
            // Every picked row shares this table's context, so one
            // editable playlist covers the whole selection, including
            // a sorted or filtered view where removal stays URI-based.
            let editable = match row.context {
                RowContext::Context {
                    editable_playlist: Some(playlist),
                    ..
                }
                | RowContext::View {
                    editable_playlist: Some(playlist),
                    ..
                } => Some(playlist),
                _ => None,
            };
            picked_menu(ui, app, row.picked_songs, row.picked_positions, editable);
        } else {
            item_menu_at(
                ui,
                app,
                row.item,
                Some(row.context),
                Some(row.index),
                row.position,
            );
        }
    });
    pick
}

/// Scroll the enclosing list while a held drag approaches its visible edges.
/// Call only from a list that accepts the current payload.
pub(crate) fn scroll_during_drag(ui: &Ui) {
    let viewport = ui.clip_rect();
    let Some(pos) = ui.ctx().pointer_hover_pos() else {
        return;
    };
    if !ui.is_enabled()
        || !ui.rect_contains_pointer(viewport)
        || !ui.input(|input| input.focused && input.pointer.primary_down())
    {
        return;
    }
    let edge = 48.0_f32.min(viewport.height() / 2.0);
    if edge <= 0.0 {
        return;
    }
    let strength = if pos.y < viewport.top() + edge {
        (viewport.top() + edge - pos.y) / edge
    } else if pos.y > viewport.bottom() - edge {
        -(pos.y - viewport.bottom() + edge) / edge
    } else {
        return;
    };
    // Logical pixels per second, independent of display scale and frame rate.
    // No animation tail: moving away from the edge or dropping stops at once.
    let delta = strength * 900.0 * ui.input(|input| input.stable_dt.min(0.05));
    ui.scroll_with_delta_animation(vec2(0.0, delta), egui::style::ScrollAnimation::none());
    ui.ctx().request_repaint();
}

fn dragged_items(
    item: &PlayableItem,
    picked: bool,
    picked_songs: &[PlayableItem],
) -> Vec<PlayableItem> {
    if picked && !picked_songs.is_empty() {
        picked_songs.to_vec()
    } else {
        vec![item.clone()]
    }
}

fn drag_label(locale: Locale, track: &DragTrack) -> String {
    match track.items.as_slice() {
        [] => track.title.clone(),
        [item] => item.name().to_string(),
        [first, rest @ ..] => ngettext(
            locale,
            // Translators: The label beside the pointer while songs are dragged. {name} is the first song's name and {count} how many more songs are dragged with it.
            "{name} + {count} more",
            "{name} + {count} more",
            rest.len() as u32,
        )
        .replace("{name}", first.name())
        .replace("{count}", &rest.len().to_string()),
    }
}

/// The chip that rides the pointer while a song is being dragged.
pub fn drag_ghost(
    ctx: &egui::Context,
    palette: &Palette,
    locale: Locale,
    art: &crate::images::ArtLoader,
) {
    // A song and a sidebar row ride the pointer the same way.
    let chip = egui::DragAndDrop::payload::<DragTrack>(ctx)
        .map(|track| (drag_label(locale, &track), track.image.clone()))
        .or_else(|| {
            egui::DragAndDrop::payload::<DragEntry>(ctx)
                .map(|entry| (entry.title.clone(), entry.image.clone()))
        });
    let Some((title, image)) = chip else {
        return;
    };
    // The payload lives through the release frame; the chip should not.
    if !ctx.input(|input| input.pointer.any_down()) {
        return;
    }
    let Some(pos) = ctx.pointer_latest_pos() else {
        return;
    };
    egui::Area::new(egui::Id::unique("drag-ghost"))
        .order(egui::Order::Tooltip)
        .interactable(false)
        .fixed_pos(pos + vec2(16.0, 6.0))
        .show(ctx, |ui| {
            ui.set_opacity(0.9);
            egui::Frame::new()
                .fill(palette.overlay)
                .stroke(Stroke::new(1.0, palette.outline))
                .corner_radius(CornerRadius::same(theme::RADIUS))
                .inner_margin(egui::Margin::symmetric(10, 6))
                .shadow(egui::epaint::Shadow {
                    offset: [0, 4],
                    blur: 16,
                    spread: 0,
                    color: palette.shadow,
                })
                .show(ui, |ui| {
                    ui.horizontal(|ui| {
                        ui.set_max_width(280.0);
                        ui.spacing_mut().item_spacing.x = 8.0;
                        cover(ui, palette, image.as_deref(), 24.0, 4.0, Icon::Music, art);
                        ui.add(
                            egui::Label::new(
                                egui::RichText::new(&title)
                                    .font(theme::medium(13.0))
                                    .color(palette.text),
                            )
                            .truncate()
                            .selectable(false),
                        );
                    });
                });
        });
}

pub(crate) fn explicit_badge(line: &mut Line<'_>, palette: &Palette) {
    let rect = line.square(15.0);
    let painter = line.ui().painter();
    painter.rect_filled(rect, CornerRadius::same(2), palette.secondary);
    painter.text(
        rect.center(),
        egui::Align2::CENTER_CENTER,
        "E",
        theme::bold(9.5),
        palette.window,
    );
}

/// Lays out text limited to `max_rows` lines, ending with an ellipsis.
pub fn ellipsized(
    ui: &Ui,
    text: &str,
    font: egui::FontId,
    color: Color32,
    width: f32,
    max_rows: usize,
) -> std::sync::Arc<egui::Galley> {
    crate::bidi::layout(
        ui.painter(),
        text,
        font,
        color,
        width,
        max_rows,
        Some(crate::bidi::ELLIPSIS),
    )
}

pub struct CardResponse {
    /// Attach menus to the item so they follow it when the list is reordered.
    pub response: egui::Response,
    pub clicked: bool,
    pub play: bool,
}

/// The cover a [`card`] shows: its shape and what its play control does.
#[derive(Clone, Copy, Default)]
pub struct CardCover {
    /// Scope gestures to the destination while retaining one animation per slot.
    item: Option<u64>,
    /// A circular cover, as an artist's portrait.
    pub circular: bool,
    /// Hover offers a play control; cards that only navigate leave it off.
    pub playable: bool,
    /// The card's context is the one playing, so the control pauses.
    pub playing: bool,
}

impl CardCover {
    pub(super) fn for_item(mut self, key: impl std::hash::Hash) -> Self {
        self.item = Some(egui::util::hash(key));
        self
    }

    /// A square cover that plays on hover.
    pub fn square(playing: bool) -> Self {
        Self {
            playable: true,
            playing,
            ..Self::default()
        }
    }

    /// A circular artist portrait that plays on hover.
    pub fn portrait(playing: bool) -> Self {
        Self {
            circular: true,
            ..Self::square(playing)
        }
    }
}

/// Shared by the artwork request, placeholder, hit area and paging arrows.
#[derive(Clone, Copy)]
pub(super) struct CardLayout {
    art: f32,
    gap: f32,
}

impl CardLayout {
    const STANDARD: Self = Self {
        art: CARD_ART,
        gap: CARD_GAP / 2.0,
    };
    pub(super) const WIDE: Self = Self {
        art: 172.0,
        gap: 0.0,
    };

    pub(super) fn home(width: f32) -> Self {
        if width >= WIDE_HOME_MIN {
            Self::WIDE
        } else {
            Self::STANDARD
        }
    }

    pub(super) const fn width(self) -> f32 {
        self.art + 24.0
    }
    pub(super) const fn art(self) -> f32 {
        self.art
    }

    // Give each row a whole number of equally sized cards. Reuse the
    // horizontal padding inside the first and last cards as page gutters.
    fn section_layout(width: f32) -> Self {
        let pitch = Self::home(width).width();
        let columns = (width / pitch).round().max(1.0);
        let art = ((width / columns).floor() - 24.0).clamp(1.0, 208.0);
        Self { art, gap: 0.0 }
    }

    pub(super) fn section_grid(ui: &mut Ui, contents: impl FnOnce(&mut Ui, Self)) {
        let available = ui.available_rect_before_wrap();
        let mut bounds = available;
        bounds.min.x = (available.left() - 12.0).max(ui.clip_rect().left());
        bounds.max.x = (available.right() + 12.0)
            .min(ui.clip_rect().right())
            .max(available.right());
        let layout = Self::section_layout(bounds.width());
        let mut grid = ui.new_child(UiBuilder::new().max_rect(bounds));
        layout.grid(&mut grid, |ui| contents(ui, layout));
        ui.advance_cursor_after_rect(available.with_max_y(grid.min_rect().bottom()));
    }

    fn grid(self, ui: &mut Ui, contents: impl FnOnce(&mut Ui)) {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = vec2(self.gap, CARD_GAP);
            contents(ui);
        });
    }

    fn step(self, width: f32) -> f32 {
        // Leave two familiar covers in view when the row is wide enough.
        let stride = self.width() + self.gap;
        let whole = ((width + self.gap) / stride).floor();
        ((whole - 2.0).max(1.0) * stride).min(width)
    }

    pub(super) fn placeholders(self, ui: &mut Ui, palette: &Palette, locale: Locale, round: bool) {
        let height = card_row_height(ui) + self.art - CARD_ART;
        skeleton_cards_sized(ui, palette, locale, 7, round, height, self);
    }
}

/// Fixed height of a card row for virtualised grids.
pub fn card_row_height(ui: &mut Ui) -> f32 {
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let image_size = CARD_ART;
    let title_font = theme::semibold(14.0);
    let subtitle_font = theme::regular(12.5);
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    PAD + image_size + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD
}

/// Animate the stable layout slot, but cancel pending clicks if its destination changes.
pub(super) fn card_space(
    ui: &mut Ui,
    size: Vec2,
    item: impl egui::AsIdSalt,
) -> (egui::Id, Rect, egui::Response) {
    let (slot, bounds) = ui.allocate_space(size);
    let mut response = ui.interact(bounds, slot.with(item), Sense::click());
    response.set_intrinsic_size(size);
    let rect = ui.layout().align_size_within_rect(size, bounds);
    (slot, rect, response)
}

/// A cover-and-title card for grids and shelves.
pub fn card(
    ui: &mut Ui,
    app: &App,
    image: Option<&str>,
    title: &str,
    subtitle: &str,
    cover: CardCover,
) -> CardResponse {
    sized_card(ui, app, image, title, subtitle, cover, CardLayout::STANDARD)
}

pub(super) fn sized_card(
    ui: &mut Ui,
    app: &App,
    image: Option<&str>,
    title: &str,
    subtitle: &str,
    cover: CardCover,
    layout: CardLayout,
) -> CardResponse {
    let CardCover {
        item,
        circular,
        playable,
        playing,
    } = cover;
    let palette = app.palette;
    const PAD: f32 = 12.0;
    const TITLE_GAP: f32 = 10.0;
    const SUBTITLE_GAP: f32 = 2.0;
    const BOTTOM_PAD: f32 = 8.0;
    let image_size = layout.art;
    let text_width = image_size;
    let title_font = theme::semibold(14.0);
    let subtitle_font = theme::regular(12.5);
    // Every card reserves the title row and two subtitle rows, whatever its
    // own subtitle needs: a two-line subtitle then sits inside the hover
    // background, and a shelf that mixes one- and two-line subtitles keeps
    // its covers on one line instead of centring cards of different heights.
    let (title_row, subtitle_row) = ui.fonts_mut(|fonts| {
        (
            fonts.row_height(&title_font),
            fonts.row_height(&subtitle_font),
        )
    });
    let height =
        PAD + image_size + TITLE_GAP + title_row + SUBTITLE_GAP + 2.0 * subtitle_row + BOTTOM_PAD;
    let size = vec2(layout.width(), height);
    let (slot, rect, response) = card_space(ui, size, item);
    response.widget_info(|| {
        egui::WidgetInfo::labeled(
            egui::Role::Button,
            ui.is_enabled(),
            format!("{title}, {subtitle}"),
        )
    });
    if response.gained_focus() {
        response.scroll_to_me(None);
    }
    let mut play = false;
    let mut play_child = false;
    if ui.is_rect_visible(rect) {
        let hovered = ui.rect_contains_pointer(rect);
        if hovered {
            ui.painter().rect_filled(
                rect,
                CornerRadius::same(theme::RADIUS),
                palette
                    .surface_hover
                    .gamma_multiply(if palette.dark { 0.8 } else { 1.0 }),
            );
        }
        let image_rect = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(image_size));
        let radius = if circular { image_size / 2.0 } else { 6.0 };
        paint_shadow(ui, &palette, image_rect, radius);
        paint_cover(
            ui,
            &palette,
            image,
            image_rect,
            radius,
            if circular { Icon::User } else { Icon::Music },
            Some(app.backend.art()),
        );
        let text_left = rect.left() + PAD;
        let title_galley = ellipsized(ui, title, title_font, palette.text, text_width, 1);
        let title_rect = Rect::from_min_size(
            pos2(text_left, image_rect.bottom() + TITLE_GAP),
            vec2(text_width, title_row),
        );
        let title_pos = match title_galley.job.halign {
            Align::RIGHT => pos2(title_rect.right(), title_rect.top()),
            Align::Center => pos2(title_rect.center().x, title_rect.top()),
            _ => title_rect.min,
        };
        ui.painter().galley(title_pos, title_galley, palette.text);
        let subtitle_galley = ellipsized(
            ui,
            subtitle,
            subtitle_font,
            palette.secondary,
            text_width,
            2,
        );
        let subtitle_rect = Rect::from_min_size(
            pos2(text_left, title_rect.bottom() + SUBTITLE_GAP),
            vec2(text_width, 2.0 * subtitle_row),
        );
        let subtitle_pos = match subtitle_galley.job.halign {
            Align::RIGHT => pos2(subtitle_rect.right(), subtitle_rect.top()),
            Align::Center => pos2(subtitle_rect.center().x, subtitle_rect.top()),
            _ => subtitle_rect.min,
        };
        ui.painter()
            .galley(subtitle_pos, subtitle_galley, palette.secondary);

        if playable {
            let show_play = hovered || playing;
            // Official Spotify Encore card Play reveal: 220ms cubic ease-out slide-up + fade.
            let anim = ui.ctx().animate_bool_with_time(
                slot.with("card-play-reveal"),
                show_play,
                crate::motion::seconds(ui.ctx(), 0.22),
            );
            if anim > 0.01 {
                let eased = 1.0 - (1.0 - anim).powi(3);
                let slide_y = (1.0 - eased) * 10.0;
                let center = pos2(
                    image_rect.right() - 28.0,
                    image_rect.bottom() - 28.0 + slide_y,
                );
                let button_rect = Rect::from_center_size(center, Vec2::splat(48.0));
                ui.painter().add(
                    egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 16,
                        spread: 0,
                        color: egui::Color32::from_black_alpha((120.0 * eased) as u8),
                    }
                    .as_shape(button_rect, CornerRadius::same(24)),
                );
                let mut child = ui.new_child(
                    UiBuilder::new()
                        .max_rect(button_rect)
                        .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
                );
                play_child = true;
                child.multiply_opacity(eased);
                if !show_play {
                    child.disable();
                }
                play = theme::card_play_button(
                    &mut child,
                    response.id,
                    playing,
                    48.0,
                    &palette,
                    &gettext(app.locale, if playing { "Pause" } else { "Play" }),
                )
                .clicked();
            }
        }
    }
    // new_child consumes a parent ID. Keep the following cards stable
    // when Play fades out, the card scrolls offscreen or its type changes.
    if !play_child {
        ui.skip_ahead_auto_ids(1);
    }
    crate::autoscroll::row(ui, &response);
    theme::focus_ring(ui, &response);
    CardResponse {
        clicked: response.clicked() && !play,
        response,
        play,
    }
}

pub(super) fn shelf_heading(ui: &mut Ui, palette: &Palette, title: &str) {
    let size = if ui.available_width() >= 500.0 {
        21.0
    } else {
        18.0
    };
    theme::text(ui, title, theme::bold(size), palette.text);
}

/// A horizontal shelf of cards with a title.
pub fn shelf(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: &str,
    title: &str,
    add_contents: impl FnOnce(&mut Ui),
) {
    ui.add_space(8.0);
    shelf_heading(ui, palette, title);
    shelf_cards(ui, palette, locale, id, CardLayout::STANDARD, add_contents);
}

pub(super) enum ShelfHeading<'a> {
    Plain(&'a str),
    Link(&'a str),
    Personalized { label: &'a str, name: &'a str },
}

/// Pick the card layout before entering the unbounded horizontal scroll area.
pub(super) fn home_shelf(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: &str,
    heading: ShelfHeading<'_>,
    add_contents: impl FnOnce(&mut Ui, CardLayout),
) -> bool {
    let width = ui.available_width();
    let font = theme::bold(if width >= WIDE_HOME_MIN {
        24.0
    } else if width >= 500.0 {
        21.0
    } else {
        18.0
    });
    ui.add_space(8.0);
    let (title, section) = match heading {
        ShelfHeading::Plain(title) | ShelfHeading::Link(title) => (title, title),
        ShelfHeading::Personalized { label, name } => {
            theme::text(ui, label, theme::regular(12.0), palette.secondary);
            (name, label)
        }
    };
    let clicked = if matches!(heading, ShelfHeading::Plain(_)) {
        theme::text(ui, title, font, palette.text);
        false
    } else {
        let more = gettext(locale, "Show all");
        let small = theme::semibold(13.0);
        let more_width = ui
            .painter()
            .layout_no_wrap(more.to_string(), small.clone(), palette.secondary)
            .size()
            .x
            .ceil();
        // Keep the title as a single usable target in very narrow panels.
        let title_width = width - more_width - 16.0;
        if title_width < 140.0 {
            theme::link(ui, title, font, palette.text).clicked()
        } else {
            ui.horizontal(|ui| {
                let height = ui.fonts_mut(|f| f.row_height(&font));
                let heading = ui
                    .allocate_ui_with_layout(
                        vec2(title_width, height),
                        egui::Layout::left_to_right(egui::Align::Center),
                        |ui| theme::link(ui, title, font, palette.text),
                    )
                    .inner;
                let action = ui
                    .with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        theme::link(ui, more.as_ref(), small, palette.secondary)
                    })
                    .inner;
                action.widget_info(|| {
                    egui::WidgetInfo::labeled(
                        egui::Role::Link,
                        ui.is_enabled(),
                        format!("{more} — {section}"),
                    )
                });
                heading.clicked() || action.clicked()
            })
            .inner
        }
    };
    paged_cards(ui, palette, locale, id, None, add_contents);
    clicked
}

/// A single card row shared by Home and the artist overview.
pub(super) fn paged_cards(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: &str,
    owner: Option<egui::Id>,
    add_contents: impl FnOnce(&mut Ui, CardLayout),
) {
    let layout = CardLayout::home(ui.available_width());
    // Let the first cover line up with the heading. Use the right gutter for
    // the partial last card without widening the enclosing vertical scroll area.
    let available = ui.available_rect_before_wrap();
    let mut bounds = available;
    bounds.min.x = (available.left() - 12.0).max(ui.clip_rect().left());
    bounds.max.x = (available.right() + 40.0)
        .min(ui.clip_rect().right())
        .max(available.right());
    let mut shelf = ui.new_child(UiBuilder::new().id_salt(id).max_rect(bounds));
    if let Some(owner) = owner {
        let key = shelf.make_persistent_id("shelf-owner");
        let pending = shelf.make_persistent_id(("shelf-step", id));
        let changed = shelf.data_mut(|data| {
            if data.get_temp::<egui::Id>(key) == Some(owner) {
                return false;
            }
            data.insert_temp(key, owner);
            data.remove::<f32>(pending);
            true
        });
        if changed {
            crate::autoscroll::reset(&shelf, id);
        }
    }
    shelf_cards(&mut shelf, palette, locale, id, layout, |ui| {
        add_contents(ui, layout)
    });
    ui.advance_cursor_after_rect(available.with_max_y(shelf.min_rect().bottom()));
}

fn shelf_cards(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: &str,
    layout: CardLayout,
    add_contents: impl FnOnce(&mut Ui),
) {
    ui.add_space(4.0);
    let pending = ui.make_persistent_id(("shelf-step", id));
    let row = crate::autoscroll::show(
        ui,
        id,
        egui::ScrollArea::horizontal()
            .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden),
        egui::Vec2b::new(true, false),
        |ui| {
            // Consume a click inside this scroll area so the page never moves with it.
            if let Some(delta) = ui.ctx().data_mut(|data| data.remove_temp::<f32>(pending)) {
                ui.scroll_with_delta_animation(
                    vec2(-delta, 0.0),
                    crate::motion::scroll(ui.ctx(), 0.23),
                );
            }
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = layout.gap;
                add_contents(ui);
            })
            .response
            .rect
        },
    );
    let rect = row.inner_rect.intersect(row.inner);
    let max = row.content_size.x - row.inner_rect.width();
    if max > 0.5 && rect.width() >= 80.0 && rect.height() >= 40.0 && ui.is_rect_visible(rect) {
        let offset = row.state.clamped_offset().x;
        let step = layout.step(row.inner_rect.width());
        let hovered = ui.rect_contains_pointer(rect);
        for (next, distance, icon, label) in [
            (false, offset, Icon::ChevronLeft, "Previous"),
            (true, max - offset, Icon::ChevronRight, "Next"),
        ] {
            if distance <= 0.5 {
                continue;
            }
            let edge = if next { rect.right() } else { rect.left() };
            let x = edge + if next { -32.0 } else { 32.0 };
            let fade =
                Rect::from_two_pos(pos2(edge, rect.top()), pos2(2.0 * x - edge, rect.bottom()));
            let shade = palette.panel.gamma_multiply(0.9);
            let (left, right) = if next {
                (Color32::TRANSPARENT, shade)
            } else {
                (shade, Color32::TRANSPARENT)
            };
            paint_horizontal_gradient(ui, fade, left, right);
            let center = pos2(x, rect.center().y);
            let area = Rect::from_center_size(center, Vec2::splat(36.0));
            let button = ui
                .interact(area, row.id.with(("step", next)), Sense::click())
                .on_hover_cursor(egui::CursorIcon::PointingHand);
            button.widget_info(|| {
                egui::WidgetInfo::labeled(
                    egui::Role::Button,
                    ui.is_enabled(),
                    gettext(locale, label),
                )
            });
            if hovered || button.has_focus() || button.hovered() {
                let fill = if button.hovered() {
                    palette.surface_active
                } else {
                    palette.surface_hover
                };
                ui.painter().circle_filled(center, 16.0, fill);
                icon.image(palette.text, 18.0)
                    .paint_at(ui, Rect::from_center_size(center, Vec2::splat(18.0)));
                theme::focus_ring(ui, &button);
            }
            if button.clicked() {
                let delta = step.min(distance) * if next { 1.0 } else { -1.0 };
                ui.ctx().data_mut(|data| data.insert_temp(pending, delta));
                ui.request_repaint();
            }
        }
    }
    ui.add_space(12.0);
}

/// A wrapping grid of cards.
pub fn grid(ui: &mut Ui, add_contents: impl FnOnce(&mut Ui)) {
    CardLayout::STANDARD.grid(ui, add_contents);
}

/// The colour of a skeleton's shapes: the surface a loaded row or card
/// draws on, so the page keeps its look while it loads.
fn skeleton_fill(palette: &Palette) -> egui::Color32 {
    palette
        .surface_hover
        .gamma_multiply(if palette.dark { 0.9 } else { 1.0 })
}

/// How wide a skeleton's text bar is, as a share of its room: varied by
/// row so the placeholder reads as a list rather than a grid.
fn skeleton_share(index: usize, line: usize) -> f32 {
    const SHARES: [f32; 5] = [0.62, 0.48, 0.71, 0.55, 0.4];
    SHARES[(index * 2 + line) % SHARES.len()] * if line == 0 { 1.0 } else { 0.7 }
}

/// Placeholder rows shaped like the songs a page is loading, in place of a
/// spinner (#674). Only visible rows in the foreground pulse.
pub fn skeleton_rows(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    budget: crate::power::Budget,
    count: usize,
) {
    let (rect, response) = ui.allocate_exact_size(
        vec2(ui.available_width(), theme::ROW_HEIGHT * count as f32),
        Sense::hover(),
    );
    response.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Label, true, gettext(locale, "Loading…"))
    });
    if !ui.is_rect_visible(rect) {
        return;
    }
    let mut fill = skeleton_fill(palette);
    if budget == crate::power::Budget::Normal && !crate::motion::reduced(ui.ctx()) {
        let t = ui.ctx().input(|i| i.time);
        let pulse = ((t * std::f64::consts::TAU / 1.4).sin() as f32 * 0.5 + 0.5).clamp(0.0, 1.0);
        fill = fill.lerp_to_gamma(palette.surface_hover, pulse * 0.65);
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(33));
    }
    let painter = ui.painter_at(rect);
    for index in 0..count {
        let top = rect.top() + theme::ROW_HEIGHT * index as f32;
        let cover = Rect::from_min_size(
            pos2(rect.left() + 12.0, top + (theme::ROW_HEIGHT - 40.0) / 2.0),
            Vec2::splat(40.0),
        );
        painter.rect_filled(cover, CornerRadius::same(4), fill);
        let room = (rect.right() - cover.right() - 32.0).clamp(0.0, 420.0);
        for (line, (y, height)) in [(top + 18.0, 10.0), (top + 34.0, 8.0)]
            .into_iter()
            .enumerate()
        {
            let bar = Rect::from_min_size(
                pos2(cover.right() + 14.0, y),
                vec2(room * skeleton_share(index, line), height),
            );
            painter.rect_filled(bar, CornerRadius::same(4), fill);
        }
    }
}

/// Placeholder cards for a shelf that is loading, the size of the cards it
/// will show, round for artists. Like [`skeleton_rows`], they do not move.
pub fn skeleton_cards(ui: &mut Ui, palette: &Palette, locale: Locale, count: usize, round: bool) {
    const PAD: f32 = 12.0;
    let height = PAD + CARD_ART + 10.0 + 14.0 + 6.0 + 10.0 + PAD;
    skeleton_cards_sized(
        ui,
        palette,
        locale,
        count,
        round,
        height,
        CardLayout::STANDARD,
    );
}

/// Fills a previous card grid's height with placeholders. Each row uses at
/// least the loaded card height, including its two subtitle lines, and shares
/// any extra room (such as the old Load more button) across the rows.
pub fn skeleton_cards_filling(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    count: usize,
    round: bool,
    min_height: f32,
) {
    let spacing = CARD_GAP / 2.0;
    let columns = ((ui.available_width() + spacing) / (CARD_WIDTH + spacing))
        .floor()
        .max(1.0) as usize;
    let rows = count.max(1).div_ceil(columns);
    let height = ((min_height - CARD_GAP * rows.saturating_sub(1) as f32) / rows as f32)
        .max(card_row_height(ui));
    skeleton_cards_sized(
        ui,
        palette,
        locale,
        count,
        round,
        height,
        CardLayout::STANDARD,
    );
}

/// Draws skeleton covers and text at an explicitly chosen row height.
fn skeleton_cards_sized(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    count: usize,
    round: bool,
    height: f32,
    layout: CardLayout,
) {
    let fill = skeleton_fill(palette);
    const PAD: f32 = 12.0;
    for index in 0..count {
        let (rect, response) = ui.allocate_exact_size(vec2(layout.width(), height), Sense::hover());
        if index == 0 {
            response.widget_info(|| {
                egui::WidgetInfo::labeled(egui::Role::Label, true, gettext(locale, "Loading…"))
            });
        }
        if !ui.is_rect_visible(rect) {
            continue;
        }
        let painter = ui.painter();
        let art = Rect::from_min_size(rect.min + vec2(PAD, PAD), Vec2::splat(layout.art));
        let radius = if round { layout.art / 2.0 } else { 6.0 };
        painter.rect_filled(art, CornerRadius::same(radius as u8), fill);
        let title = Rect::from_min_size(
            pos2(art.left(), art.bottom() + 12.0),
            vec2(layout.art * skeleton_share(index, 0), 12.0),
        );
        painter.rect_filled(title, CornerRadius::same(4), fill);
        let subtitle = Rect::from_min_size(
            pos2(art.left(), title.bottom() + 8.0),
            vec2(layout.art * skeleton_share(index, 1), 9.0),
        );
        painter.rect_filled(subtitle, CornerRadius::same(4), fill);
    }
}

pub fn loading_row(ui: &mut Ui, palette: &Palette, locale: Locale) {
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        theme::spinner(ui, 18.0, palette.accent);
        theme::subtle(ui, palette, &gettext(locale, "Loading…"));
    });
}

pub fn sanitize_error_message<'a>(message: &'a str, locale: Locale) -> std::borrow::Cow<'a, str> {
    if message.contains("http://")
        || message.contains("https://")
        || message.contains("error sending request for url")
        || message.contains("dns error")
        || message.contains("connection closed")
    {
        gettext(locale, "Network connection error. Check your connection.")
    } else {
        std::borrow::Cow::Borrowed(message)
    }
}

pub fn error_row(ui: &mut Ui, app: &mut App, message: &str, retry: Option<Page>) {
    error_with_retry(
        ui,
        app,
        message,
        retry.map(|page| move || Action::Reload(page)),
    );
}

/// Wrap the explanation and let the whole button move to the next line.
pub(super) fn error_with_retry(
    ui: &mut Ui,
    app: &mut App,
    message: &str,
    retry: Option<impl FnOnce() -> Action>,
) {
    let palette = app.palette;
    let message = sanitize_error_message(message, app.locale);
    let label = egui::Label::new(
        egui::RichText::new(message.as_ref())
            .font(theme::regular(13.0))
            .color(palette.secondary),
    )
    .wrap();
    if ui.clip_rect().height() < 112.0
        && let Some(retry) = retry
    {
        // A second line of controls would start below the player bar.
        ui.horizontal_top(|ui| {
            if theme::soft_button(ui, &palette, None, &gettext(app.locale, "Retry"), false)
                .clicked()
            {
                app.actions.push(retry());
            }
            ui.add(label);
        });
        return;
    }
    ui.horizontal_wrapped(|ui| {
        theme::icon(ui, Icon::CircleAlert, 16.0, palette.danger);
        ui.add(label);
        if let Some(retry) = retry
            && theme::soft_button(
                ui,
                &palette,
                Some(Icon::Refresh),
                &gettext(app.locale, "Retry"),
                false,
            )
            .clicked()
        {
            app.actions.push(retry());
        }
    });
}

/// Where a page has nothing to show: fastframe-ui's empty state.
pub fn empty_state(ui: &mut Ui, palette: &Palette, icon: Icon, title: &str, body: &str) {
    // On short panels the normal page padding can push both lines below
    // the viewport. Keep the text visible even when the icon cannot fit.
    let height = ui.clip_rect().height();
    if height < 200.0 {
        ui.vertical_centered(|ui| {
            ui.spacing_mut().item_spacing.y = 2.0;
            if height >= 100.0 {
                ui.add_space(8.0);
                theme::icon(ui, icon, 24.0, palette.dim);
                ui.add_space(4.0);
            }
            for (text, font, color) in [
                (title, theme::semibold(14.0), palette.text),
                (body, theme::regular(13.0), palette.secondary),
            ] {
                ui.add(egui::Label::new(egui::RichText::new(text).font(font).color(color)).wrap());
            }
        });
        return;
    }
    ui.add_space(48.0);
    ui.add(
        fastframe_ui::Empty::new()
            .icon(icon.image(palette.dim, 40.0))
            .title(title)
            .description(body),
    );
}

pub enum SliderEvent {
    None,
    Dragging(f32),
    Committed(f32),
}

#[derive(Clone, Copy)]
struct SliderDrag {
    track: Rect,
    value: f32,
}

/// A playback gesture belongs to one target. Retire its preview and
/// accessibility id when the song or output changes.
pub(super) fn slider_target(
    ui: &Ui,
    base: egui::Id,
    target: impl std::hash::Hash,
) -> (egui::Id, bool) {
    let id = base.with(egui::util::hash(target));
    let changed = ui.data_mut(|data| {
        let previous = data.get_temp::<egui::Id>(base);
        if previous == Some(id) {
            return false;
        }
        if let Some(previous) = previous {
            data.remove::<SliderDrag>(previous);
        }
        data.insert_temp(base, id);
        true
    });
    (id, changed)
}

pub(super) fn cancel_slider_drag(ui: &Ui, id: egui::Id) {
    ui.data_mut(|data| data.remove::<SliderDrag>(id));
}

/// Whole notches the wheel turned over `response` since last asked, up
/// being positive: fastframe-ui's, which came from here.
pub use fastframe_ui::wheel_notches;

/// A thin horizontal slider whose handle appears on hover, for seeking and
/// volume. `value` is 0..=1.
pub fn thin_slider(
    ui: &mut Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    width: f32,
    wheel_step: Option<f32>,
) -> SliderEvent {
    let (_, rect) = ui.allocate_space(vec2(width, 16.0));
    thin_slider_at(ui, palette, id, label, value, rect, wheel_step)
}

/// A [`thin_slider`] over `rect`, without a place in `ui`'s layout.
pub fn thin_slider_at(
    ui: &Ui,
    palette: &Palette,
    id: egui::Id,
    label: &str,
    value: f32,
    rect: Rect,
    wheel_step: Option<f32>,
) -> SliderEvent {
    let response = ui.interact(rect, id, Sense::click_and_drag());
    let mut drag = ui.data(|data| data.get_temp::<SliderDrag>(id));
    let (pressed, down) = ui.input(|input| {
        (
            input.pointer.primary_pressed(),
            input.pointer.primary_down(),
        )
    });
    let released = response.drag_stopped_by(egui::PointerButton::Primary)
        || response.clicked_by(egui::PointerButton::Primary);
    if drag.is_some() && (pressed || !down && !released || !response.enabled()) {
        cancel_slider_drag(ui, id);
        drag = None;
    }
    // A window resize can move the track under a stationary pointer.
    // Stay on the scale where the gesture began until the next press.
    let track = drag.map_or(rect, |drag| drag.track);
    let pointer_value = response
        .interact_pointer_pos()
        .filter(|_| track.width() > 0.0)
        .map(|pos| ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0));
    let mut event = SliderEvent::None;
    if released {
        cancel_slider_drag(ui, id);
        if let Some(v) = pointer_value.or_else(|| drag.map(|d| d.value)) {
            event = SliderEvent::Committed(v);
        }
    } else if response.is_pointer_button_down_on()
        && down
        && let Some(v) = pointer_value
    {
        ui.data_mut(|data| data.insert_temp(id, SliderDrag { track, value: v }));
        event = SliderEvent::Dragging(v);
    }
    if let Some(step) = wheel_step
        && response.enabled()
    {
        let notches = wheel_notches(ui, &response);
        if notches != 0 {
            event = SliderEvent::Committed((value + step * notches as f32).clamp(0.0, 1.0));
        }
    }
    let step = wheel_step.unwrap_or(0.01);
    let focused = response.has_focus();
    if focused {
        ui.memory_mut(|memory| {
            memory.set_focus_lock_filter(
                response.id,
                egui::EventFilter {
                    horizontal_arrows: true,
                    ..Default::default()
                },
            )
        });
    }
    if response.enabled() {
        ui.input(|input| {
            use egui::accesskit::{Action, ActionData};
            let mut change = input.num_accesskit_action_requests(response.id, Action::Increment)
                as i32
                - input.num_accesskit_action_requests(response.id, Action::Decrement) as i32;
            if focused {
                change += input.num_presses(egui::Key::ArrowRight) as i32
                    - input.num_presses(egui::Key::ArrowLeft) as i32;
            }
            if change != 0 {
                event = SliderEvent::Committed((value + change as f32 * step).clamp(0.0, 1.0));
            }
            for request in input.accesskit_action_requests(response.id, Action::SetValue) {
                if let Some(ActionData::NumericValue(value)) = request.data
                    && value.is_finite()
                {
                    event = SliderEvent::Committed((value / 100.0).clamp(0.0, 1.0) as f32);
                }
            }
        });
    }
    let shown = match &event {
        SliderEvent::Dragging(v) => *v,
        SliderEvent::Committed(v) => *v,
        SliderEvent::None => drag.map_or(value, |d| d.value),
    };
    response
        .widget_info(|| egui::WidgetInfo::slider(ui.is_enabled(), f64::from(shown) * 100.0, label));
    ui.ctx().accesskit_node_builder(response.id, |node| {
        use egui::accesskit::Action;
        node.set_min_numeric_value(0.0);
        node.set_max_numeric_value(100.0);
        node.set_numeric_value_step(f64::from(step) * 100.0);
        node.add_action(Action::SetValue);
        if shown > 0.0 {
            node.add_action(Action::Decrement);
        }
        if shown < 1.0 {
            node.add_action(Action::Increment);
        }
    });
    if ui.is_rect_visible(rect) {
        let active =
            response.hovered() || response.has_focus() || response.dragged() || drag.is_some();
        let bar = Rect::from_center_size(rect.center(), vec2(rect.width(), 4.0));
        let track_color = if palette.dark {
            Color32::from_white_alpha(50)
        } else {
            Color32::from_black_alpha(40)
        };
        ui.painter().rect_filled(bar, 2.0, track_color);
        let filled = Rect::from_min_max(
            bar.min,
            pos2(bar.left() + bar.width() * shown.clamp(0.0, 1.0), bar.max.y),
        );
        let fill = if active { palette.accent } else { palette.text };
        ui.painter().rect_filled(filled, 2.0, fill);
        if active {
            ui.painter()
                .circle_filled(pos2(filled.right(), bar.center().y), 6.0, palette.text);
        }
    }
    event
}

/// A tab-like chip row: returns the newly selected index, if any.
pub fn chips<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    options: &[(T, &str)],
    current: T,
) -> Option<T> {
    let mut selected = None;
    let id = ui.next_auto_id();
    chip_row(ui, id, palette.window, |ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in options {
            let chip = theme::soft_button(ui, palette, None, label, *value == current);
            if chip.clicked() {
                chip.scroll_to_me(None);
                selected = Some(*value);
            }
        }
    });
    selected
}

/// Chips for a list of any length, such as installed skins: they wrap onto as
/// many rows as they need, so every choice is in sight.
pub fn wrapped_chips<T: PartialEq + Copy>(
    ui: &mut Ui,
    palette: &Palette,
    options: &[(T, &str)],
    current: T,
) -> Option<T> {
    let mut selected = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 8.0;
        for (value, label) in options {
            if theme::soft_button(ui, palette, None, label, *value == current).clicked() {
                selected = Some(*value);
            }
        }
    });
    selected
}

/// How wide the fade over a chip row's clipped edge is.
const CHIP_FADE: f32 = 24.0;

/// One row of chips that scrolls when it overflows. It draws no scroll bar,
/// which has no room of its own and would lie over the chips: the clipped
/// chip and a fade into `fill` say there is more. A plain mouse wheel scrolls
/// the row, since most mice have no sideways wheel.
pub fn chip_row(
    ui: &mut Ui,
    id: egui::Id,
    fill: egui::Color32,
    add_contents: impl FnOnce(&mut Ui),
) {
    // The wheel setting holds for the row alone, set and put back rather
    // than kept in a scope of its own: a Ui per row cost more than the
    // setting.
    let style = std::sync::Arc::clone(ui.style());
    ui.style_mut().always_scroll_the_only_direction = true;
    let row = egui::ScrollArea::horizontal()
        .id_salt(id)
        .animated(false)
        .auto_shrink([false, true])
        .scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden)
        .show(ui, |ui| ui.horizontal(add_contents).response.rect);
    ui.set_style(style);
    // egui reports the viewport before vertical auto-shrink. Match the
    // actual filter height without moving the fade as the row scrolls.
    let rect = row.inner_rect.intersect(row.inner);
    let hidden = row.content_size.x - row.state.clamped_offset().x - rect.width();
    if hidden > 0.5 && rect.is_positive() {
        let fade = Rect::from_min_max(
            pos2(rect.right() - CHIP_FADE.min(rect.width()), rect.top()),
            rect.max,
        );
        paint_horizontal_gradient(ui, fade, Color32::TRANSPARENT, fill);
    }
}

/// Clear a discarded field's undo history and the selection kept for its menu.
pub(super) fn forget_text_edit(ctx: &egui::Context, id: egui::Id) {
    ctx.memory_mut(|memory| {
        memory.surrender_focus(id);
        memory.data.remove::<egui::text_edit::TextEditState>(id);
        memory
            .data
            .remove::<egui::text::CCursorRange>(id.with("edit-menu-selection"));
    });
}

/// A text input with the native clipboard actions and a selection-aware menu.
pub fn text_edit(ui: &mut Ui, locale: Locale, edit: egui::TextEdit<'_>) -> egui::Response {
    // Since 0.37 egui makes a text field at least a widget (`interact_size`)
    // tall. Spotifast's fields take their height from their text and the
    // frame drawn around them, as before.
    let interact_height = ui.spacing().interact_size.y;
    ui.spacing_mut().interact_size.y = 0.0;
    let mut output = edit.show(ui);
    ui.spacing_mut().interact_size.y = interact_height;
    let response = &output.response;
    let selection_id = response.id.with("edit-menu-selection");
    // egui moves the caret on any mouse-button press and clears a selection
    // when a popup takes focus. Keep the field's previous selection while its
    // edit menu is opening or open.
    let keep_selection = response.context_menu_opened()
        || response.secondary_clicked()
        || (response.contains_pointer()
            && ui.input(|input| input.pointer.button_pressed(egui::PointerButton::Secondary)));
    if keep_selection {
        if let Some(range) = ui.data(|data| data.get_temp::<egui::text::CCursorRange>(selection_id))
        {
            output.state.cursor.set_char_range(Some(range));
            output.state.clone().store(ui.ctx(), response.id);
        }
    } else if let Some(range) = output.state.cursor.char_range() {
        ui.data_mut(|data| data.insert_temp(selection_id, range));
    }
    let selected = output
        .state
        .cursor
        .char_range()
        .is_some_and(|range| !range.is_empty());
    response.context_menu(|ui| {
        for (label, enabled, command) in [
            (
                gettext(locale, "Cut"),
                selected,
                egui::ViewportCommand::RequestCut,
            ),
            (
                gettext(locale, "Copy"),
                selected,
                egui::ViewportCommand::RequestCopy,
            ),
            (
                gettext(locale, "Paste"),
                true,
                egui::ViewportCommand::RequestPaste,
            ),
        ] {
            if ui
                .add_enabled(enabled, egui::Button::new(label.as_ref()))
                .clicked()
            {
                // Menu clicks take focus. Restore this field before the native
                // integration delivers the clipboard event on the next frame.
                response.request_focus();
                ui.ctx().send_viewport_cmd(command);
                ui.close();
            }
        }
        ui.separator();
        if ui.button(gettext(locale, "Select all").as_ref()).clicked() {
            let end = output.galley.job.text.chars().count();
            output
                .state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(0),
                    egui::text::CCursor::new(end),
                )));
            output.state.clone().store(ui.ctx(), response.id);
            response.request_focus();
            ui.close();
        }
    });
    output.response.response
}

/// A text field with a leading search icon.
pub fn search_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
) -> egui::Response {
    let height = 34.0;
    let (rect, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let fill = if has_focus {
        palette.surface_hover
    } else {
        palette.surface
    };
    ui.painter().rect_filled(rect, height / 2.0, fill);
    if has_focus {
        ui.painter().rect_stroke(
            rect,
            height / 2.0,
            Stroke::new(1.5, palette.text.gamma_multiply(0.6)),
            egui::StrokeKind::Inside,
        );
    }
    let icon_rect =
        Rect::from_center_size(pos2(rect.left() + 18.0, rect.center().y), Vec2::splat(16.0));
    Icon::Search
        .image(palette.secondary, 16.0)
        .paint_at(ui, icon_rect);
    let field_rect = Rect::from_min_max(
        pos2(rect.left() + 34.0, rect.top() + 1.0),
        pos2(rect.right() - 30.0, rect.bottom() - 1.0),
    );
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(field_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    // A right-to-left query is shown in reading order. The glyphs stay in
    // the buffer's order, flagged by direction, so the caret follows them.
    let text_color = palette.text;
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _wrap_width: f32| {
        let mut galley = ui
            .painter()
            .layout_job(egui::text::LayoutJob::simple_singleline(
                buffer.as_str().to_owned(),
                theme::regular(14.0),
                text_color,
            ));
        crate::bidi::reorder(&mut galley);
        galley
    };
    let response = text_edit(
        &mut child,
        locale,
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(egui::RichText::new(hint).color(palette.dim))
            .font(theme::regular(14.0))
            .text_color(palette.text)
            .frame(egui::Frame::NONE)
            .desired_width(field_rect.width())
            .align(egui::Align2::LEFT_CENTER)
            .layouter(&mut layouter),
    );
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(hint));
    if !text.is_empty() {
        // The box must fit what `theme::icon_button` allocates around the
        // glyph; a smaller child makes egui clamp its centered layout to
        // the child's top edge, dropping the glyph below the midline.
        let clear_size = 15.0;
        let clear_rect = Rect::from_center_size(
            pos2(rect.right() - 17.0, rect.center().y),
            Vec2::splat(clear_size + theme::ICON_BUTTON_PAD),
        );
        let mut clear = ui.new_child(
            UiBuilder::new()
                .max_rect(clear_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(
            &mut clear,
            Icon::X,
            clear_size,
            palette.secondary,
            palette.text,
            &gettext(locale, "Clear"),
        )
        .clicked()
        {
            text.clear();
            ui.memory_mut(|memory| memory.request_focus(id));
        }
    }
    response
}

/// Official Spotify Desktop style global pill search bar (44 px tall) with
/// leading magnifier, clear button when non-empty, and a Browse button on the
/// right separated by a vertical divider.
#[allow(clippy::too_many_arguments)]
pub fn global_search_bar(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &mut String,
    hint: &str,
    width: f32,
    on_browse: bool,
) -> (egui::Response, bool) {
    let height = 44.0;
    let (rect, box_resp) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
    let has_focus = ui.memory(|memory| memory.has_focus(id));
    let hovered = box_resp.hovered() || ui.rect_contains_pointer(rect);
    let fill = if has_focus || hovered {
        palette.surface_hover
    } else {
        palette.surface
    };
    ui.painter().rect_filled(rect, height / 2.0, fill);
    if has_focus {
        ui.painter().rect_stroke(
            rect,
            height / 2.0,
            Stroke::new(2.0, palette.text),
            egui::StrokeKind::Inside,
        );
    } else if hovered {
        ui.painter().rect_stroke(
            rect,
            height / 2.0,
            Stroke::new(1.0, palette.outline),
            egui::StrokeKind::Inside,
        );
    }
    let icon_color = if has_focus || hovered {
        palette.text
    } else {
        palette.secondary
    };
    // At high zoom a single trailing slot alternates between Browse and
    // Clear. Reserve it before editing so a keystroke cannot move the caret
    // under a button or activate a different target in the same frame.
    let compact = width < 164.0;
    let clear_visible = !text.is_empty();
    let browse_visible = !compact || !clear_visible;
    let left_reserve = if compact { 12.0 } else { 44.0 };
    let right_reserve = if compact {
        42.0
    } else if clear_visible {
        72.0
    } else {
        48.0
    };
    let field_rect = Rect::from_min_max(
        pos2(rect.left() + left_reserve, rect.top() + 2.0),
        pos2(rect.right() - right_reserve, rect.bottom() - 2.0),
    );
    // Behind the editor, capture the leading icon and vertical padding.
    // The text editor remains the only keyboard stop in this region.
    let hit_rect = Rect::from_min_max(rect.min, pos2(field_rect.right(), rect.bottom()));
    let focus_field = ui
        .interact(hit_rect, id.with("search-padding"), Sense::CLICK)
        .on_hover_cursor(egui::CursorIcon::Text)
        .clicked();
    let icon_only = field_rect.width() < 60.0;
    if !compact || (icon_only && !clear_visible && !has_focus) {
        let icon_rect =
            Rect::from_center_size(pos2(rect.left() + 22.0, rect.center().y), Vec2::splat(20.0));
        Icon::Search.image(icon_color, 20.0).paint_at(ui, icon_rect);
    }
    let placeholder = if icon_only {
        std::borrow::Cow::Borrowed("")
    } else if field_rect.width() < 188.0 {
        gettext(locale, "Search")
    } else {
        std::borrow::Cow::Borrowed(hint)
    };
    let mut child = ui.new_child(
        UiBuilder::new()
            .max_rect(field_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    child.shrink_clip_rect(field_rect);
    let text_color = palette.text;
    let mut layouter = |ui: &egui::Ui, buffer: &dyn egui::TextBuffer, _wrap_width: f32| {
        let mut galley = ui
            .painter()
            .layout_job(egui::text::LayoutJob::simple_singleline(
                buffer.as_str().to_owned(),
                theme::regular(14.5),
                text_color,
            ));
        crate::bidi::reorder(&mut galley);
        galley
    };
    let mut response = text_edit(
        &mut child,
        locale,
        egui::TextEdit::singleline(text)
            .id(id)
            .hint_text(egui::RichText::new(placeholder.as_ref()).color(palette.secondary))
            .font(theme::regular(14.5))
            .text_color(palette.text)
            .frame(egui::Frame::NONE)
            .desired_width(field_rect.width())
            .align(egui::Align2::LEFT_CENTER)
            .layouter(&mut layouter),
    );
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(hint));

    if focus_field {
        response.request_focus();
    }
    if clear_visible {
        let clear_size = 16.0;
        let clear_rect = Rect::from_center_size(
            pos2(
                rect.right() - if compact { 21.0 } else { 54.0 },
                rect.center().y,
            ),
            Vec2::splat(clear_size + theme::ICON_BUTTON_PAD),
        );
        let mut clear = ui.new_child(
            UiBuilder::new()
                .max_rect(clear_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if theme::icon_button(
            &mut clear,
            Icon::X,
            clear_size,
            palette.secondary,
            palette.text,
            &gettext(locale, "Clear"),
        )
        .clicked()
        {
            text.clear();
            response.mark_changed();
            response.request_focus();
        }
    }

    if !browse_visible {
        return (response, false);
    }
    let divider_x = rect.right() - 40.0;
    ui.painter().vline(
        divider_x,
        (rect.top() + 10.0)..=(rect.bottom() - 10.0),
        Stroke::new(1.0, palette.dim.gamma_multiply(0.55)),
    );
    let browse_rect = Rect::from_center_size(
        pos2(rect.right() - 21.0, rect.center().y),
        Vec2::splat(28.0),
    );
    let browse_resp = ui.interact(browse_rect, id.with("browse-box"), Sense::click());
    let browse_label = gettext(locale, "Browse all");
    browse_resp.widget_info(|| {
        egui::WidgetInfo::labeled(egui::Role::Button, ui.is_enabled(), &browse_label)
    });
    theme::focus_ring(ui, &browse_resp);
    let browse_color = if on_browse || browse_resp.hovered() || browse_resp.has_focus() {
        palette.text
    } else {
        palette.secondary
    };
    // Paint official Spotify Browse tray/box vector icon (rounded rectangle + top handle + center notch).
    let bc = browse_rect.center();
    let box_rect = Rect::from_center_size(pos2(bc.x, bc.y + 1.5), vec2(17.0, 12.5));
    ui.painter().rect_stroke(
        box_rect,
        CornerRadius::same(3),
        Stroke::new(1.7, browse_color),
        egui::StrokeKind::Middle,
    );
    ui.painter().line_segment(
        [
            pos2(bc.x - 5.5, box_rect.top() - 3.2),
            pos2(bc.x + 5.5, box_rect.top() - 3.2),
        ],
        Stroke::new(1.7, browse_color),
    );
    ui.painter()
        .circle_filled(pos2(bc.x, bc.y + 1.5), 1.8, browse_color);
    let browse_clicked = browse_resp.on_hover_text(browse_label).clicked();

    (response, browse_clicked)
}

/// A toggle drawn as a switch: fastframe-ui's, in the look's switch style.
pub fn switch(ui: &mut Ui, _palette: &Palette, label: &str, on: &mut bool) -> egui::Response {
    let response =
        ui.add(fastframe_ui::Toggle::without_label(on).style(&fastframe_ui::toggle_styles::Switch));
    let checked = *on;
    response.widget_info(|| {
        egui::WidgetInfo::selected(egui::Role::Switch, ui.is_enabled(), checked, label)
    });
    response
}

/// The maintainer's profile, linked from the credit line.
pub const MAINTAINER_URL: &str = "https://github.com/rstarway";

/// "Maintained by rstarway", with the name linking to
/// [`MAINTAINER_URL`]. Returns whether the name was clicked.
pub fn credit(ui: &mut Ui, palette: &Palette, locale: Locale) -> bool {
    // Translators: {name} is replaced by the maintainer's name, shown as a link.
    let sentence = gettext(locale, "Maintained by {name}");
    let (before, after) = sentence.split_once("{name}").unwrap_or((&sentence, ""));
    let mut clicked = false;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = 0.0;
        theme::text(ui, before, theme::regular(13.0), palette.secondary);
        clicked = theme::link(ui, "rstarway", theme::medium(13.0), palette.text)
            .on_hover_text(MAINTAINER_URL)
            .clicked();
        if !after.is_empty() {
            theme::text(ui, after, theme::regular(13.0), palette.secondary);
        }
    });
    clicked
}

/// The width a settings row keeps for its control: switches, fields and
/// most choices fit in it, and a wider control asks for more
/// ([`setting_row_sized`]).
const SETTING_CONTROL_WIDTH: f32 = 260.0;

/// The narrowest a settings row's text may get beside its control before
/// the control moves below it (fastframe-ui's, which the tests check).
#[cfg(test)]
const SETTING_TEXT_MIN_WIDTH: f32 = 140.0;

/// A labelled row in a settings section.
pub fn setting_row(
    ui: &mut Ui,
    palette: &Palette,
    label: &str,
    description: &str,
    control: impl FnOnce(&mut Ui),
) {
    setting_row_sized(ui, palette, label, description, 0.0, control);
}

/// A settings row that only says something: fastframe-ui's setting row
/// with no control.
pub fn setting_note(ui: &mut Ui, _palette: &Palette, label: &str, description: &str) {
    fastframe_ui::SettingItem::new(label)
        .description(description)
        .show_note(ui);
    ui.add_space(10.0);
}

/// A settings row whose control needs `control_width` points, such as a
/// row of choices: fastframe-ui's setting row, which wraps its text before
/// the control and, in a window too narrow for both, puts the control on
/// its own line below the text.
///
/// The control reserves its column, `control_width` and a margin but at
/// least `SETTING_CONTROL_WIDTH`, as Spotifast's rows always kept, so
/// every row's text wraps at the same column whatever its control.
pub fn setting_row_sized(
    ui: &mut Ui,
    _palette: &Palette,
    label: &str,
    description: &str,
    control_width: f32,
    control: impl FnOnce(&mut Ui),
) {
    let reserved = (control_width + 16.0)
        .max(SETTING_CONTROL_WIDTH)
        .min(ui.available_width().floor());
    let mut item = fastframe_ui::SettingItem::new(label);
    if !description.is_empty() {
        item = item.description(description);
    }
    item.show(ui, |ui| {
        ui.set_min_width(reserved);
        control(ui);
    });
    ui.add_space(10.0);
}

/// A labelled text field: the caption sits above the box.
pub fn labeled_field(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    label: &str,
    value: &mut String,
    hint: &str,
    password: bool,
) -> egui::Response {
    let response = ui
        .vertical(|ui| {
            theme::text(ui, label, theme::medium(13.0), palette.text);
            ui.add_space(6.0);
            Frame::new()
                .fill(palette.surface)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::symmetric(12, 10))
                .show(ui, |ui| {
                    text_edit(
                        ui,
                        locale,
                        egui::TextEdit::singleline(value)
                            .hint_text(egui::RichText::new(hint).color(palette.dim))
                            .font(theme::regular(14.0))
                            .password(password)
                            .frame(egui::Frame::NONE)
                            .desired_width(ui.available_width()),
                    )
                })
                .inner
        })
        .inner;
    ui.ctx()
        .accesskit_node_builder(response.id, |node| node.set_label(label));
    response
}

/// Host, port, username, and password in two columns.
pub fn proxy_manual_form(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    host: &mut String,
    port: &mut String,
    username: &mut String,
    password: &mut String,
) -> bool {
    let mut changed = false;
    let mut address_changed = false;
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let half = ((ui.available_width() - 12.0) / 2.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            if labeled_field(
                ui,
                palette,
                locale,
                &gettext(locale, "Host"),
                host,
                "127.0.0.1",
                false,
            )
            .changed()
            {
                changed = true;
                address_changed = true;
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            if labeled_field(
                ui,
                palette,
                locale,
                &gettext(locale, "Port"),
                port,
                "1080",
                false,
            )
            .changed()
            {
                changed = true;
                address_changed = true;
            }
        });
    });
    ui.add_space(10.0);
    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 12.0;
        let half = ((ui.available_width() - 12.0) / 2.0).max(80.0);
        ui.vertical(|ui| {
            ui.set_width(half);
            let label = gettext(locale, "Username");
            if labeled_field(ui, palette, locale, &label, username, &label, false).changed() {
                changed = true;
                address_changed = true;
            }
        });
        ui.vertical(|ui| {
            ui.set_width(half);
            if address_changed {
                password.clear();
            }
            let label = gettext(locale, "Password");
            if labeled_field(ui, palette, locale, &label, password, &label, true).changed() {
                changed = true;
            }
        });
    });
    changed
}

pub fn proxy_scope_note(
    ui: &mut Ui,
    palette: &Palette,
    locale: Locale,
    mode: crate::settings::ProxyMode,
) {
    let note = match mode {
        crate::settings::ProxyMode::Http => gettext(
            locale,
            "Proxy login applies to Web requests. Local playback uses this proxy only without a login.",
        ),
        crate::settings::ProxyMode::Socks => gettext(
            locale,
            "Spotify hostnames are resolved by the proxy. Local playback connects directly.",
        ),
        crate::settings::ProxyMode::Off | crate::settings::ProxyMode::System => return,
    };
    ui.add(
        egui::Label::new(
            egui::RichText::new(note)
                .font(theme::regular(13.0))
                .color(palette.secondary),
        )
        .wrap(),
    );
}

#[cfg(test)]
mod playing_cover_tests {
    use super::*;

    /// The last song's cover stands in for the next one's only right after
    /// the change: not for a song without art, not after a gap, and not for
    /// good when the new cover cannot be had.
    #[test]
    fn the_last_songs_cover_stands_in_only_for_a_moment() {
        let shown = ShownCover {
            url: std::sync::Arc::from("https://i.scdn.co/image/a"),
            seen: 10.0,
        };
        let next = Some("https://i.scdn.co/image/c");
        assert_eq!(
            stand_in(Some(&shown), next, 10.5).as_deref(),
            Some("https://i.scdn.co/image/a")
        );
        assert_eq!(
            stand_in(Some(&shown), None, 10.5),
            None,
            "a song without art"
        );
        assert_eq!(
            stand_in(Some(&shown), Some("https://i.scdn.co/image/a"), 10.5),
            None
        );
        assert_eq!(
            stand_in(Some(&shown), next, 10.0 + PLAYING_COVER_HOLD),
            None,
            "too late"
        );
        assert_eq!(stand_in(None, next, 10.5), None);
    }
}

/// How [`copyable_text`] fits text wider than its row.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CopyFit {
    /// The text wraps, and a narrow column puts the button under it, so
    /// all of it stays readable (a redirect address to type elsewhere).
    Wrap,
    /// One line, cut off with an ellipsis and shown whole on hover, with
    /// the button always beside it (a command to paste).
    OneLine,
}

/// Text to paste somewhere else, such as a redirect address or a command,
/// in monospace, with a Copy button that says Copied for a moment. `fit`
/// says what happens when it is wider than the row; Copy always copies all
/// of it.
pub fn copyable_text(
    ui: &mut egui::Ui,
    palette: &Palette,
    locale: Locale,
    id: egui::Id,
    text: &str,
    size: f32,
    fit: CopyFit,
) {
    const GAP: f32 = 8.0;
    // The Frame's inner margin, on both sides.
    const MARGIN: f32 = 20.0;
    let now = ui.input(|input| input.time);
    let copied = ui
        .data(|data| data.get_temp::<f64>(id))
        .is_some_and(|at| now - at < 2.0);
    let copy = gettext(locale, "Copy");
    // Translators: shown on the Copy button for a moment after it copied.
    let copied_label = gettext(locale, "Copied");
    let body = |ui: &mut egui::Ui, room: Option<f32>| {
        Frame::new()
            .fill(palette.surface)
            .corner_radius(CornerRadius::same(6))
            .inner_margin(Margin::symmetric(10, 6))
            .show(ui, |ui| {
                let label = egui::Label::new(
                    egui::RichText::new(text)
                        .font(egui::FontId::monospace(size))
                        .color(palette.text),
                )
                .selectable(true);
                match room {
                    Some(room) => {
                        ui.set_max_width(room);
                        ui.add(label.truncate());
                    }
                    None => {
                        ui.add(label);
                    }
                }
            });
        let label = if copied {
            copied_label.clone()
        } else {
            copy.clone()
        };
        if theme::pill_button(ui, palette, &label, false).clicked() {
            ui.ctx().copy_text(text.to_owned());
            ui.data_mut(|data| data.insert_temp(id, now));
        }
    };
    match fit {
        CopyFit::Wrap => {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, 6.0);
                body(ui, None);
            });
        }
        CopyFit::OneLine => {
            // Room for the wider of the two labels, so the text keeps its
            // width when the button says Copied. pill_button pads 18 points
            // a side.
            let button = [&copy, &copied_label]
                .iter()
                .map(|label| {
                    ui.painter()
                        .layout_no_wrap(label.to_string(), theme::semibold(13.0), palette.text)
                        .size()
                        .x
                })
                .fold(0.0, f32::max)
                + 36.0;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(GAP, 6.0);
                let room = (ui.available_width() - button - GAP - MARGIN).max(40.0);
                body(ui, Some(room));
            });
        }
    }
    if copied {
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_millis(500));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::App;
    use crate::model::{Action, Page};

    #[test]
    fn cover_shade_joins_the_gradient_to_the_corner_arc_at_fractional_offsets() {
        for edge in [Align::TOP, Align::BOTTOM] {
            for size in [vec2(708., 342.), vec2(311., 60.), vec2(11., 9.)] {
                let rect = Rect::from_min_size(pos2(7.25, 30.67), size);
                for scale in [1.0, 1.25, 1.5, 2.0] {
                    let mesh = cover_shade_mesh(rect, edge, 224, scale);
                    let rect = rect.round_to_pixels(scale);
                    assert!(mesh.is_valid());
                    assert_eq!(mesh.calc_bounds(), rect);
                    let (pairs, remainder) = mesh.vertices.as_chunks::<2>();
                    assert!(remainder.is_empty());
                    for (i, rows) in pairs.windows(2).enumerate() {
                        let n = (i * 2) as u32;
                        assert_eq!(
                            &mesh.indices[i * 6..i * 6 + 6],
                            &[n, n + 1, n + 2, n + 2, n + 1, n + 3]
                        );
                        assert!(rows[0][0].pos.y < rows[1][0].pos.y);
                    }
                    let (outer, inner) = if edge == Align::TOP {
                        (pairs[0], pairs[pairs.len() - 1])
                    } else {
                        (pairs[pairs.len() - 1], pairs[0])
                    };
                    assert!(outer[0].pos.x > rect.left() && outer[1].pos.x < rect.right());
                    assert_eq!(outer[0].color.a(), 224);
                    assert_eq!(inner[0].color.a(), 0);
                }
            }
        }
    }

    #[test]
    fn editing_a_proxy_endpoint_clears_its_password_but_password_entry_is_preserved() {
        for label in ["Host", "Port", "Username", "Password"] {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut fields = [
                "127.0.0.1".to_string(),
                "8080".into(),
                "dummy-user".into(),
                "dummy-password".into(),
            ];
            let mut frame = |events| {
                let mut output = ctx.run_ui(
                    egui::RawInput {
                        screen_rect: Some(Rect::from_min_size(
                            egui::Pos2::ZERO,
                            vec2(600.0, 400.0),
                        )),
                        events,
                        ..Default::default()
                    },
                    |ui| {
                        let [host, port, username, password] = &mut fields;
                        proxy_manual_form(
                            ui,
                            &Palette::dark(),
                            Locale::English,
                            host,
                            port,
                            username,
                            password,
                        );
                    },
                );
                output.textures_delta.clear();
                output
            };
            let tree = frame(vec![]).platform_output.accesskit_update.unwrap();
            let target = tree
                .nodes
                .iter()
                .find(|(_, node)| {
                    node.label() == Some(label)
                        && matches!(
                            node.role(),
                            egui::accesskit::Role::TextInput | egui::accesskit::Role::PasswordInput
                        )
                })
                .expect("labeled proxy field")
                .0;
            frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: target,
                    action: egui::accesskit::Action::Focus,
                    data: None,
                },
            )]);
            frame(vec![egui::Event::Text("x".into())]);
            if label == "Password" {
                assert!(fields[3].contains("dummy-password"));
                assert!(fields[3].contains('x'));
            } else {
                assert!(
                    fields[3].is_empty(),
                    "{label} must clear the previous endpoint's password"
                );
            }
        }
    }

    struct TextMenu {
        ctx: egui::Context,
        text: String,
        multiline: bool,
        response: Option<egui::Response>,
    }

    impl TextMenu {
        fn new(multiline: bool) -> Self {
            let ctx = egui::Context::default();
            ctx.enable_accesskit();
            theme::install(&ctx);
            let mut menu = Self {
                ctx,
                text: "Björk 音楽".into(),
                multiline,
                response: None,
            };
            menu.frame(vec![]);
            menu
        }

        fn frame(&mut self, events: Vec<egui::Event>) -> egui::FullOutput {
            let mut output = self.ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))),
                    events,
                    ..Default::default()
                },
                |ui| {
                    self.response = Some(if self.multiline {
                        text_edit(
                            ui,
                            Locale::English,
                            egui::TextEdit::multiline(&mut self.text).id_source("edit"),
                        )
                    } else {
                        search_field(
                            ui,
                            &Palette::dark(),
                            Locale::English,
                            egui::Id::unique("edit"),
                            &mut self.text,
                            "Search",
                            300.0,
                        )
                    });
                },
            );
            output.textures_delta.clear();
            output
        }

        fn select(&mut self, start: usize, end: usize) {
            self.response.as_ref().unwrap().request_focus();
            self.frame(vec![]);
            let response = self.response.as_ref().unwrap();
            let mut state = egui::TextEdit::load_state(&self.ctx, response.id).unwrap();
            state
                .cursor
                .set_char_range(Some(egui::text::CCursorRange::two(
                    egui::text::CCursor::new(start),
                    egui::text::CCursor::new(end),
                )));
            state.store(&self.ctx, response.id);
            response.request_focus();
            self.frame(vec![]);
        }

        fn open(&mut self) -> egui::accesskit::TreeUpdate {
            let pos = self.response.as_ref().unwrap().rect.center();
            self.frame(vec![
                egui::Event::PointerMoved(pos),
                egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Secondary,
                    pressed: true,
                    modifiers: egui::Modifiers::NONE,
                },
            ]);
            self.frame(vec![egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            }]);
            self.frame(vec![]).platform_output.accesskit_update.unwrap()
        }

        fn choose(&mut self, label: &str) -> egui::FullOutput {
            let tree = self.open();
            let (target, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .expect(label);
            assert!(!node.is_disabled(), "{label} is disabled");
            self.frame(vec![egui::Event::AccessKitActionRequest(
                egui::accesskit::ActionRequest {
                    target_tree: egui::accesskit::TreeId::ROOT,
                    target_node: *target,
                    action: egui::accesskit::Action::Click,
                    data: None,
                },
            )])
        }
    }

    #[test]
    fn text_menu_preserves_selection_and_uses_native_clipboard_events() {
        for multiline in [false, true] {
            let mut menu = TextMenu::new(multiline);
            menu.select(6, 8);
            let output = menu.choose("Copy");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestCopy)
            );
            // The native integration delivers these events after reading the
            // clipboard. Keep tests independent of the user's real clipboard.
            let output = menu.frame(vec![egui::Event::Copy]);
            assert!(
                output
                    .platform_output
                    .commands
                    .contains(&egui::OutputCommand::CopyText("音楽".into()))
            );
            assert_eq!(menu.text, "Björk 音楽");

            let output = menu.choose("Cut");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestCut)
            );
            menu.frame(vec![egui::Event::Cut]);
            assert_eq!(menu.text, "Björk ");
            assert!(menu.response.as_ref().unwrap().changed());

            menu.frame(vec![egui::Event::Key {
                key: egui::Key::Z,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::COMMAND,
            }]);
            assert_eq!(menu.text, "Björk 音楽", "menu edits keep keyboard undo");

            menu.select(0, 5);
            let output = menu.choose("Paste");
            assert!(
                output.viewport_output[&egui::ViewportId::ROOT]
                    .commands
                    .contains(&egui::ViewportCommand::RequestPaste)
            );
            menu.frame(vec![egui::Event::Paste("新しい".into())]);
            assert_eq!(menu.text, "新しい 音楽");
            assert!(menu.response.as_ref().unwrap().changed());

            menu.choose("Select all");
            menu.frame(vec![egui::Event::Text("replacement".into())]);
            assert_eq!(menu.text, "replacement");
            assert!(menu.response.as_ref().unwrap().has_focus());
        }
    }

    #[test]
    fn text_menu_disables_cut_and_copy_without_a_selection() {
        let mut menu = TextMenu::new(false);
        menu.select(2, 2);
        let tree = menu.open();
        for label in ["Cut", "Copy"] {
            let (_, node) = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label))
                .unwrap();
            assert!(node.is_disabled(), "{label} needs a selection");
        }
    }

    /// The clear button sits on the search pill's midline. The button
    /// allocates its glyph plus [`theme::ICON_BUTTON_PAD`] on every side,
    /// so the box handed to it must be that wide: in a tighter one egui
    /// clamps the centered layout to the box's top edge and the glyph
    /// lands below the midline.
    #[test]
    fn the_clear_button_sits_on_the_search_pill_midline() {
        use egui::accesskit::Role;
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        theme::install(&ctx);
        let mut text = "michael".to_string();
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(600.0, 400.0))),
                ..Default::default()
            },
            |ui| {
                search_field(
                    ui,
                    &Palette::dark(),
                    Locale::English,
                    egui::Id::unique("clear-midline"),
                    &mut text,
                    "Search",
                    300.0,
                );
            },
        );
        output.textures_delta.clear();
        let tree = output
            .platform_output
            .accesskit_update
            .expect("screen-reader tree");
        let midline = |label: &str, role: Role| {
            let bounds = tree
                .nodes
                .iter()
                .find(|(_, node)| node.label() == Some(label) && node.role() == role)
                .unwrap_or_else(|| panic!("missing {label:?} {role:?}"))
                .1
                .bounds()
                .expect("bounds");
            (bounds.y0 + bounds.y1) / 2.0
        };
        let field = midline("Search", Role::TextInput);
        let clear = midline("Clear", Role::Button);
        assert!(
            (field - clear).abs() < 0.6,
            "the clear button must sit on the search pill's midline: got {clear}, expected {field}"
        );
    }

    fn test_app() -> App {
        crate::app::tests::isolated_app(&crate::backend::Waker::default(), "widgets")
    }

    fn run_on(
        ctx: &egui::Context,
        size: Vec2,
        clip: Rect,
        events: Vec<egui::Event>,
        mut f: impl FnMut(&mut Ui),
    ) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(pos2(0.0, 0.0), size)),
            events,
            ..Default::default()
        };
        let mut output = ctx.run_ui(input, |ui| {
            ui.set_clip_rect(clip);
            f(ui);
        });
        output.textures_delta.clear();
    }

    #[test]
    fn thin_slider_keeps_the_pressed_scale_during_resize() {
        let ctx = egui::Context::default();
        let id = egui::Id::unique("resize-slider");
        let size = vec2(400.0, 100.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let frame = |width, events| {
            let mut event = SliderEvent::None;
            run_on(&ctx, size, clip, events, |ui| {
                event = thin_slider(ui, &Palette::dark(), id, "Seek", 0.2, width, None);
            });
            event
        };
        frame(100.0, vec![]);
        let pos = ctx.read_response(id).unwrap().rect.center();
        let button = |pos, pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: egui::Modifiers::NONE,
        };
        frame(
            100.0,
            vec![egui::Event::PointerMoved(pos), button(pos, true)],
        );
        let end = pos + vec2(25.0, 0.0);
        let moved = frame(100.0, vec![egui::Event::PointerMoved(end)]);
        assert!(matches!(moved, SliderEvent::Dragging(v) if (v - 0.75).abs() < 0.001));
        let resized = frame(300.0, vec![]);
        assert!(matches!(resized, SliderEvent::Dragging(v) if (v - 0.75).abs() < 0.001));
        let released = frame(300.0, vec![button(end, false)]);
        assert!(matches!(released, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
        let fresh = frame(300.0, vec![button(end, true), button(end, false)]);
        assert!(matches!(fresh, SliderEvent::Committed(v) if (v - 0.25).abs() < 0.001));
    }

    #[test]
    fn thin_slider_responds_on_press_and_commits_without_movement() {
        for enabled in [true, false] {
            let ctx = egui::Context::default();
            let id = egui::Id::unique("press-slider");
            let size = vec2(300.0, 100.0);
            let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
            let frame = |events| {
                let mut event = SliderEvent::None;
                run_on(&ctx, size, clip, events, |ui| {
                    ui.add_enabled_ui(enabled, |ui| {
                        event =
                            thin_slider(ui, &Palette::dark(), id, "Volume", 0.2, 100.0, Some(0.05));
                    });
                });
                event
            };
            frame(Vec::new());
            let rect = ctx.read_response(id).unwrap().rect;
            let pos = pos2(rect.left() + rect.width() * 0.75, rect.center().y);
            let button = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            let right = |pressed| egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Secondary,
                pressed,
                modifiers: egui::Modifiers::NONE,
            };
            assert!(matches!(
                frame(vec![egui::Event::PointerMoved(pos), right(true)]),
                SliderEvent::None
            ));
            assert!(matches!(frame(vec![right(false)]), SliderEvent::None));
            assert!(ctx.data(|data| data.get_temp::<SliderDrag>(id)).is_none());
            let pressed = frame(vec![egui::Event::PointerMoved(pos), button(true)]);
            if enabled {
                assert!(
                    matches!(pressed, SliderEvent::Dragging(v) if (v - 0.75).abs() < 0.001),
                    "the initial press must preview volume without any mouse movement"
                );
            } else {
                assert!(matches!(pressed, SliderEvent::None));
            }
            let released = frame(vec![button(false)]);
            if enabled {
                assert!(matches!(released, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
                assert!(ctx.data(|data| data.get_temp::<SliderDrag>(id)).is_none());
                // A quick click can arrive entirely within one frame.
                let clicked = frame(vec![button(true), button(false)]);
                assert!(matches!(clicked, SliderEvent::Committed(v) if (v - 0.75).abs() < 0.001));
            } else {
                assert!(matches!(released, SliderEvent::None));
            }
        }
    }
    fn run(size: Vec2, clip: Rect, events: Vec<egui::Event>, f: impl FnMut(&mut Ui)) {
        run_on(&egui::Context::default(), size, clip, events, f);
    }

    #[test]
    fn full_home_grids_share_space_across_complete_rows() {
        for (width, columns) in [
            (240.0, 1),
            (502.0, 3),
            (918.0, 5),
            (1634.0, 8),
            (2376.0, 12),
        ] {
            let layout = CardLayout::section_layout(width);
            let remaining = width - layout.width() * columns as f32;
            assert!((0.0..12.0).contains(&remaining), "{width}: {remaining}");
            assert!(layout.art() >= 128.0);
        }
    }

    #[test]
    fn home_shelf_uses_the_gutter_without_widening_the_page() {
        let ctx = egui::Context::default();
        for (width, art) in [(918.0, CARD_ART), (1610.0, 172.0)] {
            let outer = vec2(width + 80.0, 480.0);
            let mut first = None;
            let mut last = None;
            let mut output = ctx.run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, outer)),
                    ..Default::default()
                },
                |ui| {
                    let area = ui.available_rect_before_wrap().shrink2(vec2(40.0, 0.0));
                    let mut page = ui.new_child(UiBuilder::new().max_rect(area));
                    home_shelf(
                        &mut page,
                        &Palette::dark(),
                        Locale::English,
                        "albums",
                        ShelfHeading::Plain("Albums"),
                        |ui, layout| {
                            assert_eq!(layout.art(), art);
                            for i in 0..10 {
                                let (rect, _) = ui.allocate_exact_size(
                                    vec2(layout.width(), 240.0),
                                    Sense::click(),
                                );
                                let cover = rect.shrink(12.0);
                                if i == 0 {
                                    first = Some(cover.left());
                                }
                                if i == 8 {
                                    last = Some(cover.left());
                                }
                            }
                        },
                    );
                    assert!(page.min_rect().right() <= area.right() + 0.5);
                },
            );
            output.textures_delta.clear();
            assert_eq!(first, Some(40.0));
            if width > WIDE_HOME_MIN {
                assert_eq!(last, Some(40.0 + 8.0 * 196.0));
            }
        }
    }

    #[test]
    fn shelf_arrows_page_clamp_and_leave_cards_alone() {
        assert_eq!(CardLayout::STANDARD.step(918.0), 537.0);
        assert_eq!(CardLayout::STANDARD.step(120.0), 120.0);
        for palette in [Palette::dark(), Palette::light()] {
            let ctx = egui::Context::default();
            crate::motion::apply(&ctx, true);
            let mut clicks = 0;
            let mut frame = |width: f32, events| {
                let size = vec2(width, 420.0);
                let mut left = 0.0;
                let mut id = egui::Id::NULL;
                run_on(
                    &ctx,
                    size,
                    Rect::from_min_size(egui::Pos2::ZERO, size),
                    events,
                    |ui| {
                        id = ui.make_persistent_id(egui::IdSalt::new("cards"));
                        shelf_cards(
                            ui,
                            &palette,
                            Locale::English,
                            "cards",
                            CardLayout::STANDARD,
                            |ui| {
                                for i in 0..9 {
                                    let (rect, hit) = ui.allocate_exact_size(
                                        vec2(CARD_WIDTH, 180.0),
                                        Sense::click(),
                                    );
                                    if i == 0 {
                                        left = rect.left();
                                    }
                                    if hit.clicked() {
                                        clicks += 1;
                                    }
                                }
                            },
                        );
                    },
                );
                let arrow = |next| {
                    ctx.read_response(id.with(("step", next)))
                        .map(|r| r.rect.center())
                };
                (left, arrow(false), arrow(true))
            };
            let click = |pos| {
                let press = |pressed| egui::Event::PointerButton {
                    pos,
                    button: egui::PointerButton::Primary,
                    pressed,
                    modifiers: egui::Modifiers::NONE,
                };
                vec![egui::Event::PointerMoved(pos), press(true), press(false)]
            };
            let width = 918.0;
            let (start, previous, next) = frame(width, vec![]);
            assert!(previous.is_none());
            let next = next.expect("a clipped row offers Next");
            frame(width, click(next));
            for _ in 0..3 {
                frame(width, vec![]);
            }
            let (middle, previous, _) = frame(width, vec![]);
            assert!(
                (start - middle - CardLayout::STANDARD.step(width)).abs() < 1.0,
                "{start} {middle}"
            );
            assert!(previous.is_some());
            frame(width, click(next));
            for _ in 0..3 {
                frame(width, vec![]);
            }
            let (end, previous, next) = frame(width, vec![]);
            assert!(end < middle && next.is_none());
            frame(width, click(previous.unwrap()));
            for _ in 0..3 {
                frame(width, vec![]);
            }
            assert!(frame(width, vec![]).0 > end);
            for _ in 0..2 {
                frame(2000.0, vec![]);
            }
            let (_, previous, next) = frame(2000.0, vec![]);
            assert!(previous.is_none() && next.is_none());
            assert_eq!(clicks, 0);
        }
    }

    #[test]
    fn background_and_clipped_placeholders_do_not_request_frames() {
        use crate::power::Budget::*;
        use std::time::Duration;
        for (budget, reduced, clipped, animate) in [
            (Normal, false, false, true),
            (Normal, false, true, false),
            (Normal, true, false, false),
            (Saver, false, false, false),
            (Background, false, false, false),
        ] {
            let ctx = egui::Context::default();
            crate::motion::apply(&ctx, reduced);
            let draw = || {
                let mut out = ctx.run_ui(egui::RawInput::default(), |ui| {
                    if clipped {
                        ui.set_clip_rect(Rect::NOTHING);
                    }
                    skeleton_rows(ui, &Palette::dark(), Locale::English, budget, 5);
                });
                out.textures_delta.clear();
                out.viewport_output[&egui::ViewportId::ROOT].repaint_delay
            };
            for _ in 0..3 {
                draw();
            }
            let delay = draw();
            assert_eq!(
                delay < Duration::from_millis(100),
                animate,
                "{budget:?} reduced={reduced} clipped={clipped} delay={delay:?}"
            );
        }
    }

    #[test]
    fn chip_fade_stays_inside_the_filter_row() {
        for (width, expected) in [(100.0, 0), (600.0, 1)] {
            let fill = egui::Color32::from_rgb(12, 34, 56);
            let mut bounds = Rect::NOTHING;
            let mut output = egui::Context::default().run_ui(
                egui::RawInput {
                    screen_rect: Some(Rect::from_min_size(egui::Pos2::ZERO, vec2(300.0, 500.0))),
                    ..Default::default()
                },
                |ui| {
                    chip_row(ui, egui::Id::unique("filters"), fill, |ui| {
                        bounds = ui.allocate_space(vec2(width, 30.0)).1;
                    });
                },
            );
            output.textures_delta.clear();
            let mut count = 0;
            for shape in output.shapes {
                if let egui::Shape::Mesh(mesh) = shape.shape
                    && mesh.vertices.iter().any(|v| v.color == fill)
                {
                    count += 1;
                    for vertex in &mesh.vertices {
                        assert!(
                            bounds.contains(vertex.pos),
                            "{:?} outside {bounds:?}",
                            vertex.pos
                        );
                    }
                }
            }
            assert_eq!(count, expected);
        }
    }

    #[test]
    fn virtual_rows_only_build_visible_indices() {
        let mut painted = Vec::new();
        let size = vec2(400.0, 240.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 10_000, 40.0, |_, index| painted.push(index));
        });
        assert!(
            painted.len() < 20,
            "a long list must not build every row: {} painted",
            painted.len()
        );
        assert!(!painted.is_empty());
        assert_eq!(painted[0], 0);
        assert!(
            painted.windows(2).all(|pair| pair[1] == pair[0] + 1),
            "visible indices must be consecutive"
        );
    }

    #[test]
    fn virtual_rows_keep_full_height_when_scrolled() {
        let mut painted = Vec::new();
        let mut span = 0.0;
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_max(pos2(0.0, 400.0), pos2(400.0, 600.0));
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            virtual_rows(ui, 10_000, 40.0, |ui, index| {
                painted.push(index);
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            });
            span = ui.cursor().top() - start;
        });
        assert!(
            (span - 10_000.0 * 40.0).abs() < 1.0,
            "scroll height must match the full list, got {span}"
        );
        assert!(
            painted.first().copied().unwrap_or(0) >= 8,
            "rows above the clip must be skipped: {painted:?}"
        );
        assert!(
            painted.last().copied().unwrap_or(0) < 20,
            "rows below the clip must be skipped: {painted:?}"
        );
        assert!(painted.len() < 20);
    }

    #[test]
    fn a_click_on_a_visible_virtual_row_still_fires() {
        let ctx = egui::Context::default();
        let size = vec2(400.0, 240.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut row0 = Rect::NOTHING;
        run_on(&ctx, size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 500, 40.0, |ui, index| {
                let (rect, _) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if index == 0 {
                    row0 = rect;
                }
            });
        });
        let pos = row0.center();
        let mut clicked = None;
        let events = vec![
            egui::Event::PointerMoved(pos),
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: true,
                modifiers: egui::Modifiers::NONE,
            },
            egui::Event::PointerButton {
                pos,
                button: egui::PointerButton::Primary,
                pressed: false,
                modifiers: egui::Modifiers::NONE,
            },
        ];
        run_on(&ctx, size, clip, events, |ui| {
            virtual_rows(ui, 500, 40.0, |ui, index| {
                let (_, response) =
                    ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::click());
                if response.clicked() {
                    clicked = Some(index);
                }
            });
        });
        assert_eq!(clicked, Some(0));
    }

    #[test]
    fn load_more_asks_when_the_list_end_is_near() {
        let mut app = test_app();
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 5, 40.0, |ui, _| {
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            });
            load_more_when_near_end(ui, &mut app, Page::Albums, true);
        });
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Albums))),
            "a short list must request the next page: {:?}",
            app.actions
        );
    }

    #[test]
    fn load_more_waits_until_a_long_list_is_near_the_end() {
        let mut app = test_app();
        let size = vec2(400.0, 200.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_rows(ui, 10_000, 40.0, |_, _| {});
            load_more_when_near_end(ui, &mut app, Page::Albums, true);
        });
        assert!(
            app.actions.is_empty(),
            "the top of a long list must not page: {:?}",
            app.actions
        );

        run(
            size,
            Rect::from_min_max(pos2(0.0, 399_200.0), pos2(400.0, 400_000.0)),
            Vec::new(),
            |ui| {
                virtual_rows(ui, 10_000, 40.0, |_, _| {});
                load_more_when_near_end(ui, &mut app, Page::Albums, true);
            },
        );
        assert!(
            app.actions
                .iter()
                .any(|action| matches!(action, Action::LoadMore(Page::Albums))),
            "scrolling near the end must page: {:?}",
            app.actions
        );
    }

    #[test]
    fn virtual_rows_keep_the_gap_a_for_loop_would() {
        let size = vec2(400.0, 800.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        let mut loop_span = 0.0;
        let mut virt_span = 0.0;
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            for _ in 0..8 {
                ui.allocate_exact_size(vec2(ui.available_width(), 40.0), Sense::hover());
            }
            loop_span = ui.cursor().top() - start;
        });
        run(size, clip, Vec::new(), |ui| {
            let start = ui.cursor().top();
            let gap = ui.spacing().item_spacing.y;
            virtual_rows(ui, 8, 40.0 + gap, |ui, _| {
                let width = ui.available_width();
                ui.allocate_exact_size(vec2(width, 40.0), Sense::hover());
                ui.allocate_space(vec2(width, gap));
            });
            virt_span = ui.cursor().top() - start;
        });
        assert!(
            loop_span > 8.0 * 40.0,
            "a for-loop keeps item spacing: {loop_span}"
        );
        assert!(
            (loop_span - virt_span).abs() < 1.0,
            "playing-next style virtual rows must keep that spacing: loop={loop_span} virtual={virt_span}"
        );
    }

    #[test]
    fn virtual_wrapped_cards_keep_widget_ids_when_the_first_row_changes() {
        use std::collections::HashMap;
        let ctx = egui::Context::default();
        let size = vec2(400.0, 800.0);
        let mut top_ids = HashMap::new();
        run_on(
            &ctx,
            size,
            Rect::from_min_size(pos2(0.0, 0.0), vec2(400.0, 220.0)),
            Vec::new(),
            |ui| {
                virtual_wrapped_cards(ui, 40, 180.0, |ui, index| {
                    let response = ui.button(format!("Card {index}"));
                    top_ids.insert(index, response.id);
                });
            },
        );
        let mut scrolled_ids = HashMap::new();
        run_on(
            &ctx,
            size,
            Rect::from_min_max(pos2(0.0, 400.0), pos2(400.0, 620.0)),
            Vec::new(),
            |ui| {
                virtual_wrapped_cards(ui, 40, 180.0, |ui, index| {
                    let response = ui.button(format!("Card {index}"));
                    scrolled_ids.insert(index, response.id);
                });
            },
        );
        let shared = top_ids
            .keys()
            .find(|index| scrolled_ids.contains_key(index))
            .copied()
            .expect("a card must remain built after the first visible row changes");
        assert_eq!(
            top_ids[&shared], scrolled_ids[&shared],
            "card {shared} must keep its widget id when earlier rows leave the clip"
        );
    }

    #[test]
    fn virtual_wrapped_cards_only_build_visible_rows() {
        let mut painted = Vec::new();
        let size = vec2(400.0, 220.0);
        let clip = Rect::from_min_size(pos2(0.0, 0.0), size);
        run(size, clip, Vec::new(), |ui| {
            virtual_wrapped_cards(ui, 200, 180.0, |_, index| painted.push(index));
        });
        assert!(
            painted.len() < 40,
            "a long grid must not build every card: {} painted",
            painted.len()
        );
        assert!(!painted.is_empty());
        assert_eq!(painted[0], 0);
    }

    fn song(uri: &str) -> PlayableItem {
        PlayableItem::from(Track {
            uri: uri.to_string(),
            ..Default::default()
        })
    }

    #[test]
    fn track_row_selection_preserves_transparency_and_focus_without_an_outline() {
        for mut palette in [Palette::dark(), Palette::light()] {
            // A vivid custom accent must not tint a selected row either.
            palette.accent = Color32::from_rgb(255, 0, 90);
            for (picked, focused) in [(true, false), (true, true), (false, true)] {
                let mut app = test_app();
                app.backend.shutdown();
                app.palette = palette;
                let ctx = egui::Context::default();
                theme::install(&ctx);
                theme::apply(&ctx, &palette);
                let item = song("spotify:track:selected");
                let context = RowContext::Queue;
                let mut rect = Rect::NOTHING;
                let mut id = egui::Id::NULL;
                let mut draw = || {
                    let mut output = ctx.run_ui(
                        egui::RawInput {
                            screen_rect: Some(Rect::from_min_size(
                                egui::Pos2::ZERO,
                                vec2(760.0, 520.0),
                            )),
                            events: vec![egui::Event::PointerGone],
                            ..Default::default()
                        },
                        |ui| {
                            let (response, _) = track_row_response(
                                ui,
                                &mut app,
                                TrackRow {
                                    index: 0,
                                    number: Some(1),
                                    item: &item,
                                    context: &context,
                                    show_cover: false,
                                    show_album: false,
                                    added_at: None,
                                    added_by: None,
                                    show_added_by: false,
                                    show_plays: false,
                                    compact: false,
                                    thin: false,
                                    shift: 0.0,
                                    picked,
                                    picked_songs: &[],
                                    picked_positions: &[],
                                    position: None,
                                },
                            );
                            rect = response.rect;
                            id = response.id;
                            if focused {
                                response.request_focus();
                            }
                        },
                    );
                    output.textures_delta.clear();
                    output
                };
                draw();
                let output = draw();
                let fills: Vec<_> = output
                    .shapes
                    .iter()
                    .filter_map(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(shape) if shape.rect == rect => Some(shape.fill),
                        _ => None,
                    })
                    .collect();
                assert_eq!(
                    fills,
                    [if picked {
                        palette
                            .secondary
                            .gamma_multiply(if focused { 0.30 } else { 0.20 })
                    } else {
                        palette
                            .surface_hover
                            .gamma_multiply(if palette.dark { 0.7 } else { 1.0 })
                    }]
                );
                if focused {
                    assert!(ctx.memory(|memory| memory.has_focus(id)));
                }
                assert!(
                    output.shapes.iter().all(|shape| match &shape.shape {
                        egui::epaint::Shape::Rect(shape)
                            if shape.rect == rect || shape.rect == rect.expand(2.0) =>
                        {
                            shape.stroke == Stroke::NONE
                                && (shape.rect != rect
                                    || shape.corner_radius == CornerRadius::same(6))
                        }
                        _ => true,
                    }),
                    "row selection and focus must not add a border or change the row shape"
                );
                assert_eq!(rect.height(), theme::ROW_HEIGHT);
                assert!(app.actions.is_empty());
            }
        }
    }

    #[test]
    fn dragging_a_picked_row_carries_the_whole_selection() {
        let first = song("spotify:track:first");
        let second = song("spotify:track:second");
        let dragged = dragged_items(&second, true, &[first.clone(), second.clone()]);
        assert_eq!(
            dragged.iter().map(PlayableItem::uri).collect::<Vec<_>>(),
            [first.uri(), second.uri()],
            "the sidebar receives every selected row in table order"
        );
    }

    #[test]
    fn dragging_multiple_songs_labels_the_first_and_the_rest() {
        let track = DragTrack {
            title: "Fitraten (VDJ Fly LoFi)".into(),
            image: None,
            items: vec![
                PlayableItem::from(Track {
                    name: "Kora Panna".into(),
                    ..Default::default()
                }),
                PlayableItem::from(Track {
                    name: "Fitraten (VDJ Fly LoFi)".into(),
                    ..Default::default()
                }),
            ],
            from: None,
            source_playlist: None,
        };
        assert_eq!(drag_label(Locale::English, &track), "Kora Panna + 1 more");
    }

    /// Draws a settings row in a window `width` points wide with a control
    /// `control_width` points wide; returns the description's and the
    /// control's bounds.
    fn setting_row_bounds(
        width: f32,
        control_width: f32,
    ) -> (egui::accesskit::Rect, egui::accesskit::Rect) {
        let ctx = egui::Context::default();
        ctx.enable_accesskit();
        crate::theme::install(&ctx);
        let palette = crate::theme::Palette::dark();
        // Long enough to wrap, as a translation of a short English line can be.
        let description = "Höhere Bitraten verbrauchen mehr Daten und Cache-Speicher, \
            besonders unterwegs, und brauchen länger, bis die Wiedergabe beginnt, wenn die \
            Verbindung langsam ist.";
        let mut output = ctx.run_ui(
            egui::RawInput {
                screen_rect: Some(egui::Rect::from_min_size(
                    egui::Pos2::ZERO,
                    egui::vec2(width, 600.0),
                )),
                ..Default::default()
            },
            |ui| {
                super::setting_row_sized(
                    ui,
                    &palette,
                    "Audioqualität",
                    description,
                    control_width,
                    |ui| {
                        let _ = ui.add_sized(
                            [control_width.max(40.0), 28.0],
                            egui::Button::new("The control"),
                        );
                    },
                );
            },
        );
        output.textures_delta.clear();
        let tree = output.platform_output.accesskit_update.unwrap();
        let bounds = |label: &str| {
            tree.nodes
                .iter()
                .find(|(_, node)| {
                    [node.label(), node.value()]
                        .into_iter()
                        .flatten()
                        .any(|text| text.starts_with(label))
                })
                .and_then(|(_, node)| node.bounds())
                .unwrap_or_else(|| panic!("{label} is drawn"))
        };
        (bounds("Höhere Bitraten"), bounds("The control"))
    }

    /// A settings row whose control is wider than the usual 260 points,
    /// like the audio quality choices, wraps its description before the
    /// control instead of running underneath it.
    #[test]
    fn a_setting_row_wraps_its_description_before_a_wide_control() {
        let (text, control) = setting_row_bounds(1000.0, 600.0);
        assert!(
            text.x1 <= control.x0,
            "the description ends at {} but the control starts at {}",
            text.x1,
            control.x0
        );
    }

    /// #574: in a narrow window a wide control leaves no room beside it,
    /// so it goes below the text rather than squeezing the text into a
    /// column one letter wide.
    #[test]
    fn a_setting_row_puts_a_control_that_leaves_no_room_below_its_text() {
        let (text, control) = setting_row_bounds(560.0, 600.0);
        assert!(
            text.width() >= super::SETTING_TEXT_MIN_WIDTH as f64,
            "the description is only {} points wide",
            text.width()
        );
        assert!(
            control.y0 >= text.y1,
            "the control starts at {} but the description ends at {}",
            control.y0,
            text.y1
        );
    }

    /// Ordinary controls stay beside the text while it has room, as they
    /// always did; only a window too narrow for both moves them below.
    #[test]
    fn an_ordinary_setting_row_keeps_its_control_beside_the_text() {
        let (below, beside) = setting_row_bounds(380.0, 0.0);
        assert!(
            beside.y0 >= below.y1,
            "a window too narrow for both puts the control below: {below:?} {beside:?}"
        );
        let (text, control) = setting_row_bounds(460.0, 0.0);
        // Stacked, the description would run under the control's column.
        assert!(
            text.x1 <= control.x0,
            "the control moved: description {text:?}, control {control:?}"
        );
    }

    /// Covers are painted well below their pixel size, so they are sampled
    /// through mipmaps: without them a 640 pixel cover on a 148 point card
    /// shows stair-stepped edges and grain.
    #[test]
    fn covers_are_uploaded_with_mipmaps() {
        let ctx = egui::Context::default();
        egui_extras::install_image_loaders(&ctx);
        let mut encoded = std::io::Cursor::new(Vec::new());
        image::RgbImage::from_pixel(64, 64, image::Rgb([20, 30, 40]))
            .write_to(&mut encoded, image::ImageFormat::Png)
            .unwrap();
        let uri = "bytes://mipmapped-cover.png";
        ctx.include_bytes(uri, encoded.into_inner());
        let palette = theme::Palette::dark();
        let started = std::time::Instant::now();
        while !ctx
            .tex_manager()
            .read()
            .allocated()
            .any(|(_, meta)| meta.name == uri)
        {
            assert!(
                started.elapsed() < std::time::Duration::from_secs(10),
                "the cover never loaded"
            );
            let mut output = ctx.run_ui(egui::RawInput::default(), |ui| {
                let rect = Rect::from_min_size(pos2(0.0, 0.0), vec2(148.0, 148.0));
                paint_cover(ui, &palette, Some(uri), rect, 6.0, Icon::Disc, None);
            });
            output.textures_delta.clear();
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
        let manager = ctx.tex_manager();
        let manager = manager.read();
        let (_, meta) = manager
            .allocated()
            .find(|(_, meta)| meta.name == uri)
            .unwrap();
        assert_eq!(meta.options, crate::images::COVER_TEXTURE);
        assert_eq!(meta.options.mipmap_mode, Some(egui::TextureFilter::Linear));
    }
}
