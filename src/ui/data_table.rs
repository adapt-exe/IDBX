use std::collections::BTreeSet;

use egui::epaint::{RectShape, StrokeKind};
use egui::{
    Align, Align2, Color32, ComboBox, EventFilter, FontFamily, FontId, Frame, Id, Key, Layout,
    Margin, Modifiers, Painter, Rect, RichText, ScrollArea, Sense, Stroke, TextEdit, Ui, Vec2,
    pos2,
};

use crate::data::{CellValue, ColumnDef, ColumnKind, QueryResult, SortDirection, SortSpec};
use crate::theme::ResolvedTheme;
use crate::ui::icons::{IconKind, paint_hex_cluster_logo, paint_icon};
use crate::ui::theme_bridge::{
    paint_checkbox, paint_pill_button, paint_pill_button_width, paint_soft_shadow,
    paint_sort_chevron,
};
use crate::ui::{EditMove, SelectAllState, UiAction};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveCellEdit {
    pub row_id: u64,
    pub col_idx: usize,
    pub buffer: String,
    pub error: Option<String>,
    pub request_focus: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AddColumnDraft {
    pub open: bool,
    pub name: String,
    pub kind: ColumnKind,
    pub nullable: bool,
    pub error: Option<String>,
    pub request_focus: bool,
}

impl Default for AddColumnDraft {
    fn default() -> Self {
        Self {
            open: false,
            name: String::new(),
            kind: ColumnKind::Text,
            nullable: true,
            error: None,
            request_focus: false,
        }
    }
}

pub struct DataTableProps<'a> {
    pub table_filter_id: Id,
    pub cell_edit_id: Id,
    pub add_column_input_id: Id,
    pub has_active_dataset: bool,
    pub query_input: &'a mut String,
    pub result: &'a QueryResult,
    pub active_sort: Option<&'a SortSpec>,
    pub selected_rows: &'a BTreeSet<u64>,
    pub selected_cell: Option<(u64, usize)>,
    pub active_edit: &'a mut Option<ActiveCellEdit>,
    pub add_column_draft: &'a mut AddColumnDraft,
    pub parse_error: Option<&'a str>,
    pub operation_error: Option<&'a str>,
    pub input_locked: bool,
    pub theme: &'a ResolvedTheme,
}

const CHECKBOX_COL_W: f32 = 42.0;

