use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime};

use egui::{Color32, CornerRadius};

use idbx::error::IdbxError;
use idbx::theme::{DensityPreset, ThemeConfig, ThemeFormat, ThemeLoader, ThemeWatcher};

struct TempDirGuard {
    path: PathBuf,
}

impl TempDirGuard {
    fn new(prefix: &str) -> Self {
        let nanos = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!("{prefix}_{}_{}", std::process::id(), nanos));
        fs::create_dir_all(&dir).unwrap();
        Self { path: dir }
    }

    fn file(&self, name: &str) -> PathBuf {
        self.path.join(name)
    }
}

impl Drop for TempDirGuard {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.path);
    }
}

#[test]
fn load_sample_theme_toml_and_json_presets() {
    let toml_path = Path::new("theme.toml");
    assert_eq!(
        ThemeLoader::detect_format(toml_path).unwrap(),
        ThemeFormat::Toml
    );
    let toml_cfg = ThemeLoader::load_from_path(toml_path).unwrap();
    assert_eq!(toml_cfg.name, "Obsidian & Slate Glass");
    assert_eq!(toml_cfg.brand_name, "IDBX");
    assert_eq!(toml_cfg, ThemeConfig::default());
    let resolved_toml = toml_cfg.resolve().unwrap();
    assert_eq!(
        resolved_toml.colors.workspace_bg,
        Color32::from_rgb(0x0C, 0x0D, 0x10)
    );
    assert_eq!(
        resolved_toml.colors.sidebar_bg,
        Color32::from_rgb(0x0B, 0x0C, 0x0F)
    );
    assert_eq!(
        resolved_toml.colors.table_bg,
        Color32::from_rgb(0x0E, 0x0F, 0x13)
    );
    assert_eq!(
        resolved_toml.colors.rail_bg,
        Color32::from_rgb(0x14, 0x15, 0x19)
    );
    assert_eq!(
        resolved_toml.colors.rail_active_top,
        Color32::from_rgb(0x2A, 0x2D, 0x36)
    );
    assert_eq!(
        resolved_toml.colors.rail_active_bottom,
        Color32::from_rgb(0x19, 0x1B, 0x20)
    );
    assert_eq!(
        resolved_toml.colors.selection_handle,
        Color32::from_rgba_unmultiplied(0xFF, 0xFF, 0xFF, 0xEB)
    );
    assert_eq!(
        resolved_toml.colors.glass_pill_active_bg,
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    );
    assert_eq!(
        resolved_toml.colors.glass_pill_active_text,
        Color32::from_rgb(0x14, 0x19, 0x23)
    );
    assert_eq!(
        resolved_toml.colors.glass_text,
        Color32::from_rgb(0xFF, 0xFF, 0xFF)
    );
    assert_eq!(
        resolved_toml.colors.glass_text_muted,
        Color32::from_rgba_unmultiplied(0xE6, 0xEF, 0xFA, 0xE0)
    );
    assert_eq!(
        resolved_toml.colors.input_well_bg,
        Color32::from_rgb(0x12, 0x13, 0x18)
    );
    assert_eq!(resolved_toml.radii.card, CornerRadius::same(16));
    assert_eq!(resolved_toml.radii.panel, CornerRadius::same(24));
    assert!(resolved_toml.shadows.panel.blur > 0);
    assert_eq!(resolved_toml.spacing.density, DensityPreset::Comfortable);

    let json_path = Path::new("themes/slate_glass.json");
    assert_eq!(
        ThemeLoader::detect_format(json_path).unwrap(),
        ThemeFormat::Json
    );
    let json_cfg = ThemeLoader::load_from_path(json_path).unwrap();
    assert_eq!(json_cfg.name, "Slate Glass");
    assert_eq!(json_cfg.density.preset, DensityPreset::Compact);
    let resolved_json = json_cfg.resolve().unwrap();
    assert_eq!(
        resolved_json.colors.accent,
        Color32::from_rgb(0x38, 0xBD, 0xF8)
    );
    assert_eq!(resolved_json.spacing.density, DensityPreset::Compact);
}

