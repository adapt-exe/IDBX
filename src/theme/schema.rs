use serde::{Deserialize, Serialize};

use crate::error::IdbxError;
use crate::theme::resolved::ResolvedTheme;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum DensityPreset {
    Compact,
    #[default]
    Comfortable,
    Spacious,
}

impl DensityPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Compact => "Compact",
            Self::Comfortable => "Comfortable",
            Self::Spacious => "Spacious",
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Compact => Self::Comfortable,
            Self::Comfortable => Self::Spacious,
            Self::Spacious => Self::Compact,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ThemeFormat {
    Toml,
    Json,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeConfig {
    pub name: String,
    pub brand_name: String,
    pub colors: ThemeColorsConfig,
    pub opacity: ThemeOpacityConfig,
    pub radii: ThemeRadiiConfig,
    pub fonts: ThemeFontConfig,
    pub density: ThemeDensityConfig,
}

impl Default for ThemeConfig {
    fn default() -> Self {
        Self {
            name: "Obsidian & Slate Glass".to_owned(),
            brand_name: "IDBX".to_owned(),
            colors: ThemeColorsConfig::default(),
            opacity: ThemeOpacityConfig::default(),
            radii: ThemeRadiiConfig::default(),
            fonts: ThemeFontConfig::default(),
            density: ThemeDensityConfig::default(),
        }
    }
}

impl ThemeConfig {
    pub fn from_toml_str(source: &str) -> Result<Self, IdbxError> {
        let config: Self = toml::from_str(source)?;
        Ok(config)
    }

    pub fn from_json_str(source: &str) -> Result<Self, IdbxError> {
        let config: Self = serde_json::from_str(source)?;
        Ok(config)
    }

    pub fn to_toml_pretty(&self) -> Result<String, IdbxError> {
        let serialized = toml::to_string_pretty(self)?;
        Ok(serialized)
    }

    pub fn to_json_pretty(&self) -> Result<String, IdbxError> {
        let serialized = serde_json::to_string_pretty(self)?;
        Ok(serialized)
    }

    pub fn validate(&self) -> Result<(), IdbxError> {
        if self.name.trim().is_empty() {
            return Err(IdbxError::ThemeValidation {
                field: "name".to_owned(),
                message: "theme name must not be empty".to_owned(),
            });
        }
        if self.brand_name.trim().is_empty() {
            return Err(IdbxError::ThemeValidation {
                field: "brand_name".to_owned(),
                message: "brand name must not be empty".to_owned(),
            });
        }
        self.colors.validate()?;
        self.opacity.validate()?;
        self.radii.validate()?;
        self.fonts.validate()?;
        self.density.validate()?;
        Ok(())
    }

    pub fn resolve(&self) -> Result<ResolvedTheme, IdbxError> {
        self.resolve_with_density(None)
    }

    pub fn resolve_with_density(
        &self,
        density_override: Option<DensityPreset>,
    ) -> Result<ResolvedTheme, IdbxError> {
        self.validate()?;
        ResolvedTheme::from_validated_config(self, density_override)
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeColorsConfig {
    pub workspace_bg: String,
    pub workspace_gradient_top: String,
    pub workspace_gradient_bottom: String,
    pub sidebar_bg: String,
    pub sidebar_item_active_bg: String,
    pub sidebar_item_hover_bg: String,
    pub sidebar_text: String,
    pub sidebar_text_muted: String,
    pub table_bg: String,
    pub table_header_bg: String,
    pub table_row_even_bg: String,
    pub table_row_odd_bg: String,
    pub table_row_hover_bg: String,
    pub table_row_selected_bg: String,
    pub table_text: String,
    pub table_text_muted: String,
    pub table_grid_border: String,
    pub glass_top: String,
    pub glass_mid: String,
    pub glass_bottom: String,
    pub glass_highlight: String,
    pub glass_border: String,
    pub glass_pill_active_bg: String,
    pub glass_pill_active_text: String,
    pub glass_text: String,
    pub glass_text_muted: String,
    pub rail_bg: String,
    pub rail_active_top: String,
    pub rail_active_bottom: String,
    pub selection_handle: String,
    pub input_well_bg: String,
    pub border_subtle: String,
    pub border_strong: String,
    pub accent: String,
    pub accent_hover: String,
    pub accent_text: String,
    pub amount_positive: String,
    pub amount_negative: String,
    pub amount_neutral: String,
    pub resize_handle: String,
    pub resize_handle_active: String,
    pub keycap_bg: String,
    pub keycap_border: String,
    pub keycap_text: String,
    pub checkbox_checked_bg: String,
    pub checkbox_checked_fg: String,
    pub checkbox_unchecked_bg: String,
    pub checkbox_unchecked_border: String,
    pub status_success: String,
    pub status_warning: String,
    pub status_error: String,
    pub shadow_color: String,
}

impl Default for ThemeColorsConfig {
    fn default() -> Self {
        Self {
            workspace_bg: "#0C0D10".to_owned(),
            workspace_gradient_top: "#16171B".to_owned(),
            workspace_gradient_bottom: "#090A0D".to_owned(),
            sidebar_bg: "#0B0C0F".to_owned(),
            sidebar_item_active_bg: "#171920".to_owned(),
            sidebar_item_hover_bg: "#13151B".to_owned(),
            sidebar_text: "#F4F5F7".to_owned(),
            sidebar_text_muted: "#797E8A".to_owned(),
            table_bg: "#0E0F13".to_owned(),
            table_header_bg: "#0E0F13".to_owned(),
            table_row_even_bg: "#0E0F13".to_owned(),
            table_row_odd_bg: "#101116".to_owned(),
            table_row_hover_bg: "#161820".to_owned(),
            table_row_selected_bg: "#1C212C".to_owned(),
            table_text: "#ECEEF2".to_owned(),
            table_text_muted: "#858A96".to_owned(),
            table_grid_border: "#FFFFFF0D".to_owned(),
            glass_top: "#A7B6C8DC".to_owned(),
            glass_mid: "#7D91AAD6".to_owned(),
            glass_bottom: "#94A8C3DF".to_owned(),
            glass_highlight: "#ECF4FF78".to_owned(),
            glass_border: "#FFFFFF4A".to_owned(),
            glass_pill_active_bg: "#FFFFFF".to_owned(),
            glass_pill_active_text: "#141923".to_owned(),
            glass_text: "#FFFFFF".to_owned(),
            glass_text_muted: "#E6EFFAE0".to_owned(),
            rail_bg: "#141519".to_owned(),
            rail_active_top: "#2A2D36".to_owned(),
            rail_active_bottom: "#191B20".to_owned(),
            selection_handle: "#FFFFFFEB".to_owned(),
            input_well_bg: "#121318".to_owned(),
            border_subtle: "#FFFFFF12".to_owned(),
            border_strong: "#FFFFFF24".to_owned(),
            accent: "#84A3CC".to_owned(),
            accent_hover: "#9BB8DE".to_owned(),
            accent_text: "#0E0F13".to_owned(),
            amount_positive: "#34D399".to_owned(),
            amount_negative: "#F87171".to_owned(),
            amount_neutral: "#9CA3AF".to_owned(),
            resize_handle: "#FFFFFF18".to_owned(),
            resize_handle_active: "#FFFFFF4D".to_owned(),
            keycap_bg: "#1A1C22".to_owned(),
            keycap_border: "#FFFFFF1C".to_owned(),
            keycap_text: "#8E939E".to_owned(),
            checkbox_checked_bg: "#FFFFFF".to_owned(),
            checkbox_checked_fg: "#0E0F13".to_owned(),
            checkbox_unchecked_bg: "#2E3037".to_owned(),
            checkbox_unchecked_border: "#FFFFFF1A".to_owned(),
            status_success: "#34D399".to_owned(),
            status_warning: "#FBBF24".to_owned(),
            status_error: "#F87171".to_owned(),
            shadow_color: "#000000D8".to_owned(),
        }
    }
}

impl ThemeColorsConfig {
    pub fn validate(&self) -> Result<(), IdbxError> {
        let pairs = [
            ("colors.workspace_bg", &self.workspace_bg),
            ("colors.workspace_gradient_top", &self.workspace_gradient_top),
            (
                "colors.workspace_gradient_bottom",
                &self.workspace_gradient_bottom,
            ),
            ("colors.sidebar_bg", &self.sidebar_bg),
            ("colors.sidebar_item_active_bg", &self.sidebar_item_active_bg),
            ("colors.sidebar_item_hover_bg", &self.sidebar_item_hover_bg),
            ("colors.sidebar_text", &self.sidebar_text),
            ("colors.sidebar_text_muted", &self.sidebar_text_muted),
            ("colors.table_bg", &self.table_bg),
            ("colors.table_header_bg", &self.table_header_bg),
            ("colors.table_row_even_bg", &self.table_row_even_bg),
            ("colors.table_row_odd_bg", &self.table_row_odd_bg),
            ("colors.table_row_hover_bg", &self.table_row_hover_bg),
            ("colors.table_row_selected_bg", &self.table_row_selected_bg),
            ("colors.table_text", &self.table_text),
            ("colors.table_text_muted", &self.table_text_muted),
            ("colors.table_grid_border", &self.table_grid_border),
            ("colors.glass_top", &self.glass_top),
            ("colors.glass_mid", &self.glass_mid),
            ("colors.glass_bottom", &self.glass_bottom),
            ("colors.glass_highlight", &self.glass_highlight),
            ("colors.glass_border", &self.glass_border),
            ("colors.glass_pill_active_bg", &self.glass_pill_active_bg),
            (
                "colors.glass_pill_active_text",
                &self.glass_pill_active_text,
            ),
            ("colors.glass_text", &self.glass_text),
            ("colors.glass_text_muted", &self.glass_text_muted),
            ("colors.rail_bg", &self.rail_bg),
            ("colors.rail_active_top", &self.rail_active_top),
            ("colors.rail_active_bottom", &self.rail_active_bottom),
            ("colors.selection_handle", &self.selection_handle),
            ("colors.input_well_bg", &self.input_well_bg),
            ("colors.border_subtle", &self.border_subtle),
            ("colors.border_strong", &self.border_strong),
            ("colors.accent", &self.accent),
            ("colors.accent_hover", &self.accent_hover),
            ("colors.accent_text", &self.accent_text),
            ("colors.amount_positive", &self.amount_positive),
            ("colors.amount_negative", &self.amount_negative),
            ("colors.amount_neutral", &self.amount_neutral),
            ("colors.resize_handle", &self.resize_handle),
            ("colors.resize_handle_active", &self.resize_handle_active),
            ("colors.keycap_bg", &self.keycap_bg),
            ("colors.keycap_border", &self.keycap_border),
            ("colors.keycap_text", &self.keycap_text),
            ("colors.checkbox_checked_bg", &self.checkbox_checked_bg),
            ("colors.checkbox_checked_fg", &self.checkbox_checked_fg),
            ("colors.checkbox_unchecked_bg", &self.checkbox_unchecked_bg),
            (
                "colors.checkbox_unchecked_border",
                &self.checkbox_unchecked_border,
            ),
            ("colors.status_success", &self.status_success),
            ("colors.status_warning", &self.status_warning),
            ("colors.status_error", &self.status_error),
            ("colors.shadow_color", &self.shadow_color),
        ];

        for (field, value) in pairs {
            parse_hex_rgba(field, value)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeOpacityConfig {
    pub sidebar: f32,
    pub glass_panel: f32,
    pub table_surface: f32,
    pub header_bar: f32,
    pub hover_overlay: f32,
    pub disabled: f32,
    pub shadow: f32,
    pub blur: f32,
}

impl Default for ThemeOpacityConfig {
    fn default() -> Self {
        Self {
            sidebar: 0.98,
            glass_panel: 0.88,
            table_surface: 0.98,
            header_bar: 0.96,
            hover_overlay: 0.08,
            disabled: 0.42,
            shadow: 0.55,
            blur: 28.0,
        }
    }
}

impl ThemeOpacityConfig {
    pub fn validate(&self) -> Result<(), IdbxError> {
        let unit_fields = [
            ("opacity.sidebar", self.sidebar),
            ("opacity.glass_panel", self.glass_panel),
            ("opacity.table_surface", self.table_surface),
            ("opacity.header_bar", self.header_bar),
            ("opacity.hover_overlay", self.hover_overlay),
            ("opacity.disabled", self.disabled),
            ("opacity.shadow", self.shadow),
        ];
        for (field, value) in unit_fields {
            validate_range(field, value, 0.0, 1.0)?;
        }
        validate_range("opacity.blur", self.blur, 0.0, 255.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeRadiiConfig {
    pub window: f32,
    pub panel: f32,
    pub card: f32,
    pub button: f32,
    pub input: f32,
    pub keycap: f32,
    pub checkbox: f32,
    pub pill: f32,
    pub shadow_depth: f32,
    pub shadow_spread: f32,
}

impl Default for ThemeRadiiConfig {
    fn default() -> Self {
        Self {
            window: 16.0,
            panel: 24.0,
            card: 16.0,
            button: 18.0,
            input: 10.0,
            keycap: 6.0,
            checkbox: 5.0,
            pill: 24.0,
            shadow_depth: 14.0,
            shadow_spread: 1.0,
        }
    }
}

impl ThemeRadiiConfig {
    pub fn validate(&self) -> Result<(), IdbxError> {
        let radius_fields = [
            ("radii.window", self.window),
            ("radii.panel", self.panel),
            ("radii.card", self.card),
            ("radii.button", self.button),
            ("radii.input", self.input),
            ("radii.keycap", self.keycap),
            ("radii.checkbox", self.checkbox),
            ("radii.pill", self.pill),
        ];
        for (field, value) in radius_fields {
            validate_range(field, value, 0.0, 255.0)?;
        }
        validate_range("radii.shadow_depth", self.shadow_depth, 0.0, 64.0)?;
        validate_range("radii.shadow_spread", self.shadow_spread, 0.0, 64.0)?;
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeFontConfig {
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

impl Default for ThemeFontConfig {
    fn default() -> Self {
        Self {
            ui_family: "Bahnschrift".to_owned(),
            mono_family: "Cascadia Mono".to_owned(),
            ui_font_path: None,
            mono_font_path: None,
            body_size: 13.5,
            heading_size: 15.5,
            small_size: 11.5,
            mono_size: 12.5,
            table_header_size: 12.5,
        }
    }
}

impl ThemeFontConfig {
    pub fn validate(&self) -> Result<(), IdbxError> {
        if self.ui_family.trim().is_empty() {
            return Err(IdbxError::ThemeValidation {
                field: "fonts.ui_family".to_owned(),
                message: "ui_family must not be empty".to_owned(),
            });
        }
        if self.mono_family.trim().is_empty() {
            return Err(IdbxError::ThemeValidation {
                field: "fonts.mono_family".to_owned(),
                message: "mono_family must not be empty".to_owned(),
            });
        }
        let size_fields = [
            ("fonts.body_size", self.body_size),
            ("fonts.heading_size", self.heading_size),
            ("fonts.small_size", self.small_size),
            ("fonts.mono_size", self.mono_size),
            ("fonts.table_header_size", self.table_header_size),
        ];
        for (field, value) in size_fields {
            validate_range(field, value, 6.0, 96.0)?;
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ThemeDensityConfig {
    pub preset: DensityPreset,
    pub compact_multiplier: f32,
    pub comfortable_multiplier: f32,
    pub spacious_multiplier: f32,
    pub base_row_height: f32,
    pub base_sidebar_width: f32,
    pub base_toolbar_height: f32,
    pub base_panel_padding: f32,
    pub base_item_spacing: f32,
    pub base_cell_padding_x: f32,
    pub base_cell_padding_y: f32,
}

impl Default for ThemeDensityConfig {
    fn default() -> Self {
        Self {
            preset: DensityPreset::Comfortable,
            compact_multiplier: 0.85,
            comfortable_multiplier: 1.0,
            spacious_multiplier: 1.25,
            base_row_height: 32.0,
            base_sidebar_width: 224.0,
            base_toolbar_height: 44.0,
            base_panel_padding: 12.0,
            base_item_spacing: 8.0,
            base_cell_padding_x: 10.0,
            base_cell_padding_y: 6.0,
        }
    }
}

impl ThemeDensityConfig {
    pub fn multiplier_for(&self, preset: DensityPreset) -> f32 {
        match preset {
            DensityPreset::Compact => self.compact_multiplier,
            DensityPreset::Comfortable => self.comfortable_multiplier,
            DensityPreset::Spacious => self.spacious_multiplier,
        }
    }

    pub fn validate(&self) -> Result<(), IdbxError> {
        let multipliers = [
            ("density.compact_multiplier", self.compact_multiplier),
            (
                "density.comfortable_multiplier",
                self.comfortable_multiplier,
            ),
            ("density.spacious_multiplier", self.spacious_multiplier),
        ];
        for (field, value) in multipliers {
            validate_range(field, value, 0.5, 2.5)?;
        }

        let base_dims = [
            ("density.base_row_height", self.base_row_height, 16.0, 128.0),
            (
                "density.base_sidebar_width",
                self.base_sidebar_width,
                120.0,
                640.0,
            ),
            (
                "density.base_toolbar_height",
                self.base_toolbar_height,
                24.0,
                128.0,
            ),
            (
                "density.base_panel_padding",
                self.base_panel_padding,
                0.0,
                64.0,
            ),
            (
                "density.base_item_spacing",
                self.base_item_spacing,
                0.0,
                64.0,
            ),
            (
                "density.base_cell_padding_x",
                self.base_cell_padding_x,
                0.0,
                64.0,
            ),
            (
                "density.base_cell_padding_y",
                self.base_cell_padding_y,
                0.0,
                64.0,
            ),
        ];
        for (field, value, min, max) in base_dims {
            validate_range(field, value, min, max)?;
        }
        Ok(())
    }
}

pub(crate) fn validate_range(
    field: &str,
    value: f32,
    min: f32,
    max: f32,
) -> Result<(), IdbxError> {
    if !value.is_finite() || value < min || value > max {
        return Err(IdbxError::ThemeValidation {
            field: field.to_owned(),
            message: format!("value {value} must be finite and within {min}..={max}"),
        });
    }
    Ok(())
}

pub(crate) fn parse_hex_rgba(field: &str, value: &str) -> Result<[u8; 4], IdbxError> {
    let Some(hex) = value.strip_prefix('#') else {
        return Err(IdbxError::InvalidColor {
            field: field.to_owned(),
            value: value.to_owned(),
            message: "color must start with '#'".to_owned(),
        });
    };

    if hex.len() != 6 && hex.len() != 8 {
        return Err(IdbxError::InvalidColor {
            field: field.to_owned(),
            value: value.to_owned(),
            message: "expected #RRGGBB or #RRGGBBAA format".to_owned(),
        });
    }

    if !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(IdbxError::InvalidColor {
            field: field.to_owned(),
            value: value.to_owned(),
            message: "color contains non-hexadecimal characters".to_owned(),
        });
    }

    let r = parse_hex_byte(field, value, &hex[0..2])?;
    let g = parse_hex_byte(field, value, &hex[2..4])?;
    let b = parse_hex_byte(field, value, &hex[4..6])?;
    let a = if hex.len() == 8 {
        parse_hex_byte(field, value, &hex[6..8])?
    } else {
        255
    };

    Ok([r, g, b, a])
}

fn parse_hex_byte(field: &str, full: &str, slice: &str) -> Result<u8, IdbxError> {
    u8::from_str_radix(slice, 16).map_err(|_| IdbxError::InvalidColor {
        field: field.to_owned(),
        value: full.to_owned(),
        message: "invalid hex byte".to_owned(),
    })
}