pub fn show(ui: &mut Ui, mut props: DataTableProps<'_>) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let theme = props.theme;
    let c = &theme.colors;

    let card_rect = ui.available_rect_before_wrap();
    if card_rect.width() <= 4.0 || card_rect.height() <= 4.0 {
        return actions;
    }
    paint_soft_shadow(ui.painter(), card_rect, theme.radii.card, theme.shadows.panel);
    ui.painter().add(RectShape::filled(
        card_rect,
        theme.radii.card,
        c.table_bg.gamma_multiply(theme.opacity.table_surface),
    ));

    let bottom_pad = (f32::from(theme.radii.card.sw) * 0.35).clamp(2.0, 6.0);
    let inner_left = card_rect.left() + 1.0;
    let inner_top = card_rect.top() + 1.0;
    let inner_rect = Rect::from_min_max(
        pos2(inner_left, inner_top),
        pos2(
            (card_rect.right() - 1.0).max(inner_left + 2.0),
            (card_rect.bottom() - bottom_pad).max(inner_top + 2.0),
        ),
    );
    let mut card_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("data_table_card")
            .max_rect(inner_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    card_ui.set_clip_rect(inner_rect);
    card_ui.spacing_mut().item_spacing = Vec2::ZERO;

    let banner_error = props.parse_error.or(props.operation_error);
    if !props.has_active_dataset {
        if let Some(error_msg) = banner_error {
            paint_error_strip(&mut card_ui, error_msg, theme);
        }
        paint_empty_workspace_onboarding(&mut card_ui, theme, &mut actions);
    } else {
        paint_inline_filter_bar(
            &mut card_ui,
            &mut props.query_input,
            props.table_filter_id,
            !props.input_locked,
            theme,
            &mut actions,
        );

        paint_action_toolbar(
            &mut card_ui,
            props.selected_rows.len(),
            props.add_column_draft.open,
            theme,
            &mut actions,
        );

        if props.add_column_draft.open {
            paint_add_column_strip(
                &mut card_ui,
                props.add_column_input_id,
                props.add_column_draft,
                !props.input_locked,
                theme,
                &mut actions,
            );
        }

        if let Some(error_msg) = banner_error {
            paint_error_strip(&mut card_ui, error_msg, theme);
        }
        if let Some(edit_err) = props.active_edit.as_ref().and_then(|e| e.error.as_deref()) {
            paint_error_strip(&mut card_ui, edit_err, theme);
        }

        paint_table_scroll_grid(
            &mut card_ui,
            props.cell_edit_id,
            props.result,
            props.active_sort,
            props.selected_rows,
            props.selected_cell,
            props.active_edit,
            theme,
            &mut actions,
        );
    }

    ui.painter().add(RectShape::new(
        card_rect,
        theme.radii.card,
        Color32::TRANSPARENT,
        Stroke::new(1.0, c.border_subtle),
        StrokeKind::Inside,
    ));

    actions
}

fn paint_empty_workspace_onboarding(
    ui: &mut Ui,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let avail = ui.available_rect_before_wrap();
    let block_w = (avail.width() - 48.0).clamp(240.0, 560.0);
    let block_h = (avail.height() - 24.0).clamp(180.0, 260.0);
    let block_rect = Rect::from_center_size(avail.center(), Vec2::new(block_w, block_h));

    let mut center_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("empty_workspace_onboarding")
            .max_rect(block_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    center_ui.spacing_mut().item_spacing = Vec2::new(10.0, 12.0);

    let (logo_rect, _) = center_ui.allocate_exact_size(Vec2::splat(36.0), Sense::hover());
    paint_hex_cluster_logo(center_ui.painter(), logo_rect, c.table_text_muted);

    center_ui.label(
        RichText::new("No Table Selected")
            .font(FontId::new(
                theme.typography.heading_size * 1.15,
                FontFamily::Proportional,
            ))
            .color(c.table_text),
    );
    center_ui.label(
        RichText::new("Create a new SQLite table, import CSV/JSON data, or open an existing .db file.")
            .font(FontId::new(
                theme.typography.small_size,
                FontFamily::Proportional,
            ))
            .color(c.table_text_muted),
    );

    center_ui.add_space(4.0);
    center_ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::splat(8.0);
        if paint_pill_button_width(
            ui,
            "onboard_create_table",
            "Create New Table",
            Some(IconKind::Plus),
            true,
            Some(156.0),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::OpenNewTableBuilder);
        }
        if paint_pill_button_width(
            ui,
            "onboard_import_data",
            "Import CSV / JSON",
            Some(IconKind::Upload),
            false,
            Some(156.0),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::PromptImportData);
        }
        if paint_pill_button_width(
            ui,
            "onboard_open_sqlite",
            "Open SQLite (.db)",
            Some(IconKind::Database),
            false,
            Some(156.0),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::PromptOpenSqlite);
        }
    });
}

fn paint_action_toolbar(
    ui: &mut Ui,
    selected_count: usize,
    add_col_open: bool,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let frame_resp = Frame::NONE
        .fill(c.table_header_bg)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(6.0, 4.0);

                if paint_pill_button(
                    ui,
                    "tb_add_row",
                    "Add Row",
                    Some(IconKind::Plus),
                    true,
                    theme,
                )
                .clicked()
                {
                    actions.push(UiAction::AddDefaultRow);
                }

                if paint_pill_button(
                    ui,
                    "tb_add_col",
                    "Add Column",
                    Some(IconKind::Layers),
                    add_col_open,
                    theme,
                )
                .clicked()
                {
                    actions.push(UiAction::ToggleAddColumnStrip);
                }

                let del_label = format!("Delete ({selected_count})");
                let del_resp = paint_pill_button(
                    ui,
                    "tb_delete_rows",
                    &del_label,
                    Some(IconKind::Trash),
                    false,
                    theme,
                );
                if selected_count > 0 && del_resp.clicked() {
                    actions.push(UiAction::DeleteSelectedRows);
                }

                if paint_pill_button(
                    ui,
                    "tb_import_data",
                    "Import Data",
                    Some(IconKind::Upload),
                    false,
                    theme,
                )
                .clicked()
                {
                    actions.push(UiAction::PromptImportData);
                }

                if paint_pill_button(
                    ui,
                    "tb_export_csv",
                    "Export CSV",
                    Some(IconKind::Download),
                    false,
                    theme,
                )
                .clicked()
                {
                    actions.push(UiAction::PromptExportCsv);
                }
            });
        });

    let bar_rect = frame_resp.response.rect;
    ui.painter().hline(
        bar_rect.left()..=bar_rect.right(),
        bar_rect.bottom(),
        Stroke::new(1.0, c.table_grid_border),
    );
}

