use std::f32::consts::FRAC_PI_2;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use egui::epaint::{Mesh, RectShape, StrokeKind, Vertex};
use egui::style::{Selection, WidgetVisuals, Widgets};
use egui::{
    Align2, Color32, Context, CornerRadius, FontData, FontDefinitions, FontFamily, FontId, Id,
    Margin, Painter, Pos2, Rect, Response, Sense, Shadow, Stroke, TextStyle, Ui, Vec2, Visuals,
    pos2, vec2,
};

use crate::error::IdbxError;
use crate::theme::{ResolvedTheme, ResolvedTypography};
use crate::ui::SelectAllState;
use crate::ui::icons::{IconKind, paint_icon};

#[derive(Clone, PartialEq, Eq)]
struct FontCacheKey {
    ui_family: String,
    mono_family: String,
    ui_font_path: Option<String>,
    mono_font_path: Option<String>,
}

impl FontCacheKey {
    fn from_typography(t: &ResolvedTypography) -> Self {
        Self {
            ui_family: t.ui_family.clone(),
            mono_family: t.mono_family.clone(),
            ui_font_path: t.ui_font_path.clone(),
            mono_font_path: t.mono_font_path.clone(),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
struct FontCacheEntry {
    key: FontCacheKey,
    error: Option<(String, String)>,
}

pub fn invalidate_font_cache(ctx: &Context) {
    let cache_id = Id::unique("idbx_font_cache_key");
    ctx.data_mut(|d| {
        d.remove::<FontCacheEntry>(cache_id);
    });
}

pub fn apply_theme_to_context(ctx: &Context, theme: &ResolvedTheme) -> Result<(), IdbxError> {
    let font_key = FontCacheKey::from_typography(&theme.typography);
    let cache_id = Id::unique("idbx_font_cache_key");
    let cached = ctx.data(|d| d.get_temp::<FontCacheEntry>(cache_id));

    let mut font_result = Ok(());
    match cached {
        Some(entry) if entry.key == font_key => {
            if let Some((path, message)) = entry.error {
                font_result = Err(IdbxError::FontLoad { path, message });
            }
        }
        _ => match build_font_definitions(&theme.typography) {
            Ok(defs) => {
                ctx.set_fonts(defs);
                ctx.data_mut(|d| {
                    d.insert_temp(
                        cache_id,
                        FontCacheEntry {
                            key: font_key,
                            error: None,
                        },
                    );
                });
            }
            Err(err) => {
                let err_pair = match &err {
                    IdbxError::FontLoad { path, message } => (path.clone(), message.clone()),
                    other => (String::new(), other.to_string()),
                };
                ctx.data_mut(|d| {
                    d.insert_temp(
                        cache_id,
                        FontCacheEntry {
                            key: font_key,
                            error: Some(err_pair),
                        },
                    );
                });
                font_result = Err(err);
            }
        },
    }

    ctx.set_theme(egui::Theme::Dark);
    ctx.all_styles_mut(|style| apply_theme_to_style(style, theme));
    font_result
}

fn apply_theme_to_style(style: &mut egui::Style, theme: &ResolvedTheme) {
    let c = &theme.colors;
    let mut visuals = Visuals::dark();

    visuals.dark_mode = true;
    visuals.override_text_color = Some(c.table_text);
    visuals.weak_text_color = Some(c.table_text_muted);
    visuals.panel_fill = c.workspace_bg;
    visuals.window_fill = c.table_bg;
    visuals.extreme_bg_color = c.input_well_bg;
    visuals.text_edit_bg_color = Some(c.input_well_bg);
    visuals.faint_bg_color = c.table_row_odd_bg;
    visuals.hyperlink_color = c.accent;
    visuals.warn_fg_color = c.status_warning;
    visuals.error_fg_color = c.status_error;
    visuals.window_corner_radius = theme.radii.window;
    visuals.menu_corner_radius = theme.radii.card;
    visuals.window_shadow = theme.shadows.floating;
    visuals.popup_shadow = theme.shadows.panel;
    visuals.window_stroke = Stroke::new(1.0, c.border_subtle);
    visuals.disabled_alpha = theme.opacity.disabled;
    visuals.text_cursor.stroke = Stroke::new(1.5, c.accent);
    visuals.selection = Selection {
        bg_fill: c.table_row_selected_bg,
        stroke: Stroke::new(1.0, c.accent),
    };
    visuals.widgets = build_widgets_visuals(theme);

    style.visuals = visuals;
    style.spacing.item_spacing = Vec2::splat(theme.spacing.item_spacing);
    style.spacing.window_margin =
        Margin::same(theme.spacing.panel_padding.round().clamp(0.0, 127.0) as i8);
    style.spacing.button_padding =
        Vec2::new(theme.spacing.cell_padding_x, theme.spacing.cell_padding_y);
    style.spacing.interact_size.y = theme.spacing.row_height.min(28.0);

    let t = &theme.typography;
    style
        .text_styles
        .insert(TextStyle::Body, FontId::new(t.body_size, FontFamily::Proportional));
    style.text_styles.insert(
        TextStyle::Heading,
        FontId::new(t.heading_size, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Small,
        FontId::new(t.small_size, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Button,
        FontId::new(t.body_size, FontFamily::Proportional),
    );
    style.text_styles.insert(
        TextStyle::Monospace,
        FontId::new(t.mono_size, FontFamily::Monospace),
    );
    style.text_styles.insert(
        TextStyle::Name("TableHeader".into()),
        FontId::new(t.table_header_size, FontFamily::Proportional),
    );
}

fn build_widgets_visuals(theme: &ResolvedTheme) -> Widgets {
    let c = &theme.colors;
    let r = theme.radii.button;
    Widgets {
        noninteractive: WidgetVisuals {
            weak_bg_fill: c.table_bg,
            bg_fill: c.table_bg,
            bg_stroke: Stroke::new(1.0, c.border_subtle),
            fg_stroke: Stroke::new(1.0, c.table_text_muted),
            corner_radius: r,
            expansion: 0.0,
        },
        inactive: WidgetVisuals {
            weak_bg_fill: c.sidebar_item_hover_bg,
            bg_fill: c.input_well_bg,
            bg_stroke: Stroke::new(1.0, c.border_subtle),
            fg_stroke: Stroke::new(1.0, c.table_text),
            corner_radius: r,
            expansion: 0.0,
        },
        hovered: WidgetVisuals {
            weak_bg_fill: c.table_row_hover_bg,
            bg_fill: c.sidebar_item_active_bg,
            bg_stroke: Stroke::new(1.0, c.border_strong),
            fg_stroke: Stroke::new(1.0, c.sidebar_text),
            corner_radius: r,
            expansion: 0.0,
        },
        active: WidgetVisuals {
            weak_bg_fill: c.table_row_selected_bg,
            bg_fill: c.sidebar_item_active_bg,
            bg_stroke: Stroke::new(1.0, c.accent),
            fg_stroke: Stroke::new(1.0, c.sidebar_text),
            corner_radius: r,
            expansion: 0.0,
        },
        open: WidgetVisuals {
            weak_bg_fill: c.sidebar_item_active_bg,
            bg_fill: c.sidebar_item_active_bg,
            bg_stroke: Stroke::new(1.0, c.border_strong),
            fg_stroke: Stroke::new(1.0, c.sidebar_text),
            corner_radius: r,
            expansion: 0.0,
        },
    }
}

fn build_font_definitions(typography: &ResolvedTypography) -> Result<FontDefinitions, IdbxError> {
    let mut defs = FontDefinitions::default();

    if let Some(path) = typography.ui_font_path.as_deref() {
        let data = load_font_file(Path::new(path))?;
        insert_primary_font(&mut defs, "idbx_ui_custom", data, FontFamily::Proportional);
    } else if let Some(path) = find_system_font_path(&typography.ui_family)
        && let Ok(data) = load_font_file(&path)
    {
        insert_primary_font(&mut defs, "idbx_ui_system", data, FontFamily::Proportional);
    }

    if let Some(path) = typography.mono_font_path.as_deref() {
        let data = load_font_file(Path::new(path))?;
        insert_primary_font(&mut defs, "idbx_mono_custom", data, FontFamily::Monospace);
    } else if let Some(path) = find_system_font_path(&typography.mono_family)
        && let Ok(data) = load_font_file(&path)
    {
        insert_primary_font(&mut defs, "idbx_mono_system", data, FontFamily::Monospace);
    }

    Ok(defs)
}

fn insert_primary_font(
    defs: &mut FontDefinitions,
    key: &str,
    data: FontData,
    family: FontFamily,
) {
    defs.font_data.insert(key.to_owned(), Arc::new(data));
    defs.families
        .entry(family)
        .or_default()
        .insert(0, key.to_owned());
}

fn load_font_file(path: &Path) -> Result<FontData, IdbxError> {
    let bytes = std::fs::read(path).map_err(|err| IdbxError::FontLoad {
        path: path.display().to_string(),
        message: err.to_string(),
    })?;
    if !is_valid_sfnt(&bytes) {
        return Err(IdbxError::FontLoad {
            path: path.display().to_string(),
            message: "unsupported font header (expected TTF, OTF, or TTC)".to_owned(),
        });
    }
    Ok(FontData::from_owned(bytes))
}

fn is_valid_sfnt(bytes: &[u8]) -> bool {
    if bytes.len() < 4 {
        return false;
    }
    matches!(
        &bytes[0..4],
        [0x00, 0x01, 0x00, 0x00] | b"OTTO" | b"true" | b"ttcf"
    )
}

fn find_system_font_path(family: &str) -> Option<PathBuf> {
    let normalized = family.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return None;
    }
    let candidates: &[&str] = match normalized.as_str() {
        "bahnschrift" => &["bahnschrift.ttf"],
        "cascadia mono" => &["CascadiaMono.ttf", "CascadiaCode.ttf"],
        "cascadia code" => &["CascadiaCode.ttf", "CascadiaMono.ttf"],
        "segoe ui" => &["segoeui.ttf", "Seguivar.ttf"],
        "consolas" => &["consola.ttf"],
        "arial" => &["arial.ttf"],
        "calibri" => &["calibri.ttf"],
        "verdana" => &["verdana.ttf"],
        "inter" => &["Inter-Regular.ttf", "Inter-Medium.ttf", "InterVariable.ttf", "Inter.ttc"],
        "jetbrains mono" => &[
            "JetBrainsMono-Regular.ttf",
            "JetBrainsMono[wght].ttf",
            "JetBrainsMonoNerdFont-Regular.ttf",
        ],
        "fira code" => &["FiraCode-Regular.ttf", "FiraCode-VF.ttf"],
        "roboto" => &["Roboto-Regular.ttf"],
        "dejavu sans" => &["DejaVuSans.ttf"],
        "dejavu sans mono" => &["DejaVuSansMono.ttf"],
        "liberation sans" => &["LiberationSans-Regular.ttf"],
        "liberation mono" => &["LiberationMono-Regular.ttf"],
        "menlo" => &["Menlo.ttc"],
        "sf pro" | "sf pro text" => &["SFNS.ttf", "SF-Pro-Text-Regular.otf"],
        _ => &[],
    };

    let dirs = system_font_directories();
    let target_stem = normalize_font_token(&normalized);
    let mut visited = 0usize;
    for dir in dirs {
        if !dir.is_dir() {
            continue;
        }
        if let Some(found) = search_font_dir(&dir, candidates, &target_stem, 0, &mut visited) {
            return Some(found);
        }
    }
    None
}

fn search_font_dir(
    dir: &Path,
    candidates: &[&str],
    target_stem: &str,
    depth: usize,
    visited: &mut usize,
) -> Option<PathBuf> {
    if depth > 3 || *visited > 2000 {
        return None;
    }
    for filename in candidates {
        let direct = dir.join(filename);
        if direct.is_file() {
            return Some(direct);
        }
    }
    let Ok(entries) = std::fs::read_dir(dir) else {
        return None;
    };
    let mut subdirs = Vec::new();
    for entry in entries.flatten() {
        *visited += 1;
        if *visited > 2000 {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            subdirs.push(path);
            continue;
        }
        if !path.is_file() {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|s| s.to_str()) else {
            continue;
        };
        if candidates
            .iter()
            .any(|cand| file_name.eq_ignore_ascii_case(cand))
        {
            return Some(path);
        }
        let ext_ok = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| matches!(e.to_ascii_lowercase().as_str(), "ttf" | "otf" | "ttc"));
        if ext_ok && !target_stem.is_empty() {
            let stem = path
                .file_stem()
                .and_then(|s| s.to_str())
                .map(normalize_font_token)
                .unwrap_or_default();
            if stem == target_stem {
                return Some(path);
            }
        }
    }
    for sub in subdirs {
        if let Some(found) = search_font_dir(&sub, candidates, target_stem, depth + 1, visited) {
            return Some(found);
        }
    }
    None
}

fn normalize_font_token(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .filter(|ch| ch.is_ascii_alphanumeric())
        .map(|ch| ch.to_ascii_lowercase())
        .collect();
    for suffix in ["regular", "medium", "book", "roman", "wght"] {
        if let Some(prefix) = cleaned.strip_suffix(suffix)
            && !prefix.is_empty()
        {
            return prefix.to_owned();
        }
    }
    cleaned
}

fn system_font_directories() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Ok(windir) = std::env::var("WINDIR") {
        dirs.push(PathBuf::from(windir).join("Fonts"));
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        dirs.push(
            PathBuf::from(local_app_data)
                .join("Microsoft")
                .join("Windows")
                .join("Fonts"),
        );
    }
    dirs.push(PathBuf::from(r"C:\Windows\Fonts"));
    if let Ok(home) = std::env::var("HOME") {
        dirs.push(PathBuf::from(&home).join("Library").join("Fonts"));
        dirs.push(PathBuf::from(&home).join(".local").join("share").join("fonts"));
    }
    dirs.push(PathBuf::from("/System/Library/Fonts"));
    dirs.push(PathBuf::from("/System/Library/Fonts/Supplemental"));
    dirs.push(PathBuf::from("/Library/Fonts"));
    dirs.push(PathBuf::from("/usr/share/fonts"));
    dirs.push(PathBuf::from("/usr/local/share/fonts"));
    dirs
}

pub fn paint_rounded_gradient_mesh(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top_left: Color32,
    mid: Color32,
    bottom_right: Color32,
) {
    paint_rounded_gradient_with_sampler(
        painter,
        rect,
        radius,
        |pt| sample_tri_gradient(pt, rect, top_left, mid, bottom_right),
    );
}

fn paint_rounded_vertical_gradient_mesh(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    top: Color32,
    mid: Color32,
    bottom: Color32,
) {
    paint_rounded_gradient_with_sampler(painter, rect, radius, |pt| {
        let v = ((pt.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
        if v < 0.45 {
            lerp_srgb(top, mid, v / 0.45)
        } else {
            lerp_srgb(mid, bottom, (v - 0.45) / 0.55)
        }
    });
}

fn paint_rounded_gradient_with_sampler(
    painter: &Painter,
    rect: Rect,
    radius: f32,
    sampler: impl Fn(Pos2) -> Color32,
) {
    if !rect.is_finite() || rect.width() <= 0.5 || rect.height() <= 0.5 {
        return;
    }

    if rect.width() <= 2.5 || rect.height() <= 2.5 {
        let r = radius.clamp(0.0, (rect.width().min(rect.height()) * 0.5).max(0.0));
        painter.add(RectShape::filled(rect, r, sampler(rect.center())));
        return;
    }

    let min_half = rect.width().min(rect.height()) * 0.5;
    let outer_r = radius.clamp(0.0, min_half);
    let inset = (min_half * 0.36).clamp(0.5, (min_half - 0.5).max(0.5));
    let inner_rect = rect.shrink(inset);
    let inner_r = (outer_r - inset).max(0.0);

    let outer_pts = rounded_rect_perimeter(rect, outer_r, 7);
    let inner_pts = rounded_rect_perimeter(inner_rect, inner_r, 7);
    if outer_pts.is_empty() || outer_pts.len() != inner_pts.len() {
        return;
    }

    let mut mesh = Mesh::default();
    let count = outer_pts.len();

    for pt in &outer_pts {
        mesh.vertices.push(Vertex::untextured(*pt, sampler(*pt)));
    }
    for pt in &inner_pts {
        mesh.vertices.push(Vertex::untextured(*pt, sampler(*pt)));
    }
    let center = rect.center();
    let center_idx = (count * 2) as u32;
    mesh.vertices
        .push(Vertex::untextured(center, sampler(center)));

    for i in 0..count {
        let next = (i + 1) % count;
        let o0 = i as u32;
        let o1 = next as u32;
        let i0 = (count + i) as u32;
        let i1 = (count + next) as u32;

        mesh.indices.extend_from_slice(&[o0, o1, i1, o0, i1, i0]);
        mesh.indices.extend_from_slice(&[i0, i1, center_idx]);
    }

    painter.add(mesh);
}

fn rounded_rect_perimeter(rect: Rect, radius: f32, arc_segments: usize) -> Vec<Pos2> {
    let half_min = (rect.width().min(rect.height()) * 0.5).max(0.0);
    let r = radius.clamp(0.0, half_min);
    let segs = arc_segments.max(1);
    let corners = [
        (pos2(rect.right() - r, rect.bottom() - r), 0.0_f32),
        (pos2(rect.left() + r, rect.bottom() - r), FRAC_PI_2),
        (pos2(rect.left() + r, rect.top() + r), FRAC_PI_2 * 2.0),
        (pos2(rect.right() - r, rect.top() + r), FRAC_PI_2 * 3.0),
    ];

    let mut pts = Vec::with_capacity(4 * (segs + 1));
    for (center, start_angle) in corners {
        for s in 0..=segs {
            let angle = start_angle + FRAC_PI_2 * (s as f32 / segs as f32);
            pts.push(center + vec2(angle.cos() * r, angle.sin() * r));
        }
    }
    pts
}

fn sample_tri_gradient(
    pos: Pos2,
    rect: Rect,
    top_left: Color32,
    mid: Color32,
    bottom_right: Color32,
) -> Color32 {
    let u = ((pos.x - rect.left()) / rect.width().max(1.0)).clamp(0.0, 1.0);
    let v = ((pos.y - rect.top()) / rect.height().max(1.0)).clamp(0.0, 1.0);
    let t = (0.34 * u + 0.66 * v).clamp(0.0, 1.0);
    if t < 0.5 {
        lerp_srgb(top_left, mid, t * 2.0)
    } else {
        lerp_srgb(mid, bottom_right, (t - 0.5) * 2.0)
    }
}

pub fn lerp_srgb(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0.0, 1.0);
    let [ar, ag, ab, aa] = a.to_srgba_unmultiplied();
    let [br, bg, bb, ba] = b.to_srgba_unmultiplied();
    let mix = |x: u8, y: u8| -> u8 {
        ((f32::from(x) * (1.0 - t)) + (f32::from(y) * t))
            .round()
            .clamp(0.0, 255.0) as u8
    };
    Color32::from_rgba_unmultiplied(mix(ar, br), mix(ag, bg), mix(ab, bb), mix(aa, ba))
}

pub fn paint_soft_shadow(painter: &Painter, rect: Rect, radius: CornerRadius, shadow: Shadow) {
    if shadow.color.a() == 0 {
        return;
    }
    painter.add(shadow.as_shape(rect, radius));
}

pub fn paint_glass_surface(
    painter: &Painter,
    rect: Rect,
    radius: CornerRadius,
    theme: &ResolvedTheme,
) {
    let c = &theme.colors;
    let blur = theme.opacity.blur.clamp(0.0, 64.0);
    let radius_f = f32::from(radius.nw);

    let mist_outer = rect.expand(4.0);
    painter.add(
        RectShape::filled(
            mist_outer,
            radius_f + 4.0,
            c.glass_mid.gamma_multiply(0.14 * theme.opacity.glass_panel),
        )
        .with_blur_width(blur * 1.15),
    );
    painter.add(
        RectShape::filled(
            rect.expand(1.5),
            radius_f + 1.5,
            c.glass_highlight.gamma_multiply(0.12 * theme.opacity.glass_panel),
        )
        .with_blur_width(blur * 0.55),
    );

    paint_soft_shadow(painter, rect, radius, theme.shadows.floating);
    paint_soft_shadow(painter, rect, radius, theme.shadows.panel);

    let alpha_scale = theme.opacity.glass_panel.clamp(0.15, 1.0);
    paint_rounded_gradient_mesh(
        painter,
        rect,
        radius_f,
        c.glass_top.gamma_multiply(alpha_scale),
        c.glass_mid.gamma_multiply(alpha_scale),
        c.glass_bottom.gamma_multiply(alpha_scale),
    );

    let sheen_rect = Rect::from_min_max(
        pos2(rect.left() + 1.5, rect.top() + 1.5),
        pos2(rect.right() - 1.5, rect.top() + rect.height() * 0.42),
    );
    if sheen_rect.height() > 8.0 && sheen_rect.width() > 8.0 {
        let sheen_r = (radius_f - 1.5).max(0.0);
        paint_rounded_vertical_gradient_mesh(
            painter,
            sheen_rect,
            sheen_r,
            c.glass_highlight.gamma_multiply(0.30 * alpha_scale),
            c.glass_highlight.gamma_multiply(0.09 * alpha_scale),
            Color32::TRANSPARENT,
        );
    }

    painter.add(
        RectShape::new(
            rect,
            radius,
            Color32::TRANSPARENT,
            Stroke::new(2.4, c.glass_highlight.gamma_multiply(0.18)),
            StrokeKind::Outside,
        )
        .with_blur_width((blur * 0.28).clamp(2.0, 12.0)),
    );

    let inner_r = radius_f.saturating_sub_floor(1.0);
    painter.add(RectShape::new(
        rect.shrink(1.0),
        CornerRadius::same(inner_r),
        Color32::TRANSPARENT,
        Stroke::new(1.0, c.glass_highlight.gamma_multiply(0.32)),
        StrokeKind::Inside,
    ));

    painter.add(RectShape::new(
        rect,
        radius,
        Color32::TRANSPARENT,
        Stroke::new(1.15, c.glass_border),
        StrokeKind::Inside,
    ));
}

trait SaturatingFloorU8 {
    fn saturating_sub_floor(self, delta: f32) -> u8;
}

impl SaturatingFloorU8 for f32 {
    fn saturating_sub_floor(self, delta: f32) -> u8 {
        (self - delta).round().clamp(0.0, 255.0) as u8
    }
}

pub fn paint_corner_brackets(
    painter: &Painter,
    rect: Rect,
    arm_len: f32,
    stroke_width: f32,
    color: Color32,
) {
    let arm = arm_len.min(rect.width() * 0.35).min(rect.height() * 0.45);
    let stroke = Stroke::new(stroke_width, color);
    let l = rect.left();
    let r = rect.right();
    let t = rect.top();
    let b = rect.bottom();

    painter.line_segment([pos2(l, t + arm), pos2(l, t)], stroke);
    painter.line_segment([pos2(l, t), pos2(l + arm, t)], stroke);

    painter.line_segment([pos2(r - arm, t), pos2(r, t)], stroke);
    painter.line_segment([pos2(r, t), pos2(r, t + arm)], stroke);

    painter.line_segment([pos2(l, b - arm), pos2(l, b)], stroke);
    painter.line_segment([pos2(l, b), pos2(l + arm, b)], stroke);

    painter.line_segment([pos2(r - arm, b), pos2(r, b)], stroke);
    painter.line_segment([pos2(r, b), pos2(r, b - arm)], stroke);
}

pub fn paint_keycap_badge_at(
    painter: &Painter,
    right_center: Pos2,
    label: &str,
    theme: &ResolvedTheme,
) -> Rect {
    let has_cmd = label.contains('⌘');
    let key_text = label.replace('⌘', "").trim().to_owned();
    let font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let galley = painter.layout_no_wrap(key_text.clone(), font, theme.colors.keycap_text);

    let pad_x = 7.0;
    let glyph_w = if has_cmd { 11.0 } else { 0.0 };
    let gap = if has_cmd && !key_text.is_empty() { 4.0 } else { 0.0 };
    let width = (pad_x * 2.0 + glyph_w + gap + galley.size().x).max(24.0);
    let height = 22.0;

    let rect = Rect::from_min_size(
        pos2(right_center.x - width, right_center.y - height * 0.5),
        Vec2::new(width, height),
    );

    painter.add(RectShape::new(
        rect,
        theme.radii.keycap,
        theme.colors.keycap_bg,
        Stroke::new(1.0, theme.colors.keycap_border),
        StrokeKind::Inside,
    ));

    let mut cursor_x = rect.left() + pad_x;
    if has_cmd {
        let icon_rect = Rect::from_center_size(
            pos2(cursor_x + glyph_w * 0.5, rect.center().y),
            Vec2::splat(11.0),
        );
        paint_icon(
            painter,
            icon_rect,
            IconKind::CommandGlyph,
            theme.colors.keycap_text,
            1.15,
        );
        cursor_x += glyph_w + gap;
    }

    if !key_text.is_empty() {
        let text_pos = pos2(cursor_x, rect.center().y - galley.size().y * 0.5);
        painter.galley(text_pos, galley, theme.colors.keycap_text);
    }

    rect
}

pub fn paint_keycap_badge(ui: &mut Ui, label: &str, theme: &ResolvedTheme) -> Rect {
    let has_cmd = label.contains('⌘');
    let key_text = label.replace('⌘', "").trim().to_owned();
    let font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let galley = ui
        .painter()
        .layout_no_wrap(key_text, font, theme.colors.keycap_text);
    let width = (14.0 + if has_cmd { 15.0 } else { 0.0 } + galley.size().x).max(24.0);
    let (rect, _) = ui.allocate_exact_size(Vec2::new(width, 22.0), Sense::hover());
    paint_keycap_badge_at(ui.painter(), rect.right_center(), label, theme)
}

pub fn paint_pill_button(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    icon: Option<IconKind>,
    primary_translucent: bool,
    theme: &ResolvedTheme,
) -> Response {
    paint_pill_button_width(ui, id_salt, label, icon, primary_translucent, None, theme)
}

pub fn paint_pill_button_width(
    ui: &mut Ui,
    id_salt: &str,
    label: &str,
    icon: Option<IconKind>,
    primary_translucent: bool,
    fixed_width: Option<f32>,
    theme: &ResolvedTheme,
) -> Response {
    let c = &theme.colors;
    let font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    let text_color = if primary_translucent {
        c.glass_text
    } else {
        c.table_text
    };
    let galley = ui
        .painter()
        .layout_no_wrap(label.to_owned(), font, text_color);

    let icon_space = if icon.is_some() { 18.0 } else { 0.0 };
    let desired_w = match fixed_width {
        Some(w) => w.max(64.0),
        None => (galley.size().x + 26.0 + icon_space)
            .max(82.0)
            .min(ui.available_width().max(64.0)),
    };
    let desired_h = (32.0 * theme.spacing.multiplier).clamp(28.0, 38.0);

    let id = ui.make_persistent_id(id_salt);
    let (_, rect) = ui.allocate_space(Vec2::new(desired_w, desired_h));
    let response = ui.interact(rect, id, Sense::click());

    let base_fill = if primary_translucent {
        c.glass_highlight.gamma_multiply(0.38)
    } else {
        c.input_well_bg
    };
    let fill = if response.is_pointer_button_down_on() {
        c.glass_highlight.gamma_multiply(0.62)
    } else if response.hovered() {
        c.glass_highlight.gamma_multiply(0.52)
    } else {
        base_fill
    };
    let border_col = if response.hovered() {
        c.glass_border
    } else if primary_translucent {
        c.glass_border.gamma_multiply(0.72)
    } else {
        c.border_subtle
    };

    let painter = ui.painter();
    painter.add(RectShape::new(
        rect,
        theme.radii.pill,
        fill,
        Stroke::new(1.0, border_col),
        StrokeKind::Inside,
    ));

    let clipped = painter.with_clip_rect(rect.shrink2(Vec2::new(8.0, 0.0)));
    let max_inner = (rect.width() - 16.0).max(16.0);
    let content_w = (icon_space + galley.size().x).min(max_inner);
    let mut x = rect.center().x - content_w * 0.5;
    if let Some(kind) = icon {
        let icon_rect = Rect::from_center_size(pos2(x + 6.0, rect.center().y), Vec2::splat(13.0));
        paint_icon(&clipped, icon_rect, kind, text_color, 1.45);
        x += icon_space;
    }
    clipped.galley(
        pos2(x, rect.center().y - galley.size().y * 0.5),
        galley,
        text_color,
    );

    response
}

pub fn paint_neumorphic_icon_button(
    ui: &mut Ui,
    id_salt: &str,
    size: Vec2,
    icon: IconKind,
    active: bool,
    extruded: bool,
    theme: &ResolvedTheme,
) -> Response {
    let id = ui.make_persistent_id(id_salt);
    let (_, rect) = ui.allocate_space(size);
    let response = ui.interact(rect, id, Sense::click());
    let painter = ui.painter();
    let c = &theme.colors;
    let half = size.x.min(size.y) * 0.5;
    let radius_f = if extruded {
        half.min(f32::from(theme.radii.button.nw))
    } else {
        half
    };
    let radius = CornerRadius::same(radius_f.round().clamp(0.0, 255.0) as u8);

    if active && extruded {
        paint_soft_shadow(painter, rect, radius, theme.shadows.card);
        paint_rounded_gradient_mesh(
            painter,
            rect,
            radius_f,
            c.rail_active_top,
            lerp_srgb(c.rail_active_top, c.rail_active_bottom, 0.5),
            c.rail_active_bottom,
        );
        let bevel_r = radius_f.saturating_sub_floor(1.0);
        painter.add(RectShape::new(
            rect.shrink(1.0),
            CornerRadius::same(bevel_r),
            Color32::TRANSPARENT,
            Stroke::new(1.0, c.glass_highlight.gamma_multiply(0.24)),
            StrokeKind::Inside,
        ));
        painter.add(RectShape::new(
            rect,
            radius,
            Color32::TRANSPARENT,
            Stroke::new(1.0, c.border_strong),
            StrokeKind::Inside,
        ));
    } else if active && !extruded {
        painter.add(RectShape::new(
            rect,
            radius,
            c.glass_highlight.gamma_multiply(0.42),
            Stroke::new(1.0, c.glass_border),
            StrokeKind::Inside,
        ));
    } else if response.hovered() {
        let hover_fill = if extruded {
            c.sidebar_item_hover_bg
        } else {
            c.glass_highlight.gamma_multiply(0.28)
        };
        painter.add(RectShape::new(
            rect,
            radius,
            hover_fill,
            Stroke::new(1.0, c.border_subtle),
            StrokeKind::Inside,
        ));
    } else if !extruded {
        painter.add(RectShape::new(
            rect,
            radius,
            c.glass_highlight.gamma_multiply(0.18),
            Stroke::new(1.0, c.glass_border.gamma_multiply(0.55)),
            StrokeKind::Inside,
        ));
    }

    let icon_color = if active || response.hovered() {
        c.sidebar_text
    } else if extruded {
        c.sidebar_text_muted
    } else {
        c.glass_text
    };
    let icon_rect = Rect::from_center_size(rect.center(), Vec2::splat(size.x.min(size.y) * 0.46));
    paint_icon(painter, icon_rect, icon, icon_color, 1.55);

    response
}

pub fn paint_checkbox(
    painter: &Painter,
    rect: Rect,
    state: SelectAllState,
    theme: &ResolvedTheme,
) {
    let c = &theme.colors;
    let r = theme.radii.checkbox;
    match state {
        SelectAllState::Unchecked => {
            painter.add(RectShape::new(
                rect,
                r,
                c.checkbox_unchecked_bg,
                Stroke::new(1.0, c.checkbox_unchecked_border),
                StrokeKind::Inside,
            ));
        }
        SelectAllState::Indeterminate => {
            painter.add(RectShape::filled(rect, r, c.checkbox_checked_bg));
            let icon_rect = rect.shrink(rect.width() * 0.20);
            paint_icon(painter, icon_rect, IconKind::Minus, c.checkbox_checked_fg, 1.8);
        }
        SelectAllState::Checked => {
            painter.add(RectShape::filled(rect, r, c.checkbox_checked_bg));
            let icon_rect = rect.shrink(rect.width() * 0.16);
            paint_icon(painter, icon_rect, IconKind::Check, c.checkbox_checked_fg, 1.8);
        }
    }
}

pub fn paint_sort_chevron(painter: &Painter, center: Pos2, ascending: bool, color: Color32) {
    let stroke = Stroke::new(1.5, color);
    let dx = 3.5;
    let dy = 2.0;
    if ascending {
        painter.line_segment([pos2(center.x - dx, center.y + dy), pos2(center.x, center.y - dy)], stroke);
        painter.line_segment([pos2(center.x, center.y - dy), pos2(center.x + dx, center.y + dy)], stroke);
    } else {
        painter.line_segment([pos2(center.x - dx, center.y - dy), pos2(center.x, center.y + dy)], stroke);
        painter.line_segment([pos2(center.x, center.y + dy), pos2(center.x + dx, center.y - dy)], stroke);
    }
}

pub fn paint_centered_muted_badge(
    painter: &Painter,
    rect: Rect,
    text: &str,
    bg: Color32,
    fg: Color32,
    theme: &ResolvedTheme,
) {
    painter.add(RectShape::filled(rect, theme.radii.pill, bg));
    let font = FontId::new(theme.typography.small_size, FontFamily::Proportional);
    painter.text(rect.center(), Align2::CENTER_CENTER, text, font, fg);
}
