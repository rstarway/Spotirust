//! Playlist controls share the table's session sort and the page's search text.

use super::{App, Locale, Page, SortColumn, TableSort, apply_sort, gettext, theme, widgets};
use crate::theme::Icon;
use egui::{Align, Layout, Ui, vec2};
use std::borrow::Cow;

#[derive(Clone, Copy)]
pub(super) struct PlaylistTools<'a> {
    pub page: &'a Page,
    pub cover: Option<(super::HeroImages<'a>, &'a str)>,
    pub has_dates: bool,
    pub show_added_by: bool,
}

fn label(locale: Locale, column: SortColumn) -> Cow<'static, str> {
    match column {
        SortColumn::Index => gettext(locale, "Custom order"),
        SortColumn::Title => crate::i18n::pgettext(locale, "column", "Title"),
        SortColumn::Artist => gettext(locale, "Artist"),
        SortColumn::Album => gettext(locale, "Album"),
        SortColumn::Added => gettext(locale, "Date added"),
        SortColumn::AddedBy => gettext(locale, "Added by"),
        SortColumn::Duration => gettext(locale, "Duration"),
        SortColumn::Plays => gettext(locale, "Plays"),
    }
}

fn selected_sort(column: SortColumn, ascending: bool) -> Option<TableSort> {
    // The absence of a sort preserves the playlist's editable native order.
    (column != SortColumn::Index || !ascending).then_some(TableSort { column, ascending })
}

impl PlaylistTools<'_> {
    fn search_id(self) -> egui::Id {
        egui::Id::unique(("playlist-search", self.page))
    }

    fn expanded(self, ui: &Ui, filter: &str) -> bool {
        let id = self.search_id();
        !filter.is_empty()
            || ui.memory(|m| m.has_focus(id))
            || ui.data(|d| d.get_temp::<bool>(id).unwrap_or_default())
    }

    pub fn fits(self, ui: &Ui, filter: &str) -> bool {
        let button = theme::icon_button_side(ui.ctx(), 17.0);
        let search = if self.expanded(ui, filter) {
            150.0
        } else {
            button
        };
        ui.available_width() >= button + 12.0 + search
    }

    pub fn draw(self, app: &mut App, ui: &mut Ui, filter: &mut String) {
        let palette = app.palette;
        let locale = app.locale;
        let id = self.search_id();
        let expanded = self.expanded(ui, filter);
        let search = gettext(locale, "Search in playlist");
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            let reserved = if expanded {
                150.0
            } else {
                theme::icon_button_side(ui.ctx(), 17.0)
            };
            self.sort_menu(app, ui, reserved);
            if expanded {
                let focus = ui.data_mut(|d| d.remove_temp::<bool>(id).unwrap_or_default());
                let response = widgets::search_field(
                    ui,
                    &palette,
                    locale,
                    id,
                    filter,
                    &search,
                    ui.available_width().min(220.0),
                );
                if focus {
                    response.request_focus();
                } else if (response.lost_focus() || response.has_focus())
                    && ui.input_mut(|i| i.consume_key(egui::Modifiers::NONE, egui::Key::Escape))
                {
                    filter.clear();
                    response.surrender_focus();
                }
            } else if theme::icon_button(
                ui,
                Icon::Search,
                17.0,
                palette.secondary,
                palette.text,
                &search,
            )
            .clicked()
            {
                ui.data_mut(|d| d.insert_temp(id, true));
                ui.ctx().request_repaint();
            }
        });
    }

    fn sort_menu(self, app: &mut App, ui: &mut Ui, reserved: f32) {
        let locale = app.locale;
        let palette = app.palette;
        let sort = app.table_sorts.get(self.page).copied();
        let selected = sort.map_or(SortColumn::Index, |s| s.column);
        let ascending = sort.is_none_or(|s| s.ascending);
        let name = label(locale, selected);
        let hint = gettext(locale, "Sort by {column}").replace("{column}", &name);
        let icon = match sort {
            None => Icon::LayoutList,
            Some(_) if ascending => Icon::ChevronUp,
            Some(_) => Icon::ChevronDown,
        };
        let trigger =
            if ui.available_width() >= reserved + 16.0 + theme::soft_icon_button_width(ui, &name) {
                ui.add(
                    egui::Button::image_and_text(
                        icon.image(palette.secondary, 16.0),
                        egui::RichText::new(name.as_ref())
                            .font(theme::medium(13.0))
                            .color(palette.secondary),
                    )
                    .frame(false)
                    .min_size(vec2(0.0, 32.0)),
                )
                .on_hover_text(&hint)
            } else {
                theme::icon_button(ui, icon, 17.0, palette.secondary, palette.text, &hint)
            };
        fastframe_ui::Menu::new().show(&trigger, |ui| {
            for column in [
                SortColumn::Index,
                SortColumn::Title,
                SortColumn::Artist,
                SortColumn::Album,
                SortColumn::Added,
                SortColumn::AddedBy,
                SortColumn::Duration,
            ] {
                if column != selected
                    && (column == SortColumn::Added && !self.has_dates
                        || column == SortColumn::AddedBy && !self.show_added_by)
                {
                    continue;
                }
                if ui
                    .add(
                        fastframe_ui::MenuItem::new(label(locale, column).as_ref())
                            .checked(column == selected),
                    )
                    .clicked()
                {
                    apply_sort(
                        app,
                        self.page,
                        selected_sort(column, column != SortColumn::Added),
                    );
                }
            }
            ui.separator();
            for (direction, text) in [
                (true, gettext(locale, "Ascending")),
                (false, gettext(locale, "Descending")),
            ] {
                if ui
                    .add(fastframe_ui::MenuItem::new(text.as_ref()).checked(ascending == direction))
                    .clicked()
                {
                    apply_sort(app, self.page, selected_sort(selected, direction));
                }
            }
        });
    }
}
