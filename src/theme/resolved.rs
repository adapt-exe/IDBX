use egui::{Color32, CornerRadius, Shadow};

use crate::error::IdbxError;
use crate::theme::schema::{
    DensityPreset, ThemeColorsConfig, ThemeConfig, ThemeDensityConfig, ThemeFontConfig,
    ThemeOpacityConfig, ThemeRadiiConfig, parse_hex_rgba,
};

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTheme {
    pub name: String,
    pub brand_name: String,
    pub colors: ResolvedColors,
    pub opacity: ThemeOpacityConfig,
    pub radii: ResolvedRadii,
    pub shadows: ResolvedShadows,
    pub spacing: ResolvedSpacing,
    pub typography: ResolvedTypography,
}

impl ResolvedTheme {
    pub(crate) fn from_validated_config(
        config: &ThemeConfig,
        density_override: Option<DensityPreset>,
    ) -> Result<Self, IdbxError> {
        let colors = ResolvedColors::from_config(&config.colors)?;
        let radii = ResolvedRadii::from_config(&config.radii);
        let shadows =
            ResolvedShadows::from_config(&colors.shadow_color, &config.opacity, &config.radii);
        let spacing = ResolvedSpacing::from_config(&config.density, density_override);
        let typography = ResolvedTypography::from_config(&config.fonts);

        Ok(Self {
            name: config.name.clone(),
            brand_name: config.brand_name.clone(),
            colors,
            opacity: config.opacity.clone(),
            radii,
            shadows,
            spacing,
            typography,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedColors {
    pub workspace_bg: Color32,
    pub workspace_gradient_top: Color32,
    pub workspace_gradient_bottom: Color32,
    pub sidebar_bg: Color32,
    pub sidebar_item_active_bg: Color32,
    pub sidebar_item_hover_bg: Color32,
    pub sidebar_text: Color32,
    pub sidebar_text_muted: Color32,
    pub table_bg: Color32,
    pub table_header_bg: Color32,
    pub table_row_even_bg: Color32,
    pub table_row_odd_bg: Color32,
    pub table_row_hover_bg: Color32,
    pub table_row_selected_bg: Color32,
    pub table_text: Color32,
    pub table_text_muted: Color32,
    pub table_grid_border: Color32,
    pub glass_top: Color32,
    pub glass_mid: Color32,
    pub glass_bottom: Color32,
    pub glass_highlight: Color32,
    pub glass_border: Color32,
    pub glass_pill_active_bg: Color32,
    pub glass_pill_active_text: Color32,
    pub glass_text: Color32,
    pub glass_text_muted: Color32,
    pub rail_bg: Color32,
    pub rail_active_top: Color32,
    pub rail_active_bottom: Color32,
    pub selection_handle: Color32,
    pub input_well_bg: Color32,
    pub border_subtle: Color32,
    pub border_strong: Color32,
    pub accent: Color32,
    pub accent_hover: Color32,
    pub accent_text: Color32,
    pub amount_positive: Color32,
    pub amount_negative: Color32,
    pub amount_neutral: Color32,
    pub resize_handle: Color32,
    pub resize_handle_active: Color32,
    pub keycap_bg: Color32,
    pub keycap_border: Color32,
    pub keycap_text: Color32,
    pub checkbox_checked_bg: Color32,
    pub checkbox_checked_fg: Color32,
    pub checkbox_unchecked_bg: Color32,
    pub checkbox_unchecked_border: Color32,
    pub status_success: Color32,
    pub status_warning: Color32,
    pub status_error: Color32,
    pub shadow_color: Color32,
}

impl ResolvedColors {
    fn from_config(cfg: &ThemeColorsConfig) -> Result<Self, IdbxError> {
        Ok(Self {
            workspace_bg: color_from_hex("colors.workspace_bg", &cfg.workspace_bg)?,
            workspace_gradient_top: color_from_hex(
                "colors.workspace_gradient_top",
                &cfg.workspace_gradient_top,
            )?,
            workspace_gradient_bottom: color_from_hex(
                "colors.workspace_gradient_bottom",
                &cfg.workspace_gradient_bottom,
            )?,
            sidebar_bg: color_from_hex("colors.sidebar_bg", &cfg.sidebar_bg)?,
            sidebar_item_active_bg: color_from_hex(
                "colors.sidebar_item_active_bg",
                &cfg.sidebar_item_active_bg,
            )?,
            sidebar_item_hover_bg: color_from_hex(
                "colors.sidebar_item_hover_bg",
                &cfg.sidebar_item_hover_bg,
            )?,
            sidebar_text: color_from_hex("colors.sidebar_text", &cfg.sidebar_text)?,
            sidebar_text_muted: color_from_hex(
                "colors.sidebar_text_muted",
                &cfg.sidebar_text_muted,
            )?,
            table_bg: color_from_hex("colors.table_bg", &cfg.table_bg)?,
            table_header_bg: color_from_hex("colors.table_header_bg", &cfg.table_header_bg)?,
            table_row_even_bg: color_from_hex("colors.table_row_even_bg", &cfg.table_row_even_bg)?,
            table_row_odd_bg: color_from_hex("colors.table_row_odd_bg", &cfg.table_row_odd_bg)?,
            table_row_hover_bg: color_from_hex(
                "colors.table_row_hover_bg",
                &cfg.table_row_hover_bg,
            )?,
            table_row_selected_bg: color_from_hex(
                "colors.table_row_selected_bg",
                &cfg.table_row_selected_bg,
            )?,
            table_text: color_from_hex("colors.table_text", &cfg.table_text)?,
            table_text_muted: color_from_hex("colors.table_text_muted", &cfg.table_text_muted)?,
            table_grid_border: color_from_hex("colors.table_grid_border", &cfg.table_grid_border)?,
            glass_top: color_from_hex("colors.glass_top", &cfg.glass_top)?,
            glass_mid: color_from_hex("colors.glass_mid", &cfg.glass_mid)?,
            glass_bottom: color_from_hex("colors.glass_bottom", &cfg.glass_bottom)?,
            glass_highlight: color_from_hex("colors.glass_highlight", &cfg.glass_highlight)?,
            glass_border: color_from_hex("colors.glass_border", &cfg.glass_border)?,
            glass_pill_active_bg: color_from_hex(
                "colors.glass_pill_active_bg",
                &cfg.glass_pill_active_bg,
            )?,
            glass_pill_active_text: color_from_hex(
                "colors.glass_pill_active_text",
                &cfg.glass_pill_active_text,
            )?,
            glass_text: color_from_hex("colors.glass_text", &cfg.glass_text)?,
            glass_text_muted: color_from_hex("colors.glass_text_muted", &cfg.glass_text_muted)?,
            rail_bg: color_from_hex("colors.rail_bg", &cfg.rail_bg)?,
            rail_active_top: color_from_hex("colors.rail_active_top", &cfg.rail_active_top)?,
            rail_active_bottom: color_from_hex(
                "colors.rail_active_bottom",
                &cfg.rail_active_bottom,
            )?,
            selection_handle: color_from_hex("colors.selection_handle", &cfg.selection_handle)?,
            input_well_bg: color_from_hex("colors.input_well_bg", &cfg.input_well_bg)?,
            border_subtle: color_from_hex("colors.border_subtle", &cfg.border_subtle)?,
            border_strong: color_from_hex("colors.border_strong", &cfg.border_strong)?,
            accent: color_from_hex("colors.accent", &cfg.accent)?,
            accent_hover: color_from_hex("colors.accent_hover", &cfg.accent_hover)?,
            accent_text: color_from_hex("colors.accent_text", &cfg.accent_text)?,
            amount_positive: color_from_hex("colors.amount_positive", &cfg.amount_positive)?,
            amount_negative: color_from_hex("colors.amount_negative", &cfg.amount_negative)?,
            amount_neutral: color_from_hex("colors.amount_neutral", &cfg.amount_neutral)?,
            resize_handle: color_from_hex("colors.resize_handle", &cfg.resize_handle)?,
            resize_handle_active: color_from_hex(
                "colors.resize_handle_active",
                &cfg.resize_handle_active,
            )?,
            keycap_bg: color_from_hex("colors.keycap_bg", &cfg.keycap_bg)?,
            keycap_border: color_from_hex("colors.keycap_border", &cfg.keycap_border)?,
            keycap_text: color_from_hex("colors.keycap_text", &cfg.keycap_text)?,
            checkbox_checked_bg: color_from_hex(
                "colors.checkbox_checked_bg",
                &cfg.checkbox_checked_bg,
            )?,
            checkbox_checked_fg: color_from_hex(
                "colors.checkbox_checked_fg",
                &cfg.checkbox_checked_fg,
            )?,
            checkbox_unchecked_bg: color_from_hex(
                "colors.checkbox_unchecked_bg",
                &cfg.checkbox_unchecked_bg,
            )?,
            checkbox_unchecked_border: color_from_hex(
                "colors.checkbox_unchecked_border",
                &cfg.checkbox_unchecked_border,
            )?,
            status_success: color_from_hex("colors.status_success", &cfg.status_success)?,
            status_warning: color_from_hex("colors.status_warning", &cfg.status_warning)?,
            status_error: color_from_hex("colors.status_error", &cfg.status_error)?,
            shadow_color: color_from_hex("colors.shadow_color", &cfg.shadow_color)?,
        })
    }
}

fn color_from_hex(field: &str, value: &str) -> Result<Color32, IdbxError> {
    let [r, g, b, a] = parse_hex_rgba(field, value)?;
    Ok(Color32::from_rgba_unmultiplied(r, g, b, a))
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRadii {
    pub window: CornerRadius,
    pub panel: CornerRadius,
    pub card: CornerRadius,
    pub button: CornerRadius,
    pub input: CornerRadius,
    pub keycap: CornerRadius,
    pub checkbox: CornerRadius,
    pub pill: CornerRadius,
}

impl ResolvedRadii {
    fn from_config(cfg: &ThemeRadiiConfig) -> Self {
        Self {
            window: radius_u8(cfg.window),
            panel: radius_u8(cfg.panel),
            card: radius_u8(cfg.card),
            button: radius_u8(cfg.button),
            input: radius_u8(cfg.input),
            keycap: radius_u8(cfg.keycap),
            checkbox: radius_u8(cfg.checkbox),
            pill: radius_u8(cfg.pill),
        }
    }
}

fn radius_u8(value: f32) -> CornerRadius {
    CornerRadius::same(value.round().clamp(0.0, 255.0) as u8)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedShadows {
    pub card: Shadow,
    pub panel: Shadow,
    pub floating: Shadow,
}

impl ResolvedShadows {
    fn from_config(
        shadow_color: &Color32,
        opacity: &ThemeOpacityConfig,
        radii: &ThemeRadiiConfig,
    ) -> Self {
        let base_color = shadow_color.gamma_multiply(opacity.shadow.clamp(0.0, 1.0));
        let card_offset_y = (radii.shadow_depth * 0.5).round().clamp(0.0, 127.0) as i8;
        let panel_offset_y = radii.shadow_depth.round().clamp(0.0, 127.0) as i8;
        let floating_offset_y = (radii.shadow_depth * 1.25).round().clamp(0.0, 127.0) as i8;

        let card_blur = (opacity.blur * 0.65).round().clamp(0.0, 255.0) as u8;
        let panel_blur = opacity.blur.round().clamp(0.0, 255.0) as u8;
        let floating_blur = (opacity.blur * 1.2).round().clamp(0.0, 255.0) as u8;
        let spread = radii.shadow_spread.round().clamp(0.0, 255.0) as u8;

        Self {
            card: Shadow {
                offset: [0, card_offset_y],
                blur: card_blur,
                spread: 0,
                color: base_color,
            },
            panel: Shadow {
                offset: [0, panel_offset_y],
                blur: panel_blur,
                spread,
                color: base_color,
            },
            floating: Shadow {
                offset: [0, floating_offset_y],
                blur: floating_blur,
                spread,
                color: base_color,
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedSpacing {
    pub density: DensityPreset,
    pub multiplier: f32,
    pub row_height: f32,
    pub sidebar_width: f32,
    pub toolbar_height: f32,
    pub panel_padding: f32,
    pub item_spacing: f32,
    pub cell_padding_x: f32,
    pub cell_padding_y: f32,
}

impl ResolvedSpacing {
    fn from_config(cfg: &ThemeDensityConfig, density_override: Option<DensityPreset>) -> Self {
        let density = density_override.unwrap_or(cfg.preset);
        let multiplier = cfg.multiplier_for(density);
        Self {
            density,
            multiplier,
            row_height: (cfg.base_row_height * multiplier).round(),
            sidebar_width: cfg.base_sidebar_width,
            toolbar_height: (cfg.base_toolbar_height * multiplier).round(),
            panel_padding: (cfg.base_panel_padding * multiplier).round(),
            item_spacing: (cfg.base_item_spacing * multiplier).round(),
            cell_padding_x: (cfg.base_cell_padding_x * multiplier).round(),
            cell_padding_y: (cfg.base_cell_padding_y * multiplier).round(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedTypography {
    pub ui_family: String,
    pub mono_family: String,
    pub ui_font_path: Option<String>,
    pub mono_font_path: Option<String>,
    pub body_size: f32,
    pub heading_size: f32,
    pub small_size: f32,
    pub mono_size: f32,
    pub table_header_size: f32,
}

impl ResolvedTypography {
    fn from_config(cfg: &ThemeFontConfig) -> Self {
        Self {
            ui_family: cfg.ui_family.clone(),
            mono_family: cfg.mono_family.clone(),
            ui_font_path: cfg.ui_font_path.clone(),
            mono_font_path: cfg.mono_font_path.clone(),
            body_size: cfg.body_size,
            heading_size: cfg.heading_size,
            small_size: cfg.small_size,
            mono_size: cfg.mono_size,
            table_header_size: cfg.table_header_size,
        }
    }
}
