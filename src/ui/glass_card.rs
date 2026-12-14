use egui::epaint::{RectShape, StrokeKind};
use egui::{
    Align, Align2, Color32, FontFamily, FontId, Layout, Rect, ScrollArea, Sense, Stroke, Ui, Vec2,
    pos2,
};

use crate::data::{
    CellValue, CompareOp, DatasetSummary, FilterLiteral, LogicalOp, Predicate, QueryPlan,
    QueryResult, SortDirection,
};
use crate::theme::ResolvedTheme;
use crate::ui::icons::IconKind;
use crate::ui::theme_bridge::{
    paint_glass_surface, paint_neumorphic_icon_button, paint_pill_button_width, paint_soft_shadow,
};
use crate::ui::{GlassSegment, UiAction};

pub struct GlassCardProps<'a> {
    pub segment: GlassSegment,
    pub summary: &'a DatasetSummary,
    pub dataset_description: &'a str,
    pub result: &'a QueryResult,
    pub plan: &'a QueryPlan,
    pub selected_count: usize,
    pub parse_error: Option<&'a str>,
    pub theme_path: &'a str,
    pub theme_error: Option<&'a str>,
    pub status_message: Option<&'a str>,
    pub status_is_error: bool,
    pub theme: &'a ResolvedTheme,
}

pub fn show(ui: &mut Ui, props: GlassCardProps<'_>) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let theme = props.theme;
    let c = &theme.colors;

    let card_rect = ui.available_rect_before_wrap();
    paint_glass_surface(ui.painter(), card_rect, theme.radii.panel, theme);

    let pad = (theme.spacing.panel_padding + 4.0).clamp(12.0, 22.0);
    let inner_rect = card_rect.shrink(pad);
    let mut card_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("glass_card_inner")
            .max_rect(inner_rect)
            .layout(Layout::top_down(Align::Min)),
    );
    card_ui.set_clip_rect(inner_rect);
    card_ui.spacing_mut().item_spacing.y = 10.0;

    paint_top_controls(&mut card_ui, props.segment, theme, &mut actions);
    paint_hero_header(&mut card_ui, &props);
    paint_frosted_divider(&mut card_ui, c.glass_border.gamma_multiply(0.55));

    let btn_h = (32.0 * theme.spacing.multiplier).clamp(28.0, 38.0);
    let footer_h = btn_h * 2.0 + 18.0;
    let body_h = (card_ui.available_height() - footer_h).max(60.0);
    card_ui.allocate_ui_with_layout(
        Vec2::new(card_ui.available_width(), body_h),
        Layout::top_down(Align::Min),
        |ui| {
            ScrollArea::vertical()
                .id_salt("glass_card_body_scroll")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 7.0;
                    match props.segment {
                        GlassSegment::Overview => paint_overview_body(ui, &props),
                        GlassSegment::SqlPlan => paint_sql_plan_body(ui, &props),
                        GlassSegment::ThemeTokens => paint_theme_body(ui, &props, &mut actions),
                    }
                    if let Some(status) = props.status_message {
                        let dup_theme_err = props.segment == GlassSegment::ThemeTokens
                            && props.theme_error.is_some()
                            && props.status_is_error;
                        if !dup_theme_err {
                            ui.add_space(4.0);
                            paint_status_banner(ui, status, props.status_is_error, theme);
                        }
                    }
                });
        },
    );

    paint_bottom_actions(&mut card_ui, theme, &mut actions);

    actions
}

fn paint_top_controls(
    ui: &mut Ui,
    active_segment: GlassSegment,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let w = ui.available_width();
    let row_h = 34.0;
    let (row_rect, _) = ui.allocate_exact_size(Vec2::new(w, row_h), Sense::hover());

    let close_size = Vec2::splat(30.0);
    let close_rect = Rect::from_min_size(
        pos2(row_rect.right() - close_size.x, row_rect.center().y - close_size.y * 0.5),
        close_size,
    );
    let mut close_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("glass_close_wrap")
            .max_rect(close_rect),
    );
    if paint_neumorphic_icon_button(
        &mut close_ui,
        "glass_close_btn",
        close_size,
        IconKind::Close,
        false,
        false,
        theme,
    )
    .clicked()
    {
        actions.push(UiAction::ToggleGlassCard);
    }

    let seg_rect = Rect::from_min_max(
        row_rect.min,
        pos2((close_rect.left() - 8.0).max(row_rect.left() + 120.0), row_rect.bottom()),
    );
    paint_segmented_control(ui, seg_rect, active_segment, theme, actions);
}

