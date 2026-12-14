use std::collections::HashSet;
use std::sync::atomic::{AtomicU64, Ordering};

use egui::epaint::{RectShape, StrokeKind};
use egui::{
    Align, Color32, ComboBox, Context, FontFamily, FontId, Frame, Id, Layout, Margin, Modal,
    RichText, ScrollArea, Stroke, TextEdit, Ui, Vec2,
};

use crate::data::{ColumnDef, ColumnKind, validate_sql_identifier};
use crate::error::IdbxError;
use crate::theme::ResolvedTheme;
use crate::ui::UiAction;
use crate::ui::icons::IconKind;
use crate::ui::theme_bridge::paint_pill_button_width;

static NEXT_FIELD_UID: AtomicU64 = AtomicU64::new(1);

#[derive(Debug, Clone, Eq)]
pub struct ColumnDraft {
    pub name: String,
    pub kind: ColumnKind,
    pub nullable: bool,
    uid: u64,
}

impl PartialEq for ColumnDraft {
    fn eq(&self, other: &Self) -> bool {
        self.name == other.name && self.kind == other.kind && self.nullable == other.nullable
    }
}

impl ColumnDraft {
    pub fn new(name: impl Into<String>, kind: ColumnKind, nullable: bool) -> Self {
        Self {
            name: name.into(),
            kind,
            nullable,
            uid: NEXT_FIELD_UID.fetch_add(1, Ordering::Relaxed),
        }
    }
}

pub fn table_name_id() -> Id {
    Id::unique("idbx_tb_table_name")
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NewTableDraft {
    pub table_name: String,
    pub description: String,
    pub columns: Vec<ColumnDraft>,
    pub error: Option<String>,
}

impl Default for NewTableDraft {
    fn default() -> Self {
        Self::new()
    }
}

impl NewTableDraft {
    pub fn new() -> Self {
        Self {
            table_name: String::new(),
            description: String::new(),
            columns: vec![
                ColumnDraft::new("id", ColumnKind::Integer, false),
                ColumnDraft::new("name", ColumnKind::Text, false),
            ],
            error: None,
        }
    }

    pub fn build_validated(&self) -> Result<(String, String, Vec<ColumnDef>), IdbxError> {
        let table_name = self.table_name.trim().to_owned();
        validate_sql_identifier(&table_name)?;

        if self.columns.is_empty() {
            return Err(IdbxError::InvalidIdentifier {
                name: table_name,
                message: "add at least one field".to_owned(),
            });
        }

        let mut seen = HashSet::with_capacity(self.columns.len());
        let mut columns = Vec::with_capacity(self.columns.len());
        for col in &self.columns {
            let col_name = col.name.trim().to_owned();
            validate_sql_identifier(&col_name)?;
            if !seen.insert(col_name.to_ascii_lowercase()) {
                return Err(IdbxError::ColumnAlreadyExists {
                    dataset: table_name,
                    column: col_name,
                });
            }
            columns.push(ColumnDef::new(col_name, col.kind).with_nullable(col.nullable));
        }

        let description = self.description.trim().to_owned();
        Ok((table_name, description, columns))
    }
}

pub fn show(ctx: &Context, draft: &mut NewTableDraft, theme: &ResolvedTheme) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let c = &theme.colors;

    let frame = Frame::NONE
        .fill(c.table_bg)
        .stroke(Stroke::new(1.0, c.border_strong))
        .corner_radius(theme.radii.panel)
        .inner_margin(Margin::same(20))
        .shadow(theme.shadows.floating);

    let content_rect = ctx.content_rect();
    let max_modal_w = (content_rect.width() - 32.0).max(260.0);
    let min_modal_w = 480.0_f32.min(max_modal_w);
    let max_body_h = (content_rect.height() - 140.0).max(160.0);

    let modal_resp = Modal::new(Id::unique("idbx_new_table_modal"))
        .backdrop_color(Color32::from_black_alpha(165))
        .frame(frame)
        .show(ctx, |ui| {
            ui.set_min_width(min_modal_w);
            ui.set_max_width(560.0_f32.min(max_modal_w));
            ui.spacing_mut().item_spacing = Vec2::new(8.0, 10.0);

            ui.label(
                RichText::new("Create New Table")
                    .font(FontId::new(
                        theme.typography.heading_size,
                        FontFamily::Proportional,
                    ))
                    .color(c.sidebar_text),
            );
            ui.label(
                RichText::new("Define columns stored locally in SQLite.")
                    .font(FontId::new(
                        theme.typography.small_size,
                        FontFamily::Proportional,
                    ))
                    .color(c.table_text_muted),
            );

            ScrollArea::vertical()
                .id_salt("table_builder_outer_scroll")
                .max_height(max_body_h)
                .auto_shrink([false, true])
                .show(ui, |ui| {
                    paint_table_meta_inputs(ui, draft, theme);
                    paint_fields_section(ui, draft, theme);

                    if let Some(err) = &draft.error {
                        paint_modal_error(ui, err, theme);
                    }
                });

            ui.add_space(4.0);
            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if paint_pill_button_width(
                        ui,
                        "modal_create_table_btn",
                        "Create Table",
                        Some(IconKind::Plus),
                        true,
                        Some(132.0),
                        theme,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::CreateTableFromDraft);
                    }
                    if paint_pill_button_width(
                        ui,
                        "modal_cancel_table_btn",
                        "Cancel",
                        None,
                        false,
                        Some(96.0),
                        theme,
                    )
                    .clicked()
                    {
                        actions.push(UiAction::CloseNewTableBuilder);
                    }
                });
            });
        });

    if modal_resp.should_close() {
        actions.push(UiAction::CloseNewTableBuilder);
    }

    actions
}

