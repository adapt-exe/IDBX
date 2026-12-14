use egui::epaint::{RectShape, StrokeKind};
use egui::{Align, Layout, Rect, Stroke, Ui, Vec2};

use crate::theme::ResolvedTheme;
use crate::ui::icons::IconKind;
use crate::ui::theme_bridge::{paint_neumorphic_icon_button, paint_soft_shadow};
use crate::ui::{RailTab, UiAction};

pub fn show(ui: &mut Ui, active_tab: RailTab, theme: &ResolvedTheme) -> Vec<UiAction> {
    let mut actions = Vec::new();
    let c = &theme.colors;
    let rail_w = 52.0;
    let max_h = ui.available_height().max(48.0);
    let rail_h = max_h.min(360.0).max(246.0_f32.min(max_h));

    let (rail_rect, _) = ui.allocate_exact_size(Vec2::new(rail_w, rail_h), egui::Sense::hover());

    paint_soft_shadow(ui.painter(), rail_rect, theme.radii.pill, theme.shadows.panel);
    ui.painter().add(RectShape::new(
        rail_rect,
        theme.radii.pill,
        c.rail_bg,
        Stroke::new(1.0, c.border_subtle),
        StrokeKind::Inside,
    ));

    let inner_rect = Rect::from_min_max(
        rail_rect.min + Vec2::new(6.0, 10.0),
        rail_rect.max - Vec2::new(6.0, 10.0),
    );
    let mut inner_ui = ui.new_child(
        egui::UiBuilder::new()
            .id_salt("rail_inner")
            .max_rect(inner_rect)
            .layout(Layout::top_down(Align::Center)),
    );
    inner_ui.spacing_mut().item_spacing.y = 8.0;

    let btn_size = Vec2::splat(38.0);
    for tab in RailTab::ALL {
        let resp = paint_neumorphic_icon_button(
            &mut inner_ui,
            &format!("rail_tab_{}", tab.label()),
            btn_size,
            tab.icon(),
            active_tab == tab,
            true,
            theme,
        );
        if resp.clicked() {
            actions.push(UiAction::SelectRailTab(tab));
        }
    }

    inner_ui.with_layout(Layout::bottom_up(Align::Center), |ui| {
        let density_resp = paint_neumorphic_icon_button(
            ui,
            "rail_cycle_density",
            Vec2::splat(36.0),
            IconKind::Density,
            false,
            true,
            theme,
        );
        if density_resp.clicked() {
            actions.push(UiAction::CycleDensity);
        }
    });

    actions
}