#[test]
fn toml_and_json_roundtrip_and_parse_errors() {
    let original = ThemeConfig::default();

    let toml_str = original.to_toml_pretty().unwrap();
    let parsed_toml = ThemeConfig::from_toml_str(&toml_str).unwrap();
    assert_eq!(original, parsed_toml);

    let json_str = original.to_json_pretty().unwrap();
    let parsed_json = ThemeConfig::from_json_str(&json_str).unwrap();
    assert_eq!(original, parsed_json);

    let bad_toml = ThemeConfig::from_toml_str("name = [unclosed").unwrap_err();
    assert!(matches!(bad_toml, IdbxError::ThemeParseToml(_)));

    let bad_json = ThemeConfig::from_json_str("{ not valid json }").unwrap_err();
    assert!(matches!(bad_json, IdbxError::ThemeParseJson(_)));
}

#[test]
fn strict_hex_color_validation_and_rgba_conversion() {
    let valid_rgba = ThemeConfig {
        colors: idbx::theme::ThemeColorsConfig {
            glass_top: "#11223380".to_owned(),
            ..Default::default()
        },
        ..Default::default()
    };
    let resolved = valid_rgba.resolve().unwrap();
    assert_eq!(
        resolved.colors.glass_top,
        Color32::from_rgba_unmultiplied(0x11, 0x22, 0x33, 0x80)
    );

    let invalid_hexes = [
        "FFFFFF",
        "#FFF",
        "#FFFF",
        "#12345",
        "#1234567",
        "#123456789",
        "#GGGGGG",
        "#12345G",
        " #FFFFFF",
        "",
    ];

    for bad in invalid_hexes {
        let mut cfg = ThemeConfig::default();
        cfg.colors.accent = bad.to_owned();
        let err = cfg.validate().unwrap_err();
        assert!(
            matches!(err, IdbxError::InvalidColor { .. }),
            "expected InvalidColor for `{bad}`, got {err:?}"
        );
    }

    let mut bad_rail = ThemeConfig::default();
    bad_rail.colors.rail_bg = "#12345".to_owned();
    assert!(matches!(
        bad_rail.validate(),
        Err(IdbxError::InvalidColor { .. })
    ));

    let mut bad_handle = ThemeConfig::default();
    bad_handle.colors.selection_handle = "ZZZZZZ".to_owned();
    assert!(matches!(
        bad_handle.validate(),
        Err(IdbxError::InvalidColor { .. })
    ));
}

#[test]
fn strict_numeric_bounds_validation_including_nan_and_inf() {
    let cfg = ThemeConfig {
        name: "   ".to_owned(),
        ..Default::default()
    };
    assert!(matches!(
        cfg.validate(),
        Err(IdbxError::ThemeValidation { .. })
    ));

    let bad_brand = ThemeConfig {
        brand_name: "  ".to_owned(),
        ..Default::default()
    };
    assert!(matches!(
        bad_brand.validate(),
        Err(IdbxError::ThemeValidation { .. })
    ));

    let bad_opacities = [-0.01, 1.01, f32::NAN, f32::INFINITY, f32::NEG_INFINITY];
    for val in bad_opacities {
        let mut cfg = ThemeConfig::default();
        cfg.opacity.glass_panel = val;
        assert!(matches!(
            cfg.validate(),
            Err(IdbxError::ThemeValidation { .. })
        ));
    }

    for val in [-1.0, 255.5, f32::NAN, f32::INFINITY] {
        let mut cfg = ThemeConfig::default();
        cfg.opacity.blur = val;
        assert!(matches!(
            cfg.validate(),
            Err(IdbxError::ThemeValidation { .. })
        ));
    }

    for val in [-0.5, 256.0, f32::NAN, f32::INFINITY] {
        let mut cfg = ThemeConfig::default();
        cfg.radii.card = val;
        assert!(matches!(
            cfg.validate(),
            Err(IdbxError::ThemeValidation { .. })
        ));
    }

    for val in [-1.0, 64.5, f32::NAN, f32::INFINITY] {
        let mut cfg = ThemeConfig::default();
        cfg.radii.shadow_depth = val;
        assert!(matches!(
            cfg.validate(),
            Err(IdbxError::ThemeValidation { .. })
        ));
    }

    for val in [5.9, 96.5, f32::NAN, f32::INFINITY] {
        let mut cfg = ThemeConfig::default();
        cfg.fonts.body_size = val;
        assert!(matches!(
            cfg.validate(),
            Err(IdbxError::ThemeValidation { .. })
        ));
    }

    for val in [0.49, 2.51, f32::NAN, f32::INFINITY] {
        let mut cfg = ThemeConfig::default();
        cfg.density.compact_multiplier = val;
        assert!(matches!(
            cfg.validate(),
            Err(IdbxError::ThemeValidation { .. })
        ));
    }
}