fn paint_segmented_control(
    ui: &mut Ui,
    seg_rect: Rect,
    active_segment: GlassSegment,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    let c = &theme.colors;
    ui.painter().add(RectShape::new(
        seg_rect,
        theme.radii.pill,
        c.glass_highlight.gamma_multiply(0.22),
        Stroke::new(1.0, c.glass_border.gamma_multiply(0.6)),
        StrokeKind::Inside,
    ));

    let seg_count = GlassSegment::ALL.len() as f32;
    let seg_w = seg_rect.width() / seg_count;
    let seg_font = FontId::new(theme.typography.small_size, FontFamily::Proportional);

    for (idx, seg) in GlassSegment::ALL.iter().enumerate() {
        let cell = Rect::from_min_size(
            pos2(seg_rect.left() + seg_w * (idx as f32), seg_rect.top()),
            Vec2::new(seg_w, seg_rect.height()),
        )
        .shrink(2.5);
        let resp = ui.interact(
            cell,
            ui.make_persistent_id(format!("glass_seg_{}", seg.label())),
            Sense::click(),
        );
        let is_active = active_segment == *seg;
        if is_active {
            paint_soft_shadow(ui.painter(), cell, theme.radii.pill, theme.shadows.card);
            ui.painter()
                .add(RectShape::filled(cell, theme.radii.pill, c.glass_pill_active_bg));
        } else if resp.hovered() {
            ui.painter().add(RectShape::filled(
                cell,
                theme.radii.pill,
                c.glass_highlight.gamma_multiply(0.24),
            ));
        }

        let text_col = if is_active {
            c.glass_pill_active_text
        } else {
            c.glass_text_muted
        };
        let clipped = ui.painter().with_clip_rect(cell.shrink2(Vec2::new(3.0, 0.0)));
        clipped.text(
            cell.center(),
            Align2::CENTER_CENTER,
            seg.label(),
            seg_font.clone(),
            text_col,
        );

        if resp.clicked() {
            actions.push(UiAction::SelectGlassSegment(*seg));
        }
    }
}

fn paint_hero_header(ui: &mut Ui, props: &GlassCardProps<'_>) {
    let theme = props.theme;
    let c = &theme.colors;
    let (headline, subtitle) = match props.segment {
        GlassSegment::Overview => {
            if props.result.dataset.is_empty() {
                (
                    "No Table".to_owned(),
                    "Create or import a table to inspect".to_owned(),
                )
            } else {
                let has_amounts = props.summary.positive_amount_sum_cents != 0
                    || props.summary.negative_amount_sum_cents != 0;
                let head = if has_amounts {
                    CellValue::AmountCents(props.summary.net_amount_cents).format_display()
                } else {
                    format!("{} / {} rows", props.result.total_matching, props.result.total_rows)
                };
                let sub = format!(
                    "{} • {} visible of {} rows",
                    props.result.dataset,
                    props.result.rows.len(),
                    props.result.total_rows
                );
                (head, sub)
            }
        }
        GlassSegment::SqlPlan => {
            if props.result.dataset.is_empty() {
                (
                    "No Active Plan".to_owned(),
                    "0 matched • 0 columns".to_owned(),
                )
            } else {
                let head = if props.parse_error.is_some() {
                    "Query Syntax Issue".to_owned()
                } else if props.plan.free_text.is_some() {
                    "Free-Text Filter".to_owned()
                } else if props.plan.filter.is_some() || props.plan.select_columns.is_some() {
                    "Structured SQL Plan".to_owned()
                } else {
                    "Full Table Scan".to_owned()
                };
                let sub = format!(
                    "{} matched • {} columns projected",
                    props.result.total_matching,
                    props.result.columns.len()
                );
                (head, sub)
            }
        }
        GlassSegment::ThemeTokens => (
            theme.name.clone(),
            format!(
                "Density: {} • Blur {:.0}px",
                theme.spacing.density.label(),
                theme.opacity.blur
            ),
        ),
    };

    let (rect, _) =
        ui.allocate_exact_size(Vec2::new(ui.available_width(), 54.0), Sense::hover());
    let head_size = (theme.typography.heading_size * 1.55).clamp(20.0, 32.0);
    let head_font = FontId::new(head_size, FontFamily::Proportional);
    let sub_font = FontId::new(theme.typography.small_size, FontFamily::Proportional);

    let clipped = ui.painter().with_clip_rect(rect);
    clipped.text(
        pos2(rect.left(), rect.top() + 4.0),
        Align2::LEFT_TOP,
        headline,
        head_font,
        c.glass_text,
    );
    clipped.text(
        pos2(rect.left(), rect.bottom() - 2.0),
        Align2::LEFT_BOTTOM,
        subtitle,
        sub_font,
        c.glass_text_muted,
    );
}

