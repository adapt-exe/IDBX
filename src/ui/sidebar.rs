use egui::epaint::RectShape;
use egui::{
    Align2, Color32, FontFamily, FontId, Frame, Margin, Rect, Response, ScrollArea, Sense, Stroke,
    Ui, Vec2, pos2,
};

use crate::data::DatasetMeta;
use crate::theme::ResolvedTheme;
use crate::ui::icons::{IconKind, paint_brand_wordmark, paint_icon};
use crate::ui::theme_bridge::{lerp_srgb, paint_corner_brackets, paint_keycap_badge_at};
use crate::ui::{ActiveSidebarItem, UiAction};

pub struct SidebarProps<'a> {
    pub datasets: &'a [DatasetMeta],
    pub active_dataset: Option<&'a str>,
    pub recent_queries: &'a [String],
    pub active_item: &'a ActiveSidebarItem,
    pub theme: &'a ResolvedTheme,
}

struct SidebarRowOpts<'a> {
    id_salt: &'a str,
    label: &'a str,
    icon: Option<IconKind>,
    keycap: Option<&'a str>,
    count_badge: Option<&'a str>,
    active_fill: bool,
    corner_brackets: bool,
    high_contrast: bool,
}

pub fn show(ui: &mut Ui, props: SidebarProps<'_>) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let theme = props.theme;
    let c = &theme.colors;
    let pad = theme.spacing.panel_padding.round().clamp(0.0, 127.0) as i8;

    Frame::NONE
        .fill(c.sidebar_bg.gamma_multiply(theme.opacity.sidebar))
        .inner_margin(Margin::same(pad))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            paint_sidebar_header(ui, theme, &mut actions);
            ui.add_space(6.0);
            paint_divider(ui, c.border_subtle);
            ui.add_space(10.0);

            let new_table_active = matches!(props.active_item, ActiveSidebarItem::NewTable);
            let new_resp = sidebar_nav_row(
                ui,
                SidebarRowOpts {
                    id_salt: "sidebar_new_table",
                    label: "New Table",
                    icon: Some(IconKind::Plus),
                    keycap: Some("⌘ N"),
                    count_badge: None,
                    active_fill: new_table_active,
                    corner_brackets: new_table_active,
                    high_contrast: true,
                },
                theme,
            );
            if new_resp.clicked() {
                actions.push(UiAction::OpenNewTableBuilder);
            }

            ui.add_space(4.0);
            let import_active = matches!(props.active_item, ActiveSidebarItem::ImportData);
            if sidebar_nav_row(
                ui,
                SidebarRowOpts {
                    id_salt: "sidebar_import_data",
                    label: "Import CSV / JSON",
                    icon: Some(IconKind::Upload),
                    keycap: None,
                    count_badge: None,
                    active_fill: import_active,
                    corner_brackets: import_active,
                    high_contrast: false,
                },
                theme,
            )
            .clicked()
            {
                actions.push(UiAction::PromptImportData);
            }

            ui.add_space(2.0);
            let sqlite_active = matches!(props.active_item, ActiveSidebarItem::OpenSqlite);
            if sidebar_nav_row(
                ui,
                SidebarRowOpts {
                    id_salt: "sidebar_open_sqlite",
                    label: "Open SQLite (.db)",
                    icon: Some(IconKind::Database),
                    keycap: None,
                    count_badge: None,
                    active_fill: sqlite_active,
                    corner_brackets: sqlite_active,
                    high_contrast: false,
                },
                theme,
            )
            .clicked()
            {
                actions.push(UiAction::PromptOpenSqlite);
            }

            ui.add_space(10.0);
            paint_divider(ui, c.border_subtle);
            ui.add_space(8.0);

            let small_font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
            ui.label(
                egui::RichText::new("Tables")
                    .font(small_font.clone())
                    .color(c.sidebar_text_muted),
            );
            ui.add_space(4.0);

            if props.datasets.is_empty() {
                ui.label(
                    egui::RichText::new("No tables yet")
                        .font(small_font.clone())
                        .color(c.sidebar_text_muted.gamma_multiply(0.7)),
                );
            } else {
                let avail_h = ui.available_height();
                let tables_max_h = (avail_h * 0.55)
                    .min((avail_h - 90.0).max(32.0))
                    .max(32.0);
                ScrollArea::vertical()
                    .id_salt("sidebar_tables_scroll")
                    .max_height(tables_max_h)
                    .auto_shrink([false, true])
                    .show(ui, |ui| {
                        for ds in props.datasets {
                            let is_active_ds = props
                                .active_dataset
                                .is_some_and(|active| active.eq_ignore_ascii_case(&ds.id));
                            let has_brackets = matches!(
                                props.active_item,
                                ActiveSidebarItem::Dataset(id) if id.eq_ignore_ascii_case(&ds.id)
                            );
                            let (label, icon) = dataset_label_and_icon(ds);
                            let count_badge = ds.row_count.to_string();
                            let resp = sidebar_nav_row(
                                ui,
                                SidebarRowOpts {
                                    id_salt: &format!("sidebar_ds_{}", ds.id),
                                    label,
                                    icon: Some(icon),
                                    keycap: None,
                                    count_badge: Some(&count_badge),
                                    active_fill: is_active_ds,
                                    corner_brackets: has_brackets,
                                    high_contrast: true,
                                },
                                theme,
                            );
                            if resp.clicked() {
                                actions.push(UiAction::SelectDataset(ds.id.clone()));
                            }
                            ui.add_space(2.0);
                        }
                    });
            }

            ui.add_space(12.0);
            paint_divider(ui, c.border_subtle);
            ui.add_space(10.0);

            ui.label(
                egui::RichText::new("Recents")
                    .font(small_font.clone())
                    .color(c.sidebar_text_muted),
            );
            ui.add_space(6.0);

            ScrollArea::vertical()
                .id_salt("sidebar_recents_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if props.recent_queries.is_empty() {
                        ui.label(
                            egui::RichText::new("No recent queries")
                                .font(small_font)
                                .color(c.sidebar_text_muted.gamma_multiply(0.7)),
                        );
                        return;
                    }
                    for (idx, query) in props.recent_queries.iter().enumerate() {
                        let is_selected = matches!(
                            props.active_item,
                            ActiveSidebarItem::RecentQuery(i) if *i == idx
                        );
                        let resp = sidebar_nav_row(
                            ui,
                            SidebarRowOpts {
                                id_salt: &format!("sidebar_recent_{idx}"),
                                label: query,
                                icon: Some(IconKind::Clock),
                                keycap: None,
                                count_badge: None,
                                active_fill: is_selected,
                                corner_brackets: is_selected,
                                high_contrast: false,
                            },
                            theme,
                        );
                        if resp.clicked() {
                            actions.push(UiAction::SelectRecentQuery(idx));
                        }
                        ui.add_space(2.0);
                    }
                });
        });

    actions
}

