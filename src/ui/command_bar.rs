use egui::epaint::{RectShape, StrokeKind};
use egui::{
    Align, FontFamily, FontId, Frame, Id, Key, Layout, Margin, Rect, RichText, Sense, Stroke,
    TextEdit, Ui, Vec2, pos2,
};

use crate::theme::ResolvedTheme;
use crate::ui::UiAction;
use crate::ui::icons::{IconKind, paint_hex_cluster_logo};
use crate::ui::theme_bridge::{paint_keycap_badge_at, paint_neumorphic_icon_button};

pub struct CommandBarProps<'a> {
    pub command_bar_id: Id,
    pub query_input: &'a mut String,
    pub active_dataset: Option<&'a str>,
    pub sidebar_collapsed: bool,
    pub glass_visible: bool,
    pub interactive: bool,
    pub theme: &'a ResolvedTheme,
}

pub fn show(ui: &mut Ui, props: CommandBarProps<'_>) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let theme = props.theme;
    let c = &theme.colors;
    let bar_h = theme.spacing.toolbar_height.clamp(36.0, 60.0);

    ui.allocate_ui_with_layout(
        Vec2::new(ui.available_width(), bar_h),
        Layout::left_to_right(Align::Center),
        |ui| {
            ui.spacing_mut().item_spacing.x = theme.spacing.item_spacing.max(8.0);

            if props.sidebar_collapsed {
                let expand_resp = paint_neumorphic_icon_button(
                    ui,
                    "command_expand_sidebar",
                    Vec2::splat(32.0),
                    IconKind::SidebarToggle,
                    false,
                    true,
                    theme,
                );
                if expand_resp.clicked() {
                    actions.push(UiAction::ToggleSidebarCollapsed);
                }
            }

            let (logo_rect, _) = ui.allocate_exact_size(Vec2::splat(28.0), Sense::hover());
            paint_hex_cluster_logo(ui.painter(), logo_rect, c.sidebar_text);

            let spacing_x = ui.spacing().item_spacing.x;
            let ds_label = props.active_dataset.unwrap_or("No Table");
            let ds_font = FontId::new(theme.typography.small_size, FontFamily::Monospace);
            let ds_galley = ui.painter().layout_no_wrap(
                ds_label.to_owned(),
                ds_font,
                c.sidebar_text_muted,
            );
            let pill_w = (ds_galley.size().x + 20.0).clamp(64.0, 124.0);
            let right_controls_w = 32.0 + spacing_x + pill_w + spacing_x;
            let input_w = (ui.available_width() - right_controls_w).max(140.0);
            let input_h = (bar_h - 6.0).clamp(32.0, 44.0);

            let (well_rect, _) =
                ui.allocate_exact_size(Vec2::new(input_w, input_h), Sense::hover());

            let has_focus = ui.ctx().memory(|m| m.has_focus(props.command_bar_id));
            let well_border = if has_focus {
                c.border_strong
            } else {
                c.border_subtle
            };

            ui.painter().add(RectShape::new(
                well_rect,
                theme.radii.input,
                c.input_well_bg,
                Stroke::new(1.0, well_border),
                StrokeKind::Inside,
            ));

            let keycap_rect = paint_keycap_badge_at(
                ui.painter(),
                pos2(well_rect.right() - 8.0, well_rect.center().y),
                "⌘K",
                theme,
            );

            let edit_rect = Rect::from_min_max(
                pos2(well_rect.left() + 10.0, well_rect.top() + 4.0),
                pos2(keycap_rect.left() - 8.0, well_rect.bottom() - 4.0),
            );

            let mut edit_ui = ui.new_child(
                egui::UiBuilder::new()
                    .id_salt("command_edit_wrap")
                    .max_rect(edit_rect)
                    .layout(Layout::left_to_right(Align::Center)),
            );

            let hint = RichText::new("Ask IDBX or type SQL...")
                .color(c.table_text_muted)
                .font(FontId::new(
                    theme.typography.body_size,
                    FontFamily::Proportional,
                ));

            let response = edit_ui.add(
                TextEdit::singleline(props.query_input)
                    .id(props.command_bar_id)
                    .interactive(props.interactive)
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

            let enter_pressed =
                props.interactive && response.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
            if enter_pressed {
                actions.push(UiAction::ExecuteQuery(props.query_input.clone()));
            }

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let glass_btn = paint_neumorphic_icon_button(
                    ui,
                    "command_toggle_glass",
                    Vec2::splat(32.0),
                    IconKind::Chart,
                    props.glass_visible,
                    true,
                    theme,
                );
                if glass_btn.clicked() {
                    actions.push(UiAction::ToggleGlassCard);
                }

                let (pill_rect, _) =
                    ui.allocate_exact_size(Vec2::new(pill_w, 26.0), Sense::hover());
                ui.painter().add(RectShape::new(
                    pill_rect,
                    theme.radii.pill,
                    c.rail_bg,
                    Stroke::new(1.0, c.border_subtle),
                    StrokeKind::Inside,
                ));
                let text_w = ds_galley.size().x;
                let text_h = ds_galley.size().y;
                let clipped = ui
                    .painter()
                    .with_clip_rect(pill_rect.shrink2(Vec2::new(6.0, 0.0)));
                clipped.galley(
                    pos2(
                        pill_rect.center().x - (text_w * 0.5).min(pill_w * 0.5 - 6.0),
                        pill_rect.center().y - text_h * 0.5,
                    ),
                    ds_galley,
                    c.sidebar_text_muted,
                );
            });
        },
    );

    actions
}