fn paint_frosted_divider(ui: &mut Ui, color: Color32) {
    let (rect, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 1.0), Sense::hover());
    ui.painter()
        .hline(rect.left()..=rect.right(), rect.center().y, Stroke::new(1.0, color));
}

fn paint_overview_body(ui: &mut Ui, props: &GlassCardProps<'_>) {
    let theme = props.theme;
    let c = &theme.colors;
    let s = props.summary;

    paint_metric_row(
        ui,
        "Positive Inflow",
        &CellValue::AmountCents(s.positive_amount_sum_cents).format_display(),
        c.amount_positive,
        theme,
    );
    paint_metric_row(
        ui,
        "Negative Outflow",
        &CellValue::AmountCents(s.negative_amount_sum_cents).format_display(),
        c.amount_negative,
        theme,
    );
    paint_metric_row(
        ui,
        "Matching Rows",
        &format!("{} / {}", props.result.total_matching, props.result.total_rows),
        c.glass_text,
        theme,
    );
    paint_metric_row(
        ui,
        "Selected Rows",
        &props.selected_count.to_string(),
        c.glass_text,
        theme,
    );
    paint_metric_row(
        ui,
        "Schema Columns",
        &s.column_count.to_string(),
        c.glass_text_muted,
        theme,
    );

    let note_rect = allocate_note_card(ui, props.dataset_description, theme);
    let _ = note_rect;
}

fn paint_sql_plan_body(ui: &mut Ui, props: &GlassCardProps<'_>) {
    let theme = props.theme;
    let c = &theme.colors;
    let p = props.plan;

    let target = p.dataset.as_deref().unwrap_or(if props.result.dataset.is_empty() {
        "None"
    } else {
        props.result.dataset.as_str()
    });
    paint_metric_row(ui, "Dataset", target, c.glass_text, theme);

    let cols = match &p.select_columns {
        Some(list) => list.join(", "),
        None => "* (all)".to_owned(),
    };
    paint_metric_row(ui, "Projection", &cols, c.glass_text, theme);

    let filter_desc = if let Some(pred) = &p.filter {
        format_predicate(pred)
    } else if let Some(text) = &p.free_text {
        format!("text ~ \"{text}\"")
    } else {
        "None".to_owned()
    };
    paint_metric_row(ui, "Filter", &filter_desc, c.glass_text, theme);

    let sort_desc = match &p.sort {
        Some(s) => {
            let dir = match s.direction {
                SortDirection::Asc => "ASC",
                SortDirection::Desc => "DESC",
            };
            format!("{} {dir}", s.column)
        }
        None => "None".to_owned(),
    };
    paint_metric_row(ui, "Order By", &sort_desc, c.glass_text, theme);

    let limit_desc = p
        .limit
        .map_or_else(|| "None".to_owned(), |n| n.to_string());
    paint_metric_row(ui, "Limit", &limit_desc, c.glass_text, theme);

    if let Some(err) = props.parse_error {
        paint_status_banner(ui, err, true, theme);
    } else {
        paint_metric_row(ui, "Status", "Valid AST", c.amount_positive, theme);
    }
}