fn paint_sidebar_header(ui: &mut Ui, theme: &ResolvedTheme, actions: &mut Vec<UiAction>) {
    let c = &theme.colors;
    let width = ui.available_width();
    let (header_rect, _) = ui.allocate_exact_size(Vec2::new(width, 32.0), Sense::hover());

    let wordmark_rect = Rect::from_min_max(
        pos2(header_rect.left() + 4.0, header_rect.center().y - 8.5),
        pos2(
            (header_rect.right() - 62.0).max(header_rect.left() + 24.0),
            header_rect.center().y + 8.5,
        ),
    );
    let wordmark_painter = ui.painter().with_clip_rect(wordmark_rect);
    paint_brand_wordmark(
        &wordmark_painter,
        wordmark_rect,
        &theme.brand_name,
        c.sidebar_text,
    );

    let toggle_rect = Rect::from_center_size(
        pos2(header_rect.right() - 14.0, header_rect.center().y),
        Vec2::splat(26.0),
    );
    if header_icon_button(
        ui,
        "sidebar_collapse_btn",
        toggle_rect,
        IconKind::SidebarToggle,
        theme,
    )
    .clicked()
    {
        actions.push(UiAction::ToggleSidebarCollapsed);
    }

    let search_rect = Rect::from_center_size(
        pos2(header_rect.right() - 44.0, header_rect.center().y),
        Vec2::splat(26.0),
    );
    if header_icon_button(ui, "sidebar_search_btn", search_rect, IconKind::Search, theme).clicked()
    {
        actions.push(UiAction::FocusCommandBar);
    }
}

fn header_icon_button(
    ui: &mut Ui,
    id_salt: &str,
    rect: Rect,
    icon: IconKind,
    theme: &ResolvedTheme,
) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let response = ui.interact(rect, id, Sense::click());
    let c = &theme.colors;
    if response.hovered() {
        ui.painter().add(RectShape::filled(
            rect,
            theme.radii.button,
            c.sidebar_item_hover_bg,
        ));
    }
    let color = if response.hovered() {
        c.sidebar_text
    } else {
        c.sidebar_text_muted
    };
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(15.0));
    paint_icon(ui.painter(), icon_rect, icon, color, 1.5);
    response
}