fn paint_add_column_strip(
    ui: &mut Ui,
    input_id: Id,
    draft: &mut AddColumnDraft,
    interactive: bool,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    if interactive && draft.request_focus {
        ui.ctx().memory_mut(|m| m.request_focus(input_id));
        draft.request_focus = false;
    }
    let frame_resp = Frame::NONE
        .fill(c.input_well_bg)
        .inner_margin(Margin::symmetric(12, 6))
        .show(ui, |ui| {
            ui.set_min_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing = Vec2::new(8.0, 4.0);

                let name_resp = ui.add(
                    TextEdit::singleline(&mut draft.name)
                        .id(input_id)
                        .interactive(interactive)
                        .desired_width(140.0)
                        .font(FontId::new(
                            theme.typography.mono_size,
                            FontFamily::Monospace,
                        ))
                        .hint_text("column_name"),
                );

                ComboBox::from_id_salt("add_col_kind_combo")
                    .width(114.0)
                    .selected_text(draft.kind.label())
                    .show_ui(ui, |ui| {
                        for kind in ColumnKind::ALL {
                            ui.selectable_value(&mut draft.kind, kind, kind.label());
                        }
                    });

                ui.checkbox(&mut draft.nullable, "Null");

                let submit_clicked = paint_pill_button_width(
                    ui,
                    "add_col_submit_btn",
                    "Add",
                    Some(IconKind::Check),
                    true,
                    Some(72.0),
                    theme,
                )
                .clicked();

                let enter_submit =
                    interactive && name_resp.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                if submit_clicked || enter_submit {
                    actions.push(UiAction::SubmitNewColumn {
                        name: draft.name.clone(),
                        kind: draft.kind,
                        nullable: draft.nullable,
                    });
                }

                if paint_pill_button_width(
                    ui,
                    "add_col_cancel_btn",
                    "Cancel",
                    None,
                    false,
                    Some(74.0),
                    theme,
                )
                .clicked()
                {
                    actions.push(UiAction::ToggleAddColumnStrip);
                }
            });
        });

    let rect = frame_resp.response.rect;
    ui.painter().hline(
        rect.left()..=rect.right(),
        rect.bottom(),
        Stroke::new(1.0, c.table_grid_border),
    );

    if let Some(err) = &draft.error {
        paint_error_strip(ui, err, theme);
    }
}

#[allow(clippy::too_many_arguments)]
fn paint_table_scroll_grid(
    ui: &mut Ui,
    cell_edit_id: Id,
    result: &QueryResult,
    active_sort: Option<&SortSpec>,
    selected_rows: &BTreeSet<u64>,
    selected_cell: Option<(u64, usize)>,
    active_edit: &mut Option<ActiveCellEdit>,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let col_widths = compute_column_widths(&result.columns, ui.available_width());
    let total_table_w = CHECKBOX_COL_W + col_widths.iter().sum::<f32>();

    let selected_visible = result
        .rows
        .iter()
        .filter(|row| selected_rows.contains(&row.id))
        .count();
    let select_all_state = SelectAllState::from_counts(selected_visible, result.rows.len());

    ScrollArea::horizontal()
        .id_salt("data_table_h_scroll")
        .auto_shrink([false, false])
        .show(ui, |ui| {
            let content_w = total_table_w.max(ui.available_width());
            paint_table_header(
                ui,
                TableHeaderCtx {
                    content_w,
                    columns: &result.columns,
                    col_widths: &col_widths,
                    active_sort,
                    select_all_state,
                    theme,
                },
                actions,
            );

            ScrollArea::vertical()
                .id_salt("data_table_v_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    if result.rows.is_empty() {
                        paint_empty_rows_body(ui, content_w, result.total_rows == 0, theme, actions);
                        return;
                    }

                    let row_h = theme.spacing.row_height.clamp(24.0, 56.0);
                    for (row_idx, row) in result.rows.iter().enumerate() {
                        let is_selected = selected_rows.contains(&row.id);
                        paint_table_row(
                            ui,
                            TableRowCtx {
                                cell_edit_id,
                                content_w,
                                row_h,
                                row_idx,
                                row_id: row.id,
                                cells: &row.cells,
                                columns: &result.columns,
                                col_widths: &col_widths,
                                is_selected,
                                selected_cell,
                                theme,
                            },
                            active_edit,
                            actions,
                        );
                    }
                    let _ = c;
                });
        });
}