fn paint_theme_body(
    ui: &mut Ui,
    props: &GlassCardProps<'_>,
    actions: &mut Vec<UiAction>,
) {
    let theme = props.theme;
    let c = &theme.colors;

    paint_metric_row(ui, "Theme File", props.theme_path, c.glass_text, theme);
    paint_metric_row(
        ui,
        "Density",
        theme.spacing.density.label(),
        c.glass_text,
        theme,
    );
    paint_metric_row(
        ui,
        "Glass Opacity",
        &format!("{:.0}%", theme.opacity.glass_panel * 100.0),
        c.glass_text,
        theme,
    );
    paint_metric_row(
        ui,
        "Fonts",
        &format!("{} / {}", theme.typography.ui_family, theme.typography.mono_family),
        c.glass_text_muted,
        theme,
    );

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = 6.0;
        let btn_w = ((ui.available_width() - 6.0) * 0.5).max(76.0);
        if paint_pill_button_width(
            ui,
            "glass_preset_default",
            "Obsidian",
            None,
            true,
            Some(btn_w),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::SwitchThemePreset("theme.toml".to_owned()));
        }
        if paint_pill_button_width(
            ui,
            "glass_preset_slate",
            "Slate JSON",
            None,
            true,
            Some(btn_w),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::SwitchThemePreset(
                "themes/slate_glass.json".to_owned(),
            ));
        }
    });

    if let Some(err) = props.theme_error {
        paint_status_banner(ui, err, true, theme);
    }
}

fn paint_metric_row(
    ui: &mut Ui,
    label: &str,
    value: &str,
    value_color: Color32,
    theme: &ResolvedTheme,
) {
    let c = &theme.colors;
    let w = ui.available_width();
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, 28.0), Sense::hover());

    ui.painter().add(RectShape::new(
        rect,
        theme.radii.input,
        c.glass_highlight.gamma_multiply(0.16),
        Stroke::new(1.0, c.glass_border.gamma_multiply(0.32)),
        StrokeKind::Inside,
    ));

    let label_font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let val_font = FontId::new(theme.typography.small_size, FontFamily::Monospace);
    let label_galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), label_font, c.glass_text_muted);
    let label_left = rect.left() + 10.0;
    let label_max_x = (rect.right() - 48.0).max(label_left + 16.0);
    let label_clip = Rect::from_min_max(
        pos2(rect.left() + 8.0, rect.top()),
        pos2(label_max_x, rect.bottom()),
    );
    ui.painter().with_clip_rect(label_clip).galley(
        pos2(label_left, rect.center().y - label_galley.size().y * 0.5),
        label_galley.clone(),
        c.glass_text_muted,
    );

    let val_left = (label_left + label_galley.size().x + 8.0).min(label_max_x + 4.0);
    let val_right = (rect.right() - 10.0).max(val_left + 12.0);
    let max_val_w = (val_right - val_left).max(12.0);
    let display_val = truncate_value_to_width(ui.painter(), value, &val_font, max_val_w);
    let val_clip = Rect::from_min_max(
        pos2(val_left, rect.top()),
        pos2((rect.right() - 8.0).max(val_left + 4.0), rect.bottom()),
    );
    ui.painter().with_clip_rect(val_clip).text(
        pos2(val_right, rect.center().y),
        Align2::RIGHT_CENTER,
        display_val,
        val_font,
        value_color,
    );
}