#[test]
fn density_overrides_scale_spacing_tokens() {
    let cfg = ThemeConfig::default();
    let compact = cfg
        .resolve_with_density(Some(DensityPreset::Compact))
        .unwrap();
    let comfortable = cfg
        .resolve_with_density(Some(DensityPreset::Comfortable))
        .unwrap();
    let spacious = cfg
        .resolve_with_density(Some(DensityPreset::Spacious))
        .unwrap();

    assert_eq!(compact.spacing.density, DensityPreset::Compact);
    assert_eq!(comfortable.spacing.density, DensityPreset::Comfortable);
    assert_eq!(spacious.spacing.density, DensityPreset::Spacious);

    assert!(compact.spacing.row_height < comfortable.spacing.row_height);
    assert!(comfortable.spacing.row_height < spacious.spacing.row_height);
    assert!(compact.spacing.panel_padding < spacious.spacing.panel_padding);
    assert!(compact.spacing.toolbar_height < spacious.spacing.toolbar_height);
}

#[test]
fn theme_watcher_reloads_on_valid_change_and_retains_on_error() {
    let temp = TempDirGuard::new("idbx_theme_watch");
    let path = temp.file("active_theme.toml");

    let initial = ThemeConfig::default();
    ThemeLoader::save_to_path(&path, &initial).unwrap();

    let mut watcher = ThemeWatcher::new(&path, Duration::from_millis(10)).unwrap();
    assert!(watcher.last_error().is_none());
    assert_eq!(watcher.current().name, "Obsidian & Slate Glass");
    let initial_accent = watcher.current().colors.accent;

    std::thread::sleep(Duration::from_millis(25));
    fs::write(&path, "not valid = [toml").unwrap();
    bump_mtime(&path, 2);

    assert!(!watcher.poll());
    assert!(matches!(
        watcher.last_error(),
        Some(IdbxError::ThemeParseToml(_))
    ));
    assert_eq!(watcher.current().name, "Obsidian & Slate Glass");
    assert_eq!(watcher.current().colors.accent, initial_accent);

    let mut invalid_color = ThemeConfig::default();
    invalid_color.colors.accent = "#BAD".to_owned();
    fs::write(&path, invalid_color.to_toml_pretty().unwrap()).unwrap();
    bump_mtime(&path, 4);
    std::thread::sleep(Duration::from_millis(25));

    assert!(!watcher.poll());
    assert!(matches!(
        watcher.last_error(),
        Some(IdbxError::InvalidColor { .. })
    ));
    assert_eq!(watcher.current().colors.accent, initial_accent);

    let mut updated = ThemeConfig {
        name: "Updated Coral".to_owned(),
        ..Default::default()
    };
    updated.colors.accent = "#EF4444".to_owned();
    ThemeLoader::save_to_path(&path, &updated).unwrap();
    bump_mtime(&path, 6);
    std::thread::sleep(Duration::from_millis(25));

    assert!(watcher.poll());
    assert!(watcher.last_error().is_none());
    assert_eq!(watcher.current().name, "Updated Coral");
    assert_eq!(
        watcher.current().colors.accent,
        Color32::from_rgb(0xEF, 0x44, 0x44)
    );

    watcher
        .set_density_override(Some(DensityPreset::Spacious))
        .unwrap();
    assert_eq!(
        watcher.current().spacing.density,
        DensityPreset::Spacious
    );
}

#[test]
fn theme_watcher_with_fallback_and_switch_path() {
    let temp = TempDirGuard::new("idbx_theme_fallback");
    let missing_path = temp.file("does_not_exist.toml");

    let mut watcher =
        ThemeWatcher::with_fallback(&missing_path, Duration::from_millis(10), ThemeConfig::default())
            .unwrap();
    assert!(matches!(watcher.last_error(), Some(IdbxError::ThemeIo { .. })));
    assert_eq!(watcher.current().name, "Obsidian & Slate Glass");

    watcher.switch_path("themes/slate_glass.json").unwrap();
    assert!(watcher.last_error().is_none());
    assert_eq!(watcher.current().name, "Slate Glass");
}

fn bump_mtime(path: &Path, offset_secs: u64) {
    let target = SystemTime::now() + Duration::from_secs(offset_secs);
    let file = fs::OpenOptions::new().write(true).open(path).unwrap();
    file.set_modified(target).unwrap();
}