fn paint_empty_rows_body(
    ui: &mut Ui,
    content_w: f32,
    table_is_empty: bool,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let (empty_rect, _) = ui.allocate_exact_size(Vec2::new(content_w, 112.0), Sense::hover());

    if table_is_empty {
        ui.painter().text(
            pos2(empty_rect.center().x, empty_rect.center().y - 18.0),
            Align2::CENTER_CENTER,
            "This table has no rows yet",
            FontId::new(theme.typography.body_size, FontFamily::Proportional),
            c.table_text_muted,
        );
        let btn_rect = Rect::from_center_size(
            pos2(empty_rect.center().x, empty_rect.center().y + 18.0),
            Vec2::new(146.0, 32.0),
        );
        let mut btn_ui = ui.new_child(
            egui::UiBuilder::new()
                .id_salt("empty_table_add_first_row")
                .max_rect(btn_rect)
                .layout(Layout::centered_and_justified(egui::Direction::LeftToRight)),
        );
        if paint_pill_button_width(
            &mut btn_ui,
            "add_first_row_btn",
            "Add First Row",
            Some(IconKind::Plus),
            true,
            Some(144.0),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::AddDefaultRow);
        }
    } else {
        ui.painter().text(
            empty_rect.center(),
            Align2::CENTER_CENTER,
            "No rows match the current filter",
            FontId::new(theme.typography.body_size, FontFamily::Proportional),
            c.table_text_muted,
        );
    }
}

fn paint_inline_filter_bar(
    ui: &mut Ui,
    query_input: &mut &mut String,
    table_filter_id: Id,
    interactive: bool,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let bar_h = (38.0 * theme.spacing.multiplier).clamp(32.0, 46.0);
    let (bar_rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), bar_h), Sense::hover());

    let search_icon_rect = Rect::from_center_size(
        pos2(bar_rect.left() + 18.0, bar_rect.center().y),
        Vec2::splat(14.0),
    );
    paint_icon(
        ui.painter(),
        search_icon_rect,
        IconKind::Search,
        c.table_text_muted,
        1.45,
    );

    let clear_rect = paint_filter_clear_button(ui, bar_rect, theme, actions);

    let edit_left = bar_rect.left() + 34.0;
    let edit_top = bar_rect.top() + 4.0;
    let edit_rect = Rect::from_min_max(
        pos2(edit_left, edit_top),
        pos2(
            (clear_rect.left() - 8.0).max(edit_left + 8.0),
            (bar_rect.bottom() - 4.0).max(edit_top + 8.0),
        ),
    );

    let mut edit_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("table_filter_edit_wrap")
            .max_rect(edit_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );
    let hint = RichText::new("Filter rows or type SQL (WHERE, ORDER BY, LIMIT)...")
        .color(c.table_text_muted)
        .font(FontId::new(
            theme.typography.small_size,
            FontFamily::Proportional,
        ));
    let response = edit_ui.add(
        TextEdit::singleline(*query_input)
            .id(table_filter_id)
            .interactive(interactive)
            .frame(Frame::NONE)
            .margin(Margin::ZERO)
            .desired_width(edit_rect.width().max(40.0))
            .text_color(c.table_text)
            .font(FontId::new(
                theme.typography.mono_size,
                FontFamily::Monospace,
            ))
            .hint_text(hint),
    );

    if interactive && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter)) {
        actions.push(UiAction::ExecuteQuery((*query_input).clone()));
    }

    ui.painter().hline(
        bar_rect.left()..=bar_rect.right(),
        bar_rect.bottom(),
        Stroke::new(1.0, c.table_grid_border),
    );
}