fn truncate_value_to_width(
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

fn allocate_note_card(ui: &mut Ui, text: &str, theme: &ResolvedTheme) -> Rect {
    let c = &theme.colors;
    let w = ui.available_width();
    let font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout(text.to_owned(), font, c.glass_text_muted, (w - 18.0).max(40.0));
    let h = (galley.size().y + 14.0).max(34.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());

    ui.painter().add(RectShape::new(
        rect,
        theme.radii.input,
        c.glass_highlight.gamma_multiply(0.12),
        Stroke::new(1.0, c.glass_border.gamma_multiply(0.28)),
        StrokeKind::Inside,
    ));
    ui.painter().galley(
        pos2(rect.left() + 9.0, rect.top() + 7.0),
        galley,
        c.glass_text_muted,
    );
    rect
}

fn paint_status_banner(ui: &mut Ui, text: &str, is_error: bool, theme: &ResolvedTheme) {
    let c = &theme.colors;
    let w = ui.available_width();
    let font = FontId::new(theme.typography.small_size, FontFamily::Monospace);
    let fg = if is_error { c.status_error } else { c.glass_text };
    let bg = if is_error {
        c.status_error.gamma_multiply(0.20)
    } else {
        c.glass_highlight.gamma_multiply(0.28)
    };
    let galley = ui
        .painter()
        .layout(text.to_owned(), font, fg, (w - 16.0).max(40.0));
    let h = (galley.size().y + 12.0).max(28.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), Sense::hover());

    ui.painter().add(RectShape::new(
        rect,
        theme.radii.input,
        bg,
        Stroke::new(1.0, fg.gamma_multiply(0.55)),
        StrokeKind::Inside,
    ));
    ui.painter()
        .galley(pos2(rect.left() + 8.0, rect.top() + 6.0), galley, fg);
}

fn paint_bottom_actions(
    ui: &mut Ui,
    theme: &ResolvedTheme,
    actions: &mut Vec<UiAction>,
) {
    ui.spacing_mut().item_spacing = Vec2::splat(6.0);
    let btn_w = ((ui.available_width() - 6.0) * 0.5).max(76.0);
    ui.horizontal(|ui| {
        if paint_pill_button_width(
            ui,
            "glass_action_import",
            "Import",
            Some(IconKind::Upload),
            true,
            Some(btn_w),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::PromptImportData);
        }
        if paint_pill_button_width(
            ui,
            "glass_action_export_csv",
            "Export CSV",
            Some(IconKind::Download),
            true,
            Some(btn_w),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::PromptExportCsv);
        }
    });
    ui.horizontal(|ui| {
        if paint_pill_button_width(
            ui,
            "glass_action_export_json",
            "Export JSON",
            Some(IconKind::Bookmark),
            true,
            Some(btn_w),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::PromptExportJson);
        }
        if paint_pill_button_width(
            ui,
            "glass_action_reload_theme",
            "Reload Theme",
            Some(IconKind::Refresh),
            true,
            Some(btn_w),
            theme,
        )
        .clicked()
        {
            actions.push(UiAction::ReloadTheme);
        }
    });
}

fn format_predicate(pred: &Predicate) -> String {
    match pred {
        Predicate::Comparison { column, op, value } => {
            if matches!(value, FilterLiteral::Null) {
                return match op {
                    CompareOp::Eq => format!("{column} IS NULL"),
                    CompareOp::Ne => format!("{column} IS NOT NULL"),
                    _ => format!("{column} {} NULL", format_op(*op)),
                };
            }
            format!("{column} {} {}", format_op(*op), format_literal(value))
        }
        Predicate::Binary { left, op, right } => {
            let joiner = match op {
                LogicalOp::And => "AND",
                LogicalOp::Or => "OR",
            };
            format!("({} {joiner} {})", format_predicate(left), format_predicate(right))
        }
        Predicate::Not(inner) => format!("NOT ({})", format_predicate(inner)),
    }
}

fn format_op(op: CompareOp) -> &'static str {
    match op {
        CompareOp::Eq => "=",
        CompareOp::Ne => "!=",
        CompareOp::Gt => ">",
        CompareOp::Gte => ">=",
        CompareOp::Lt => "<",
        CompareOp::Lte => "<=",
        CompareOp::Like => "LIKE",
        CompareOp::Contains => "CONTAINS",
    }
}

fn format_literal(lit: &FilterLiteral) -> String {
    match lit {
        FilterLiteral::Text(s) => format!("'{s}'"),
        FilterLiteral::Number { raw, has_currency } => {
            if *has_currency {
                format!("${raw}")
            } else {
                raw.clone()
            }
        }
        FilterLiteral::Boolean(b) => b.to_string(),
        FilterLiteral::Null => "NULL".to_owned(),
    }
}
