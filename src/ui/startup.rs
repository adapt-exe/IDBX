use std::f32::consts::TAU;
use std::time::{Duration, Instant};

use egui::epaint::{Mesh, PathShape, RectShape, Vertex};
use egui::{
    Align2, Color32, CornerRadius, CursorIcon, FontFamily, FontId, Key, Modifiers, Painter, Pos2,
    Rect, Sense, Stroke, Ui, Vec2, pos2,
};

use crate::theme::ResolvedTheme;
use crate::ui::icons::{IconKind, paint_icon};
use crate::ui::theme_bridge::paint_rounded_gradient_mesh;

const DEFAULT_LOADING_MS: u64 = 3200;
const DEFAULT_FADE_IN_MS: u64 = 750;

pub fn loading_layout_metrics(full_rect: Rect) -> (f32, f32, f32) {
    let track_w = (full_rect.width() * 0.34).clamp(220.0, 400.0);
    let center = full_rect.center();
    let left_x = center.x - track_w * 0.5;
    let right_x = center.x + track_w * 0.5;
    let line_y = center.y + 10.0;
    (left_x, right_x, line_y)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StartupPhase {
    Loading,
    Ready,
}

#[derive(Debug, Clone)]
pub struct StartupState {
    phase: StartupPhase,
    phase_started_at: Instant,
    min_loading_duration: Duration,
    fade_in_duration: Duration,
    painted_before_ready: bool,
}

impl Default for StartupState {
    fn default() -> Self {
        Self::new()
    }
}

impl StartupState {
    pub fn new() -> Self {
        Self {
            phase: StartupPhase::Loading,
            phase_started_at: Instant::now(),
            min_loading_duration: Duration::from_millis(DEFAULT_LOADING_MS),
            fade_in_duration: Duration::from_millis(DEFAULT_FADE_IN_MS),
            painted_before_ready: false,
        }
    }

    pub fn ready() -> Self {
        Self {
            phase: StartupPhase::Ready,
            phase_started_at: Instant::now(),
            min_loading_duration: Duration::from_millis(DEFAULT_LOADING_MS),
            fade_in_duration: Duration::from_millis(DEFAULT_FADE_IN_MS),
            painted_before_ready: false,
        }
    }

    pub fn with_duration(loading: Duration) -> Self {
        let default_fade = Duration::from_millis(DEFAULT_FADE_IN_MS);
        let fade_in = if loading.is_zero() {
            Duration::ZERO
        } else {
            default_fade.min(loading)
        };
        Self::with_fade_duration(loading, fade_in)
    }

    pub fn with_fade_duration(loading: Duration, fade_in: Duration) -> Self {
        Self {
            phase: StartupPhase::Loading,
            phase_started_at: Instant::now(),
            min_loading_duration: loading,
            fade_in_duration: fade_in,
            painted_before_ready: false,
        }
    }

    pub fn phase(&self) -> StartupPhase {
        self.phase
    }

    pub fn started_at(&self) -> Instant {
        self.phase_started_at
    }

    pub fn is_ready(&self) -> bool {
        self.phase == StartupPhase::Ready
    }

    pub fn advance(&mut self) {
        self.phase = StartupPhase::Ready;
    }

    pub fn skip_to_ready(&mut self) {
        self.phase = StartupPhase::Ready;
    }

    pub(crate) fn take_painted_before_ready(&mut self) -> bool {
        std::mem::take(&mut self.painted_before_ready)
    }

    pub fn tick(&mut self, now: Instant) -> bool {
        let elapsed = now.saturating_duration_since(self.phase_started_at);
        match self.phase {
            StartupPhase::Loading if elapsed >= self.min_loading_duration => {
                self.phase = StartupPhase::Ready;
                self.phase_started_at = now;
                true
            }
            _ => false,
        }
    }

    pub fn progress(&self, now: Instant) -> f32 {
        self.loading_progress(now)
    }

    pub fn loading_progress(&self, now: Instant) -> f32 {
        match self.phase {
            StartupPhase::Loading => {
                let loading_secs = self.min_loading_duration.as_secs_f32().max(0.001);
                let elapsed = now
                    .saturating_duration_since(self.phase_started_at)
                    .as_secs_f32();
                (elapsed / loading_secs).clamp(0.0, 1.0)
            }
            StartupPhase::Ready => 1.0,
        }
    }

    pub fn fade_in_alpha(&self, now: Instant) -> f32 {
        match self.phase {
            StartupPhase::Loading => {
                if self.fade_in_duration.is_zero() {
                    return 1.0;
                }
                let fade_secs = self.fade_in_duration.as_secs_f32().max(0.001);
                let elapsed = now
                    .saturating_duration_since(self.phase_started_at)
                    .as_secs_f32();
                let t = (elapsed / fade_secs).clamp(0.0, 1.0);
                1.0 - (1.0 - t).powi(3)
            }
            StartupPhase::Ready => 1.0,
        }
    }
}

pub fn show(ui: &mut Ui, state: &mut StartupState, theme: &ResolvedTheme) {
    show_at(ui, state, theme, Instant::now());
}

pub fn show_at(ui: &mut Ui, state: &mut StartupState, _theme: &ResolvedTheme, now: Instant) {
    state.painted_before_ready = false;
    if state.is_ready() {
        return;
    }

    state.tick(now);

    let skipped = ui.ctx().input_mut(|i| {
        let esc = i.consume_key(Modifiers::NONE, Key::Escape);
        let enter = i.consume_key(Modifiers::NONE, Key::Enter);
        let space = i.consume_key(Modifiers::NONE, Key::Space);
        if space {
            i.events
                .retain(|ev| !matches!(ev, egui::Event::Text(text) if text == " "));
        }
        esc || enter || space
    });
    if skipped {
        state.skip_to_ready();
        return;
    }

    if state.is_ready() {
        return;
    }

    ui.ctx().request_repaint_after(Duration::from_millis(16));

    let full_rect = ui.max_rect();
    if full_rect.width() <= 2.0 || full_rect.height() <= 2.0 {
        return;
    }

    let fade = state.fade_in_alpha(now);
    paint_atmospheric_backdrop(ui.painter(), full_rect, fade);

    if state.phase() == StartupPhase::Loading {
        paint_loading(ui, full_rect, state, now, fade);
    }
}

fn paint_atmospheric_backdrop(painter: &Painter, full_rect: Rect, fade: f32) {
    let halo_scale = 0.25 + 0.75 * fade.clamp(0.0, 1.0);
    paint_rounded_gradient_mesh(
        painter,
        full_rect,
        0.0,
        Color32::from_rgb(0x05, 0x06, 0x08),
        Color32::from_rgb(0x14, 0x16, 0x1B),
        Color32::from_rgb(0x22, 0x25, 0x2D),
    );

    let bg = painter.with_clip_rect(full_rect);
    paint_rounded_gradient_mesh(
        &bg,
        full_rect,
        0.0,
        Color32::from_rgba_unmultiplied(0x05, 0x06, 0x08, 36).gamma_multiply(halo_scale),
        Color32::from_rgba_unmultiplied(0x28, 0x2C, 0x36, 46).gamma_multiply(halo_scale),
        Color32::from_rgba_unmultiplied(0x0C, 0x0E, 0x12, 32).gamma_multiply(halo_scale),
    );

    let w = full_rect.width();
    let h = full_rect.height();

    paint_blurred_bloom(
        &bg,
        pos2(full_rect.left() + w * 0.30, full_rect.top() + h * 0.38),
        Vec2::new(w * 0.42, h * 0.30),
        96.0,
        Color32::from_rgba_unmultiplied(0x2A, 0x2E, 0x38, 28).gamma_multiply(halo_scale),
    );
    paint_blurred_bloom(
        &bg,
        pos2(full_rect.left() + w * 0.66, full_rect.top() + h * 0.56),
        Vec2::new(w * 0.46, h * 0.32),
        112.0,
        Color32::from_rgba_unmultiplied(0x3E, 0x43, 0x50, 24).gamma_multiply(halo_scale),
    );

    paint_radial_mesh_halo(
        &bg,
        pos2(full_rect.left() + w * 0.24, full_rect.top() + h * 0.34),
        w * 0.42,
        h * 0.45,
        Color32::from_rgba_unmultiplied(0x28, 0x2C, 0x36, 62).gamma_multiply(halo_scale),
        Color32::from_rgba_unmultiplied(0x18, 0x1A, 0x20, 24).gamma_multiply(halo_scale),
    );
    paint_radial_mesh_halo(
        &bg,
        pos2(full_rect.left() + w * 0.66, full_rect.top() + h * 0.48),
        w * 0.46,
        h * 0.48,
        Color32::from_rgba_unmultiplied(0x3A, 0x3E, 0x49, 58).gamma_multiply(halo_scale),
        Color32::from_rgba_unmultiplied(0x22, 0x25, 0x2D, 22).gamma_multiply(halo_scale),
    );
    paint_radial_mesh_halo(
        &bg,
        pos2(full_rect.center().x, full_rect.center().y - 14.0),
        w * 0.36,
        h * 0.26,
        Color32::from_rgba_unmultiplied(0x4C, 0x52, 0x60, 34).gamma_multiply(halo_scale),
        Color32::from_rgba_unmultiplied(0x25, 0x28, 0x31, 14).gamma_multiply(halo_scale),
    );
}

fn paint_blurred_bloom(
    painter: &Painter,
    center: Pos2,
    size: Vec2,
    blur_width: f32,
    color: Color32,
) {
    let rect = Rect::from_center_size(center, size);
    let radius_u8 = (size.x.min(size.y) * 0.5).round().clamp(1.0, 255.0) as u8;
    painter.add(
        RectShape::filled(rect, CornerRadius::same(radius_u8), color).with_blur_width(blur_width),
    );
}

fn paint_radial_mesh_halo(
    painter: &Painter,
    center: Pos2,
    radius_x: f32,
    radius_y: f32,
    inner: Color32,
    mid: Color32,
) {
    if radius_x <= 1.0 || radius_y <= 1.0 {
        return;
    }

    let segments = 40usize;
    let mut mesh = Mesh::default();
    mesh.vertices.push(Vertex::untextured(center, inner));
    let outer_transparent = Color32::from_rgba_unmultiplied(mid.r(), mid.g(), mid.b(), 0);

    for (scale, color) in [(0.48_f32, mid), (1.0_f32, outer_transparent)] {
        for idx in 0..segments {
            let angle = (idx as f32) * (TAU / segments as f32);
            let pt = pos2(
                center.x + angle.cos() * radius_x * scale,
                center.y + angle.sin() * radius_y * scale,
            );
            mesh.vertices.push(Vertex::untextured(pt, color));
        }
    }

    let mid_start = 1u32;
    let outer_start = 1u32 + segments as u32;
    for idx in 0..segments {
        let next = (idx + 1) % segments;
        let m0 = mid_start + idx as u32;
        let m1 = mid_start + next as u32;
        let o0 = outer_start + idx as u32;
        let o1 = outer_start + next as u32;

        mesh.indices.extend_from_slice(&[0, m0, m1]);
        mesh.indices.extend_from_slice(&[m0, o0, o1, m0, o1, m1]);
    }

    painter.add(mesh);
}

fn paint_loading(
    ui: &mut Ui,
    full_rect: Rect,
    state: &mut StartupState,
    now: Instant,
    fade: f32,
) {
    let painter = ui.painter().with_clip_rect(full_rect);
    let (left_x, right_x, base_line_y) = loading_layout_metrics(full_rect);
    let fade_clamped = fade.clamp(0.0, 1.0);
    let line_y = base_line_y + (1.0 - fade_clamped) * 6.0;
    let progress = state.loading_progress(now).clamp(0.0, 1.0);
    let tip_x = left_x + (right_x - left_x) * progress;

    let (tip_top_x, stem_top_y) =
        paint_loading_track(&painter, left_x, right_x, line_y, tip_x, fade_clamped);
    paint_loading_countdown(
        &painter,
        full_rect,
        left_x,
        right_x,
        tip_top_x,
        stem_top_y,
        progress,
        fade_clamped,
    );
    paint_cancel_action(ui, &painter, left_x, line_y + 18.0, fade_clamped, state);
}

fn paint_loading_track(
    painter: &Painter,
    left_x: f32,
    right_x: f32,
    line_y: f32,
    tip_x: f32,
    fade: f32,
) -> (f32, f32) {
    let off_white = Color32::from_rgb(0xF0, 0xF2, 0xF6).gamma_multiply(fade);
    let crisp_white = Color32::from_rgb(0xF4, 0xF6, 0xFA).gamma_multiply(fade);
    let muted_track = off_white.gamma_multiply(0.26);
    let slash_half = 4.5;

    painter.line_segment(
        [
            pos2(left_x - slash_half, line_y + slash_half),
            pos2(left_x + slash_half, line_y - slash_half),
        ],
        Stroke::new(1.2, off_white),
    );
    painter.line_segment(
        [
            pos2(right_x - slash_half, line_y + slash_half),
            pos2(right_x + slash_half, line_y - slash_half),
        ],
        Stroke::new(1.0, muted_track),
    );

    if tip_x < right_x {
        painter.line_segment(
            [pos2(tip_x, line_y), pos2(right_x, line_y)],
            Stroke::new(1.0, muted_track),
        );
    }
    if tip_x > left_x {
        painter.line_segment(
            [pos2(left_x, line_y), pos2(tip_x, line_y)],
            Stroke::new(1.4, crisp_white),
        );
    }

    let tip_top = pos2(tip_x + slash_half, line_y - slash_half);
    let tip_bot = pos2(tip_x - slash_half, line_y + slash_half);
    let stem_top_y = tip_top.y - 11.0;
    painter.add(PathShape::line(
        vec![tip_bot, tip_top, pos2(tip_top.x, stem_top_y)],
        Stroke::new(1.35, crisp_white),
    ));

    (tip_top.x, stem_top_y)
}

#[allow(clippy::too_many_arguments)]
fn paint_loading_countdown(
    painter: &Painter,
    full_rect: Rect,
    left_x: f32,
    right_x: f32,
    tip_top_x: f32,
    stem_top_y: f32,
    progress: f32,
    fade: f32,
) {
    let crisp_white = Color32::from_rgb(0xF4, 0xF6, 0xFA).gamma_multiply(fade);
    let remaining_color = crisp_white.gamma_multiply(0.80);
    let remaining = ((1.0 - progress) * 100.0).round().clamp(0.0, 100.0) as u32;

    let rem_galley = painter.layout_no_wrap(
        "REMAINING".to_owned(),
        FontId::new(8.5, FontFamily::Proportional),
        remaining_color,
    );
    let pct_galley = painter.layout_no_wrap(
        format!("{remaining}%"),
        FontId::new(20.0, FontFamily::Proportional),
        crisp_white,
    );

    let half_block_w = pct_galley.size().x.max(rem_galley.size().x) * 0.5;
    let edge_inset = 28.0_f32.max(half_block_w);
    let min_label_x = left_x + edge_inset;
    let max_label_x = (right_x - edge_inset).max(min_label_x);
    let track_clamped_x = tip_top_x.clamp(min_label_x, max_label_x);
    let screen_min_x = full_rect.left() + half_block_w + 4.0;
    let screen_max_x = (full_rect.right() - half_block_w - 4.0).max(screen_min_x);
    let label_x = track_clamped_x.clamp(screen_min_x, screen_max_x);

    let rem_y = stem_top_y - 4.0 - rem_galley.size().y;
    let pct_y = rem_y - 1.5 - pct_galley.size().y;

    painter.galley(
        pos2(label_x - pct_galley.size().x * 0.5, pct_y),
        pct_galley,
        crisp_white,
    );
    painter.galley(
        pos2(label_x - rem_galley.size().x * 0.5, rem_y),
        rem_galley,
        remaining_color,
    );
}

fn paint_cancel_action(
    ui: &mut Ui,
    painter: &Painter,
    left_x: f32,
    cancel_y: f32,
    fade: f32,
    state: &mut StartupState,
) {
    let cancel_font = FontId::new(9.0, FontFamily::Proportional);
    let probe = painter.layout_no_wrap(
        "CANCEL".to_owned(),
        cancel_font.clone(),
        Color32::PLACEHOLDER,
    );
    let hit_rect = Rect::from_min_max(
        pos2(left_x - 6.0, cancel_y - 10.0),
        pos2(left_x + 12.5 + probe.size().x + 8.0, cancel_y + 10.0),
    );
    let resp = ui
        .interact(
            hit_rect,
            ui.make_persistent_id("startup_cancel_btn"),
            Sense::click(),
        )
        .on_hover_cursor(CursorIcon::PointingHand);

    let color = if resp.hovered() || resp.is_pointer_button_down_on() {
        Color32::from_rgb(0xF4, 0xF6, 0xFA).gamma_multiply(fade)
    } else {
        Color32::from_rgb(0xF0, 0xF2, 0xF6).gamma_multiply(0.58 * fade)
    };

    let x_rect = Rect::from_center_size(pos2(left_x + 3.0, cancel_y), Vec2::splat(9.5));
    paint_icon(painter, x_rect, IconKind::Close, color, 1.1);
    painter.text(
        pos2(left_x + 12.5, cancel_y),
        Align2::LEFT_CENTER,
        "CANCEL",
        cancel_font,
        color,
    );

    if resp.clicked() {
        state.skip_to_ready();
        state.painted_before_ready = true;
        ui.ctx().request_repaint();
    }
}