fn paint_filter_clear_button(
    ui: &mut Ui,
    bar_rect: Rect,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) -> Rect {
    let c = &theme.colors;
    let clear_rect = Rect::from_center_size(
        pos2(bar_rect.right() - 20.0, bar_rect.center().y),
        Vec2::splat(24.0),
    );
    let clear_resp = ui.interact(
        clear_rect,
        ui.make_persistent_id("table_filter_clear"),
        Sense::click(),
    );
    if clear_resp.hovered() {
        ui.painter()
            .add(RectShape::filled(clear_rect, theme.radii.button, c.table_row_hover_bg));
    }
    paint_icon(
        ui.painter(),
        Rect::from_center_size(clear_rect.center(), Vec2::splat(13.0)),
        IconKind::FilterClear,
        if clear_resp.hovered() {
            c.table_text
        } else {
            c.table_text_muted
        },
        1.4,
    );
    if clear_resp.clicked() {
        actions.push(UiAction::ClearFilter);
    }
    clear_rect
}

fn paint_error_strip(ui: &mut Ui, message: &str, theme: &ResolvedTheme) {
    let c = &theme.colors;
    let w = ui.available_width();
    let font = FontId::new(theme.typography.small_size, FontFamily::Monospace);
    let galley = ui
        .painter()
        .layout(message.to_owned(), font, c.status_error, (w - 28.0).max(60.0));
    let h = (galley.size().y + 12.0).max(28.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());
    ui.painter().add(RectShape::new(
        rect,
        0.0,
        c.status_error.gamma_multiply(0.14),
        Stroke::new(1.0, c.status_error.gamma_multiply(0.4)),
        StrokeKind::Inside,
    ));
    ui.painter()
        .galley(pos2(rect.left() + 14.0, rect.top() + 6.0), galley, c.status_error);
}

fn compute_column_widths(columns: &[ColumnDef], available_w: f32) -> Vec<f32> {
    if columns.is_empty() {
        return Vec::new();
    }
    let mut widths: Vec<f32> = columns
        .iter()
        .map(|col| col.width_hint.max(82.0))
        .collect();
    let target_data_w = (available_w - CHECKBOX_COL_W).max(0.0);
    let current_sum: f32 = widths.iter().sum();
    if current_sum < target_data_w && current_sum > 0.0 {
        let extra = target_data_w - current_sum;
        let count = widths.len() as f32;
        for w in &mut widths {
            *w += extra / count;
        }
    }
    widths
}

struct TableHeaderCtx<'a> {
    content_w: f32,
    columns: &'a [ColumnDef],
    col_widths: &'a [f32],
    active_sort: Option<&'a SortSpec>,
    select_all_state: SelectAllState,
    theme: &'a ResolvedTheme,
}

fn paint_table_header(
    ui: &mut Ui,
    ctx: TableHeaderCtx<'_>,
    actions: &mut Vec<UiAction>,
) {
    let theme = ctx.theme;
    let c = &theme.colors;
    let header_h = (theme.spacing.row_height * 1.05).clamp(28.0, 46.0);
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(ctx.content_w, header_h), Sense::hover());
    ui.painter()
        .add(RectShape::filled(row_rect, 0.0, c.table_header_bg));

    let cb_cell = Rect::from_min_size(row_rect.min, Vec2::new(CHECKBOX_COL_W, header_h));
    let cb_resp = ui.interact(
        cb_cell,
        ui.make_persistent_id("table_select_all_cb"),
        Sense::click(),
    );
    let cb_box = Rect::from_center_size(cb_cell.center(), Vec2::splat(16.0));
    paint_checkbox(ui.painter(), cb_box, ctx.select_all_state, theme);
    if cb_resp.clicked() {
        actions.push(UiAction::ToggleSelectAllVisible);
    }

    let grid_stroke = Stroke::new(1.0, c.table_grid_border);
    let mut x = row_rect.left() + CHECKBOX_COL_W;
    ui.painter()
        .vline(x, row_rect.top()..=row_rect.bottom(), grid_stroke);

    let pad_x = theme.spacing.cell_padding_x;
    let header_font = FontId::new(theme.typography.table_header_size, FontFamily::Proportional);

    let col_count = ctx.columns.len();
    for (idx, (col, &col_w)) in ctx.columns.iter().zip(ctx.col_widths.iter()).enumerate() {
        let cell_rect = Rect::from_min_size(pos2(x, row_rect.top()), Vec2::new(col_w, header_h));
        paint_header_cell(
            ui,
            cell_rect,
            idx,
            col,
            ctx.active_sort,
            pad_x,
            &header_font,
            theme,
            actions,
        );
        x += col_w;
        if idx + 1 < col_count {
            ui.painter()
                .vline(x, row_rect.top()..=row_rect.bottom(), grid_stroke);
        }
    }

    ui.painter()
        .hline(row_rect.left()..=row_rect.right(), row_rect.bottom(), grid_stroke);
}