fn paint_divider(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.left()..=rect.right(), rect.center().y, Stroke::new(1.0, color));
}

fn sidebar_nav_row(ui: &mut Ui, opts: SidebarRowOpts<'_>, theme: &ResolvedTheme) -> Response {
    let c = &theme.colors;
    let height = (34.0 * theme.spacing.multiplier).clamp(28.0, 42.0);
    let width = ui.available_width();
    let id = ui.make_persistent_id(opts.id_salt);
    let (_, rect) = ui.allocate_space(Vec2::new(width, height));
    let response = ui.interact(rect, id, Sense::click());

    let fill = if opts.active_fill {
        c.sidebar_item_active_bg
    } else if response.hovered() {
        c.sidebar_item_hover_bg
    } else {
        Color32::TRANSPARENT
    };

    if fill != Color32::TRANSPARENT {
        ui.painter()
            .add(RectShape::filled(rect, theme.radii.input, fill));
    }

    if opts.corner_brackets {
        paint_corner_brackets(
            ui.painter(),
            rect.shrink(1.0),
            6.5,
            1.4,
            c.selection_handle,
        );
    }

    let fg = if opts.active_fill || response.hovered() || opts.high_contrast {
        c.sidebar_text
    } else {
        lerp_srgb(c.sidebar_text_muted, c.sidebar_text, 0.35)
    };

    let mut left_x = rect.left() + 10.0;
    if let Some(kind) = opts.icon {
        let icon_rect =
            Rect::from_center_size(pos2(left_x + 7.0, rect.center().y), Vec2::splat(14.5));
        paint_icon(ui.painter(), icon_rect, kind, fg, 1.45);
        left_x += 23.0;
    }

    let mut right_limit = rect.right() - 8.0;
    if let Some(badge) = opts.keycap {
        let keycap_rect =
            paint_keycap_badge_at(ui.painter(), pos2(right_limit, rect.center().y), badge, theme);
        right_limit = keycap_rect.left() - 6.0;
    } else if let Some(count) = opts.count_badge {
        let small_font = FontId::new(theme.typography.small_size, FontFamily::Monospace);
        let count_galley =
            ui.painter()
                .layout_no_wrap(count.to_owned(), small_font, c.sidebar_text_muted);
        let pos = pos2(
            right_limit - count_galley.size().x,
            rect.center().y - count_galley.size().y * 0.5,
        );
        right_limit = pos.x - 6.0;
        ui.painter().galley(pos, count_galley, c.sidebar_text_muted);
    }

    let max_text_w = (right_limit - left_x).max(20.0);
    let body_font = FontId::new(theme.typography.body_size, FontFamily::Proportional);
    let truncated = truncate_label_to_width(ui.painter(), opts.label, &body_font, max_text_w);
    ui.painter().text(
        pos2(left_x, rect.center().y),
        Align2::LEFT_CENTER,
        truncated,
        body_font,
        fg,
    );

    response
}

fn truncate_label_to_width(
    painter: &egui::Painter,
    text: &str,
    font: &FontId,
    max_width: f32,
) -> String {
    let full = painter.layout_no_wrap(text.to_owned(), font.clone(), Color32::WHITE);
    if full.size().x <= max_width {
        return text.to_owned();
    }
    let mut out = String::new();
    for ch in text.chars() {
        let mut candidate = out.clone();
        candidate.push(ch);
        candidate.push_str("...");
        let g = painter.layout_no_wrap(candidate, font.clone(), Color32::WHITE);
        if g.size().x > max_width {
            break;
        }
        out.push(ch);
    }
    if out.is_empty() {
        "...".to_owned()
    } else {
        out.push_str("...");
        out
    }
}

fn dataset_label_and_icon(ds: &DatasetMeta) -> (&str, IconKind) {
    match ds.id.to_ascii_lowercase().as_str() {
        "transactions" => ("Transactions", IconKind::TableGrid),
        "accounts" => ("Accounts", IconKind::Layers),
        "queries" => ("Saved Queries", IconKind::Bookmark),
        _ => (ds.display_name.as_str(), IconKind::TableGrid),
    }
}