fn paint_table_meta_inputs(ui: &mut Ui, draft: &mut NewTableDraft, theme: &ResolvedTheme) {
    let c = &theme.colors;
    let small_font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let mono_font = FontId::new(theme.typography.mono_size, FontFamily::Monospace);

    ui.horizontal(|ui| {
        ui.vertical(|ui| {
            ui.set_width(210.0);
            ui.label(RichText::new("Table Name").font(small_font.clone()).color(c.table_text_muted));
            ui.add(
                TextEdit::singleline(&mut draft.table_name)
                    .id(table_name_id())
                    .desired_width(206.0)
                    .font(mono_font.clone())
                    .hint_text("e.g. expenses"),
            );
        });
        ui.vertical(|ui| {
            ui.label(
                RichText::new("Description (optional)")
                    .font(small_font)
                    .color(c.table_text_muted),
            );
            ui.add(
                TextEdit::singleline(&mut draft.description)
                    .id_salt("tb_table_desc")
                    .desired_width(ui.available_width())
                    .font(FontId::new(
                        theme.typography.body_size,
                        FontFamily::Proportional,
                    ))
                    .hint_text("Notes about this table"),
            );
        });
    });
}

fn paint_fields_section(ui: &mut Ui, draft: &mut NewTableDraft, theme: &ResolvedTheme) {
    let c = &theme.colors;
    let small_font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let mono_font = FontId::new(theme.typography.mono_size, FontFamily::Monospace);

    ui.horizontal(|ui| {
        ui.label(
            RichText::new("Fields")
                .font(small_font.clone())
                .color(c.table_text_muted),
        );
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            if paint_pill_button_width(
                ui,
                "modal_add_field_btn",
                "Add Field",
                Some(IconKind::Plus),
                false,
                Some(108.0),
                theme,
            )
            .clicked()
            {
                let mut n = draft.columns.len() + 1;
                let next_name = loop {
                    let candidate = format!("field_{n}");
                    if !draft
                        .columns
                        .iter()
                        .any(|c| c.name.eq_ignore_ascii_case(&candidate))
                    {
                        break candidate;
                    }
                    n += 1;
                };
                draft
                    .columns
                    .push(ColumnDraft::new(next_name, ColumnKind::Text, true));
            }
        });
    });

    let can_remove = draft.columns.len() > 1;
    let mut remove_idx: Option<usize> = None;

    ScrollArea::vertical()
        .id_salt("table_builder_fields_scroll")
        .max_height(190.0)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.spacing_mut().item_spacing.y = 6.0;
            for (idx, col) in draft.columns.iter_mut().enumerate() {
                let row_uid = col.uid;
                ui.push_id(("tb_field_row", row_uid), |ui| {
                    ui.horizontal(|ui| {
                        ui.add(
                            TextEdit::singleline(&mut col.name)
                                .id_salt(("tb_col_name", row_uid))
                                .desired_width(170.0)
                                .font(mono_font.clone())
                                .hint_text("column_name"),
                        );
                        ComboBox::from_id_salt(("tb_col_kind", row_uid))
                            .width(124.0)
                            .selected_text(col.kind.label())
                            .show_ui(ui, |ui| {
                                for kind in ColumnKind::ALL {
                                    ui.selectable_value(&mut col.kind, kind, kind.label());
                                }
                            });
                        ui.checkbox(&mut col.nullable, "Nullable");
                        if can_remove
                            && ui
                                .add_sized(
                                    Vec2::new(26.0, 24.0),
                                    egui::Button::new(
                                        RichText::new("×")
                                            .font(FontId::new(15.0, FontFamily::Proportional))
                                            .color(c.table_text_muted),
                                    ),
                                )
                                .clicked()
                        {
                            remove_idx = Some(idx);
                        }
                    });
                });
            }
        });

    if let Some(idx) = remove_idx {
        draft.columns.remove(idx);
    }
}

fn paint_modal_error(ui: &mut Ui, message: &str, theme: &ResolvedTheme) {
    let c = &theme.colors;
    let w = ui.available_width();
    let font = FontId::new(theme.typography.small_size, FontFamily::Monospace);
    let galley = ui
        .painter()
        .layout(message.to_owned(), font, c.status_error, (w - 20.0).max(80.0));
    let h = (galley.size().y + 12.0).max(28.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(w, h), egui::Sense::hover());
    ui.painter().add(RectShape::new(
        rect,
        theme.radii.input,
        c.status_error.gamma_multiply(0.16),
        Stroke::new(1.0, c.status_error.gamma_multiply(0.45)),
        StrokeKind::Inside,
    ));
    ui.painter().galley(
        egui::pos2(rect.left() + 10.0, rect.top() + 6.0),
        galley,
        c.status_error,
    );
}