#[allow(clippy::too_many_arguments)]
fn paint_header_cell(
    ui: &mut Ui,
    cell_rect: Rect,
    idx: usize,
    col: &ColumnDef,
    active_sort: Option<&SortSpec>,
    pad_x: f32,
    header_font: &FontId,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let col_resp = ui.interact(
        cell_rect,
        ui.make_persistent_id(format!("table_col_header_{idx}_{}", col.name)),
        Sense::click(),
    );

    if col_resp.hovered() {
        ui.painter()
            .add(RectShape::filled(cell_rect, 0.0, c.table_row_hover_bg));
    }

    let sort_dir = active_sort
        .filter(|s| s.column.eq_ignore_ascii_case(&col.name))
        .map(|s| s.direction);
    let text_col = if sort_dir.is_some() || col_resp.hovered() {
        c.table_text
    } else {
        c.table_text_muted
    };

    let right_aligned = matches!(
        col.kind,
        ColumnKind::AmountCents | ColumnKind::Integer | ColumnKind::Float
    );
    let sort_reserve = if sort_dir.is_some() { 14.0 } else { 0.0 };
    let text_x = if right_aligned {
        cell_rect.right() - pad_x - sort_reserve
    } else {
        cell_rect.left() + pad_x
    };
    let align = if right_aligned {
        Align2::RIGHT_CENTER
    } else {
        Align2::LEFT_CENTER
    };

    let text_clip = Rect::from_min_max(
        pos2(cell_rect.left() + 2.0, cell_rect.top()),
        pos2(
            (cell_rect.right() - if right_aligned { 2.0 } else { 2.0 + sort_reserve })
                .max(cell_rect.left() + 4.0),
            cell_rect.bottom(),
        ),
    );
    let cell_painter = ui.painter().with_clip_rect(text_clip);
    cell_painter.text(
        pos2(text_x, cell_rect.center().y),
        align,
        &col.name,
        header_font.clone(),
        text_col,
    );

    if let Some(dir) = sort_dir {
        let chevron_pos = pos2(cell_rect.right() - pad_x - 3.0, cell_rect.center().y);
        paint_sort_chevron(
            &ui.painter().with_clip_rect(cell_rect),
            chevron_pos,
            dir == SortDirection::Asc,
            c.accent,
        );
    }

    if col_resp.clicked() {
        actions.push(UiAction::ToggleSortColumn(col.name.clone()));
    }
}

struct TableRowCtx<'a> {
    cell_edit_id: Id,
    content_w: f32,
    row_h: f32,
    row_idx: usize,
    row_id: u64,
    cells: &'a [CellValue],
    columns: &'a [ColumnDef],
    col_widths: &'a [f32],
    is_selected: bool,
    selected_cell: Option<(u64, usize)>,
    theme: &'a ResolvedTheme,
}

fn paint_table_row(
    ui: &mut Ui,
    ctx: TableRowCtx<'_>,
    active_edit: &mut Option<ActiveCellEdit>,
    actions: &mut Vec<UiAction>,
) {
    let theme = ctx.theme;
    let c = &theme.colors;
    let (_, row_rect) = ui.allocate_space(Vec2::new(ctx.content_w, ctx.row_h));

    let row_hovered = ui.rect_contains_pointer(row_rect);
    let row_fill = if ctx.is_selected {
        c.table_row_selected_bg
    } else if row_hovered {
        c.table_row_hover_bg
    } else if ctx.row_idx.is_multiple_of(2) {
        c.table_row_even_bg
    } else {
        c.table_row_odd_bg
    };
    ui.painter().add(RectShape::filled(row_rect, 0.0, row_fill));

    let cb_cell = Rect::from_min_size(row_rect.min, Vec2::new(CHECKBOX_COL_W, ctx.row_h));
    let cb_resp = ui.interact(
        cb_cell,
        ui.make_persistent_id(("table_row_cb", ctx.row_id)),
        Sense::click(),
    );
    let cb_box = Rect::from_center_size(cb_cell.center(), Vec2::splat(16.0));
    let cb_state = if ctx.is_selected {
        SelectAllState::Checked
    } else {
        SelectAllState::Unchecked
    };
    paint_checkbox(ui.painter(), cb_box, cb_state, theme);

    if cb_resp.clicked() {
        actions.push(UiAction::ToggleRowSelection(ctx.row_id));
    }

    let grid_stroke = Stroke::new(1.0, c.table_grid_border);
    let mut x = row_rect.left() + CHECKBOX_COL_W;
    ui.painter()
        .vline(x, row_rect.top()..=row_rect.bottom(), grid_stroke);

    let pad_x = theme.spacing.cell_padding_x;
    let col_count = ctx.columns.len();
    for (col_idx, ((cell, col), &col_w)) in ctx
        .cells
        .iter()
        .zip(ctx.columns.iter())
        .zip(ctx.col_widths.iter())
        .enumerate()
    {
        let cell_rect = Rect::from_min_size(pos2(x, row_rect.top()), Vec2::new(col_w, ctx.row_h));
        let is_editing = active_edit
            .as_ref()
            .is_some_and(|e| e.row_id == ctx.row_id && e.col_idx == col_idx);

        if is_editing {
            if let Some(edit) = active_edit.as_mut() {
                paint_inline_cell_editor(
                    ui,
                    ctx.cell_edit_id,
                    cell_rect,
                    edit,
                    col.kind,
                    theme,
                    actions,
                );
            }
        } else {
            let is_selected_cell = ctx.selected_cell == Some((ctx.row_id, col_idx));
            let cell_resp = ui.interact(
                cell_rect,
                ui.make_persistent_id(("table_cell", ctx.row_id, col_idx)),
                Sense::click(),
            );
            paint_table_cell(ui.painter(), cell_rect, cell, col.kind, pad_x, theme);
            if is_selected_cell {
                ui.painter().add(RectShape::new(
                    cell_rect.shrink(0.5),
                    0.0,
                    Color32::TRANSPARENT,
                    Stroke::new(1.5, c.accent),
                    StrokeKind::Inside,
                ));
            }
            if cell_resp.double_clicked() || (cell_resp.clicked() && is_selected_cell) {
                actions.push(UiAction::BeginCellEdit {
                    row_id: ctx.row_id,
                    col_idx,
                });
            } else if cell_resp.clicked() {
                actions.push(UiAction::SelectCell {
                    row_id: ctx.row_id,
                    col_idx,
                });
            }
        }

        x += col_w;
        if col_idx + 1 < col_count {
            ui.painter()
                .vline(x, row_rect.top()..=row_rect.bottom(), grid_stroke);
        }
    }

    ui.painter()
        .hline(row_rect.left()..=row_rect.right(), row_rect.bottom(), grid_stroke);
}

fn paint_inline_cell_editor(
    ui: &mut Ui,
    cell_edit_id: Id,
    cell_rect: Rect,
    edit: &mut ActiveCellEdit,
    kind: ColumnKind,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    let border_col = if edit.error.is_some() {
        c.status_error
    } else {
        c.accent
    };

    ui.painter().add(RectShape::new(
        cell_rect,
        0.0,
        c.input_well_bg,
        Stroke::new(1.5, border_col),
        StrokeKind::Inside,
    ));

    let filter = EventFilter {
        tab: true,
        horizontal_arrows: true,
        vertical_arrows: true,
        escape: true,
    };

    let widget_id = cell_edit_id.with((edit.row_id, edit.col_idx));
    if edit.request_focus {
        ui.ctx().memory_mut(|m| {
            m.request_focus(widget_id);
            m.set_focus_lock_filter(widget_id, filter);
        });
        edit.request_focus = false;
    }

    let mut edit_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt(("inline_cell_editor_wrap", edit.row_id, edit.col_idx))
            .max_rect(cell_rect)
            .layout(Layout::left_to_right(Align::Center)),
    );

    let font = match kind {
        ColumnKind::Text => FontId::new(theme.typography.body_size, FontFamily::Proportional),
        _ => FontId::new(theme.typography.mono_size, FontFamily::Monospace),
    };
    let pad_y = ((cell_rect.height() - font.size) * 0.5)
        .clamp(3.0, 14.0)
        .floor() as i8;

    let resp = edit_ui.add(
        TextEdit::singleline(&mut edit.buffer)
            .id(widget_id)
            .frame(Frame::NONE)
            .margin(Margin::symmetric(6, pad_y))
            .desired_width((cell_rect.width() - 12.0).max(24.0))
            .text_color(c.table_text)
            .font(font)
            .event_filter(filter),
    );

    let mut editor_closing = false;
    let active_in_cell = resp.has_focus() || resp.lost_focus();
    if active_in_cell && ui.ctx().input_mut(|i| i.consume_key(Modifiers::NONE, Key::Escape)) {
        ui.ctx().memory_mut(|m| m.surrender_focus(widget_id));
        actions.push(UiAction::CancelCellEdit);
        editor_closing = true;
    } else if active_in_cell
        && let Some(movement) = ui.ctx().input_mut(|i| {
            if i.consume_key(Modifiers::SHIFT, Key::Tab) {
                Some(EditMove::PrevCol)
            } else if i.consume_key(Modifiers::NONE, Key::Tab) {
                Some(EditMove::NextCol)
            } else {
                None
            }
        })
    {
        actions.push(UiAction::CommitCellEdit { movement });
        editor_closing = true;
    } else if resp.lost_focus() {
        let clicked_inside_cell = ui.input(|i| {
            i.pointer.primary_pressed()
                && i.pointer
                    .interact_pos()
                    .is_some_and(|p| cell_rect.contains(p))
        });
        if clicked_inside_cell {
            ui.ctx().memory_mut(|m| {
                m.request_focus(widget_id);
                m.set_focus_lock_filter(widget_id, filter);
            });
        } else {
            let movement = if ui.input(|i| i.key_pressed(Key::Enter)) {
                EditMove::NextRow
            } else {
                EditMove::Stay
            };
            actions.push(UiAction::CommitCellEdit { movement });
            editor_closing = true;
        }
    }

    if !editor_closing
        && resp.has_focus()
        && !ui.ctx().memory(|m| m.had_focus_last_frame(widget_id))
    {
        ui.ctx().request_discard("lock inline cell editor focus filter");
    }
}

fn paint_table_cell(
    painter: &Painter,
    cell_rect: Rect,
    cell: &CellValue,
    kind: ColumnKind,
    pad_x: f32,
    theme: &ResolvedTheme,
) {
    let c = &theme.colors;
    let text = cell.format_display();
    let (color, font, align, x) = match cell {
        CellValue::Null => (
            c.table_text_muted,
            FontId::new(theme.typography.small_size, FontFamily::Monospace),
            Align2::LEFT_CENTER,
            cell_rect.left() + pad_x,
        ),
        CellValue::AmountCents(_) => {
            let amt_color = match cell.is_positive_amount() {
                Some(true) => c.amount_positive,
                Some(false) => c.amount_negative,
                None => c.amount_neutral,
            };
            (
                amt_color,
                FontId::new(theme.typography.mono_size, FontFamily::Monospace),
                Align2::RIGHT_CENTER,
                cell_rect.right() - pad_x,
            )
        }
        CellValue::Integer(_) | CellValue::Float(_) => (
            c.table_text,
            FontId::new(theme.typography.mono_size, FontFamily::Monospace),
            Align2::RIGHT_CENTER,
            cell_rect.right() - pad_x,
        ),
        CellValue::Timestamp(_) => (
            c.table_text_muted,
            FontId::new(theme.typography.mono_size, FontFamily::Monospace),
            Align2::LEFT_CENTER,
            cell_rect.left() + pad_x,
        ),
        CellValue::Boolean(b) => (
            if *b { c.table_text } else { c.table_text_muted },
            FontId::new(theme.typography.mono_size, FontFamily::Monospace),
            Align2::LEFT_CENTER,
            cell_rect.left() + pad_x,
        ),
        CellValue::Text(_) => {
            let f = match kind {
                ColumnKind::Text => {
                    FontId::new(theme.typography.body_size, FontFamily::Proportional)
                }
                _ => FontId::new(theme.typography.mono_size, FontFamily::Monospace),
            };
            (c.table_text, f, Align2::LEFT_CENTER, cell_rect.left() + pad_x)
        }
    };

    let clip_rect = Rect::from_min_max(
        pos2(cell_rect.left() + 4.0, cell_rect.top()),
        pos2(cell_rect.right() - 4.0, cell_rect.bottom()),
    );
    let clipped = painter.with_clip_rect(clip_rect);
    clipped.text(pos2(x, cell_rect.center().y), align, text, font, color);
}
