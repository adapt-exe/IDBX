use std::f32::consts::TAU;

use egui::epaint::PathShape;
use egui::{Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, Vec2, pos2, vec2};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum IconKind {
    Search,
    SidebarToggle,
    Plus,
    TableGrid,
    Layers,
    Bookmark,
    Clock,
    Chart,
    Inbox,
    SwapSql,
    Settings,
    Close,
    Refresh,
    FilterClear,
    Density,
    Check,
    Minus,
    CommandGlyph,
    Trash,
    Upload,
    Download,
    Database,
}

pub fn paint_brand_wordmark(painter: &Painter, rect: Rect, brand_name: &str, color: Color32) {
    if brand_name.trim().eq_ignore_ascii_case("IDBX") {
        paint_idbx_geometric_wordmark(painter, rect, color);
        return;
    }

    let font = FontId::proportional((rect.height() * 0.72).clamp(11.0, 20.0));
    painter.text(
        rect.left_center(),
        Align2::LEFT_CENTER,
        brand_name.to_ascii_uppercase(),
        font,
        color,
    );
}

fn paint_idbx_geometric_wordmark(painter: &Painter, rect: Rect, color: Color32) {
    let h = rect.height().clamp(12.0, 20.0);
    let y0 = rect.center().y - h * 0.5;
    let y1 = y0 + h;
    let ym = (y0 + y1) * 0.5;
    let stroke = Stroke::new((h * 0.125).clamp(1.6, 2.3), color);
    let x0 = rect.left() + 2.0;

    let i_w = h * 0.30;
    painter.line_segment([pos2(x0, y0), pos2(x0 + i_w, y0)], stroke);
    painter.line_segment([pos2(x0 + i_w * 0.5, y0), pos2(x0 + i_w * 0.5, y1)], stroke);
    painter.line_segment([pos2(x0, y1), pos2(x0 + i_w, y1)], stroke);

    let dx = x0 + i_w + h * 0.42;
    let d_w = h * 0.72;
    let cham = h * 0.24;
    let d_pts = vec![
        pos2(dx, y0),
        pos2(dx + d_w - cham, y0),
        pos2(dx + d_w, y0 + cham),
        pos2(dx + d_w, y1 - cham),
        pos2(dx + d_w - cham, y1),
        pos2(dx, y1),
        pos2(dx, y0),
    ];
    painter.add(PathShape::line(d_pts, stroke));

    let bx = dx + d_w + h * 0.38;
    let b_w = h * 0.68;
    let b_cham = h * 0.19;
    let b_pts = vec![
        pos2(bx, y0),
        pos2(bx + b_w - b_cham, y0),
        pos2(bx + b_w, y0 + b_cham),
        pos2(bx + b_w, ym - b_cham * 0.65),
        pos2(bx + b_w - b_cham, ym),
        pos2(bx + b_w, ym + b_cham * 0.65),
        pos2(bx + b_w, y1 - b_cham),
        pos2(bx + b_w - b_cham, y1),
        pos2(bx, y1),
        pos2(bx, y0),
    ];
    painter.add(PathShape::line(b_pts, stroke));
    painter.line_segment([pos2(bx, ym), pos2(bx + b_w - b_cham, ym)], stroke);

    let xx = bx + b_w + h * 0.38;
    let x_w = h * 0.70;
    painter.line_segment([pos2(xx, y0), pos2(xx + x_w, y1)], stroke);
    painter.line_segment([pos2(xx + x_w, y0), pos2(xx, y1)], stroke);
}

pub fn paint_hex_cluster_logo(painter: &Painter, rect: Rect, color: Color32) {
    let center = rect.center();
    let radius = rect.width().min(rect.height()) * 0.46;
    let orbit = radius * 0.56;
    let hex_r = radius * 0.30;
    let stroke = Stroke::new(1.35, color);

    paint_hexagon(painter, center, hex_r * 0.75, stroke);
    for idx in 0..6 {
        let angle = (idx as f32) * (TAU / 6.0) - TAU / 12.0;
        let hex_center = center + vec2(angle.cos() * orbit, angle.sin() * orbit);
        paint_hexagon(painter, hex_center, hex_r, stroke);
    }
}

fn paint_hexagon(painter: &Painter, center: Pos2, radius: f32, stroke: Stroke) {
    let mut pts = Vec::with_capacity(7);
    for idx in 0..=6 {
        let angle = (idx as f32) * (TAU / 6.0);
        pts.push(center + vec2(angle.cos() * radius, angle.sin() * radius));
    }
    painter.add(PathShape::line(pts, stroke));
}

pub fn paint_icon(
    painter: &Painter,
    rect: Rect,
    kind: IconKind,
    color: Color32,
    stroke_width: f32,
) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let stroke = Stroke::new(stroke_width, color);

    match kind {
        IconKind::Search => paint_search(painter, c, s, stroke),
        IconKind::SidebarToggle => paint_sidebar_toggle(painter, c, s, stroke),
        IconKind::Plus => paint_plus(painter, c, s, stroke),
        IconKind::TableGrid => paint_table_grid(painter, c, s, stroke),
        IconKind::Layers => paint_layers(painter, c, s, stroke),
        IconKind::Bookmark => paint_bookmark(painter, c, s, stroke),
        IconKind::Clock => paint_clock(painter, c, s, stroke),
        IconKind::Chart => paint_chart(painter, c, s, stroke),
        IconKind::Inbox => paint_inbox(painter, c, s, stroke),
        IconKind::SwapSql => paint_swap_sql(painter, c, s, stroke),
        IconKind::Settings => paint_settings(painter, c, s, stroke),
        IconKind::Close => paint_close(painter, c, s, stroke),
        IconKind::Refresh => paint_refresh(painter, c, s, stroke),
        IconKind::FilterClear => paint_filter_clear(painter, c, s, stroke),
        IconKind::Density => paint_density(painter, c, s, stroke),
        IconKind::Check => paint_check(painter, c, s, stroke),
        IconKind::Minus => paint_minus(painter, c, s, stroke),
        IconKind::CommandGlyph => paint_command_glyph(painter, c, s, stroke),
        IconKind::Trash => paint_trash(painter, c, s, stroke),
        IconKind::Upload => paint_upload(painter, c, s, stroke),
        IconKind::Download => paint_download(painter, c, s, stroke),
        IconKind::Database => paint_database(painter, c, s, stroke),
    }
}

fn paint_search(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let lens_center = c + vec2(-0.08 * s, -0.08 * s);
    let r = 0.27 * s;
    painter.circle_stroke(lens_center, r, stroke);
    let dir = vec2(0.707, 0.707);
    painter.line_segment(
        [lens_center + dir * r, lens_center + dir * (r + 0.25 * s)],
        stroke,
    );
}

fn paint_sidebar_toggle(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let box_rect = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.66));
    painter.rect_stroke(box_rect, 3.0, stroke, egui::StrokeKind::Inside);
    let split_x = box_rect.left() + box_rect.width() * 0.34;
    painter.line_segment(
        [
            pos2(split_x, box_rect.top()),
            pos2(split_x, box_rect.bottom()),
        ],
        stroke,
    );
}

fn paint_plus(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let r = s * 0.32;
    painter.line_segment([pos2(c.x - r, c.y), pos2(c.x + r, c.y)], stroke);
    painter.line_segment([pos2(c.x, c.y - r), pos2(c.x, c.y + r)], stroke);
}

fn paint_table_grid(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let box_rect = Rect::from_center_size(c, Vec2::new(s * 0.76, s * 0.70));
    painter.rect_stroke(box_rect, 2.5, stroke, egui::StrokeKind::Inside);
    let header_y = box_rect.top() + box_rect.height() * 0.32;
    painter.line_segment(
        [
            pos2(box_rect.left(), header_y),
            pos2(box_rect.right(), header_y),
        ],
        stroke,
    );
    let col_x = box_rect.left() + box_rect.width() * 0.42;
    painter.line_segment(
        [pos2(col_x, header_y), pos2(col_x, box_rect.bottom())],
        stroke,
    );
}

fn paint_layers(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let w = s * 0.36;
    let h = s * 0.14;
    let top_diamond = vec![
        pos2(c.x, c.y - s * 0.30),
        pos2(c.x + w, c.y - s * 0.14),
        pos2(c.x, c.y + s * 0.02),
        pos2(c.x - w, c.y - s * 0.14),
        pos2(c.x, c.y - s * 0.30),
    ];
    painter.add(PathShape::line(top_diamond, stroke));
    for offset in [0.16 * s, 0.32 * s] {
        let chevron = vec![
            pos2(c.x - w, c.y - s * 0.14 + offset),
            pos2(c.x, c.y - s * 0.14 + h + offset),
            pos2(c.x + w, c.y - s * 0.14 + offset),
        ];
        painter.add(PathShape::line(chevron, stroke));
    }
}

fn paint_bookmark(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let hw = s * 0.25;
    let hh = s * 0.36;
    let pts = vec![
        pos2(c.x - hw, c.y - hh),
        pos2(c.x + hw, c.y - hh),
        pos2(c.x + hw, c.y + hh),
        pos2(c.x, c.y + hh * 0.45),
        pos2(c.x - hw, c.y + hh),
        pos2(c.x - hw, c.y - hh),
    ];
    painter.add(PathShape::line(pts, stroke));
}

fn paint_clock(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    painter.circle_stroke(c, s * 0.35, stroke);
    painter.line_segment([c, pos2(c.x, c.y - s * 0.19)], stroke);
    painter.line_segment([c, pos2(c.x + s * 0.16, c.y + s * 0.08)], stroke);
}

fn paint_chart(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let box_rect = Rect::from_center_size(c, Vec2::splat(s * 0.74));
    painter.rect_stroke(box_rect, 3.0, stroke, egui::StrokeKind::Inside);
    let base_y = box_rect.bottom() - s * 0.14;
    let bars = [
        (box_rect.left() + box_rect.width() * 0.28, s * 0.20),
        (box_rect.center().x, s * 0.36),
        (box_rect.right() - box_rect.width() * 0.28, s * 0.27),
    ];
    for (x, bh) in bars {
        painter.line_segment([pos2(x, base_y), pos2(x, base_y - bh)], stroke);
    }
}

fn paint_inbox(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let hw = s * 0.36;
    let hh = s * 0.30;
    let outer = Rect::from_center_size(c, Vec2::new(hw * 2.0, hh * 2.0));
    painter.rect_stroke(outer, 3.0, stroke, egui::StrokeKind::Inside);
    let tray = vec![
        pos2(outer.left(), c.y + hh * 0.08),
        pos2(c.x - hw * 0.35, c.y + hh * 0.08),
        pos2(c.x - hw * 0.20, c.y + hh * 0.38),
        pos2(c.x + hw * 0.20, c.y + hh * 0.38),
        pos2(c.x + hw * 0.35, c.y + hh * 0.08),
        pos2(outer.right(), c.y + hh * 0.08),
    ];
    painter.add(PathShape::line(tray, stroke));
}

fn paint_swap_sql(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let dx = s * 0.30;
    let dy = s * 0.14;
    let tip = s * 0.11;
    let top_y = c.y - dy;
    painter.line_segment([pos2(c.x - dx, top_y), pos2(c.x + dx, top_y)], stroke);
    painter.line_segment(
        [
            pos2(c.x + dx - tip, top_y - tip),
            pos2(c.x + dx, top_y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(c.x + dx - tip, top_y + tip),
            pos2(c.x + dx, top_y),
        ],
        stroke,
    );

    let bot_y = c.y + dy;
    painter.line_segment([pos2(c.x - dx, bot_y), pos2(c.x + dx, bot_y)], stroke);
    painter.line_segment(
        [
            pos2(c.x - dx + tip, bot_y - tip),
            pos2(c.x - dx, bot_y),
        ],
        stroke,
    );
    painter.line_segment(
        [
            pos2(c.x - dx + tip, bot_y + tip),
            pos2(c.x - dx, bot_y),
        ],
        stroke,
    );
}

fn paint_settings(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    painter.circle_stroke(c, s * 0.15, stroke);
    let inner_r = s * 0.26;
    let outer_r = s * 0.37;
    for idx in 0..6 {
        let angle = (idx as f32) * (TAU / 6.0);
        let dir = vec2(angle.cos(), angle.sin());
        painter.line_segment([c + dir * inner_r, c + dir * outer_r], stroke);
    }
    painter.circle_stroke(c, inner_r, stroke);
}

fn paint_close(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let r = s * 0.25;
    painter.line_segment([pos2(c.x - r, c.y - r), pos2(c.x + r, c.y + r)], stroke);
    painter.line_segment([pos2(c.x + r, c.y - r), pos2(c.x - r, c.y + r)], stroke);
}

fn paint_refresh(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let r = s * 0.31;
    let steps = 16usize;
    let start_angle = -0.35_f32;
    let sweep = TAU * 0.78;
    let mut pts = Vec::with_capacity(steps + 1);
    for idx in 0..=steps {
        let a = start_angle + sweep * (idx as f32 / steps as f32);
        pts.push(c + vec2(a.cos() * r, a.sin() * r));
    }
    painter.add(PathShape::line(pts, stroke));
    let head = c + vec2(start_angle.cos() * r, start_angle.sin() * r);
    painter.line_segment([head, head + vec2(-s * 0.14, -s * 0.05)], stroke);
    painter.line_segment([head, head + vec2(-s * 0.02, -s * 0.15)], stroke);
}

fn paint_filter_clear(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let funnel = vec![
        pos2(c.x - s * 0.34, c.y - s * 0.26),
        pos2(c.x + s * 0.34, c.y - s * 0.26),
        pos2(c.x + s * 0.08, c.y + s * 0.02),
        pos2(c.x + s * 0.08, c.y + s * 0.28),
        pos2(c.x - s * 0.08, c.y + s * 0.20),
        pos2(c.x - s * 0.08, c.y + s * 0.02),
        pos2(c.x - s * 0.34, c.y - s * 0.26),
    ];
    painter.add(PathShape::line(funnel, stroke));
}

fn paint_density(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let hw = s * 0.32;
    for dy in [-s * 0.22, 0.0, s * 0.22] {
        painter.line_segment([pos2(c.x - hw, c.y + dy), pos2(c.x + hw, c.y + dy)], stroke);
    }
}

fn paint_check(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let check_stroke = Stroke::new(stroke.width.max(1.8), stroke.color);
    let pts = vec![
        pos2(c.x - s * 0.26, c.y + s * 0.02),
        pos2(c.x - s * 0.06, c.y + s * 0.22),
        pos2(c.x + s * 0.28, c.y - s * 0.20),
    ];
    painter.add(PathShape::line(pts, check_stroke));
}

fn paint_minus(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let check_stroke = Stroke::new(stroke.width.max(1.8), stroke.color);
    painter.line_segment([pos2(c.x - s * 0.24, c.y), pos2(c.x + s * 0.24, c.y)], check_stroke);
}

fn paint_command_glyph(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let span = s * 0.14;
    let loop_size = s * 0.25;
    let thin = Stroke::new(stroke.width.clamp(1.0, 1.3), stroke.color);

    painter.line_segment(
        [
            pos2(c.x - span, c.y - span - loop_size),
            pos2(c.x - span, c.y + span + loop_size),
        ],
        thin,
    );
    painter.line_segment(
        [
            pos2(c.x + span, c.y - span - loop_size),
            pos2(c.x + span, c.y + span + loop_size),
        ],
        thin,
    );
    painter.line_segment(
        [
            pos2(c.x - span - loop_size, c.y - span),
            pos2(c.x + span + loop_size, c.y - span),
        ],
        thin,
    );
    painter.line_segment(
        [
            pos2(c.x - span - loop_size, c.y + span),
            pos2(c.x + span + loop_size, c.y + span),
        ],
        thin,
    );

    let offset_mag = span + loop_size * 0.5;
    let corners = [
        vec2(-offset_mag, -offset_mag),
        vec2(offset_mag, -offset_mag),
        vec2(-offset_mag, offset_mag),
        vec2(offset_mag, offset_mag),
    ];
    for offset in corners {
        let loop_rect = Rect::from_center_size(c + offset, Vec2::splat(loop_size));
        painter.rect_stroke(
            loop_rect,
            loop_size * 0.45,
            thin,
            egui::StrokeKind::Middle,
        );
    }
}

fn paint_trash(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let top_y = c.y - s * 0.22;
    let bot_y = c.y + s * 0.34;
    let lid_hw = s * 0.34;
    let handle_hw = s * 0.12;
    let handle_y = c.y - s * 0.34;
    painter.line_segment([pos2(c.x - lid_hw, top_y), pos2(c.x + lid_hw, top_y)], stroke);
    let handle_pts = vec![
        pos2(c.x - handle_hw, top_y),
        pos2(c.x - handle_hw, handle_y),
        pos2(c.x + handle_hw, handle_y),
        pos2(c.x + handle_hw, top_y),
    ];
    painter.add(PathShape::line(handle_pts, stroke));
    let body_hw = s * 0.26;
    let body_pts = vec![
        pos2(c.x - body_hw, top_y),
        pos2(c.x - body_hw * 0.85, bot_y),
        pos2(c.x + body_hw * 0.85, bot_y),
        pos2(c.x + body_hw, top_y),
    ];
    painter.add(PathShape::line(body_pts, stroke));
    for dx in [-s * 0.09, s * 0.09] {
        painter.line_segment(
            [pos2(c.x + dx, top_y + s * 0.10), pos2(c.x + dx, bot_y - s * 0.10)],
            stroke,
        );
    }
}

fn paint_tray(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let hw = s * 0.34;
    let tray_top = c.y + s * 0.12;
    let tray_bot = c.y + s * 0.34;
    let pts = vec![
        pos2(c.x - hw, tray_top),
        pos2(c.x - hw, tray_bot),
        pos2(c.x + hw, tray_bot),
        pos2(c.x + hw, tray_top),
    ];
    painter.add(PathShape::line(pts, stroke));
}

fn paint_upload(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    paint_tray(painter, c, s, stroke);
    let top_y = c.y - s * 0.34;
    let stem_bot = c.y + s * 0.16;
    let tip = s * 0.16;
    painter.line_segment([pos2(c.x, stem_bot), pos2(c.x, top_y)], stroke);
    painter.line_segment([pos2(c.x - tip, top_y + tip), pos2(c.x, top_y)], stroke);
    painter.line_segment([pos2(c.x + tip, top_y + tip), pos2(c.x, top_y)], stroke);
}

fn paint_download(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    paint_tray(painter, c, s, stroke);
    let top_y = c.y - s * 0.34;
    let tip_y = c.y + s * 0.16;
    let tip = s * 0.16;
    painter.line_segment([pos2(c.x, top_y), pos2(c.x, tip_y)], stroke);
    painter.line_segment([pos2(c.x - tip, tip_y - tip), pos2(c.x, tip_y)], stroke);
    painter.line_segment([pos2(c.x + tip, tip_y - tip), pos2(c.x, tip_y)], stroke);
}

fn paint_database(painter: &Painter, c: Pos2, s: f32, stroke: Stroke) {
    let rx = s * 0.32;
    let ry = s * 0.11;
    let top_y = c.y - s * 0.24;
    let mid_y = c.y;
    let bot_y = c.y + s * 0.24;

    let mut top_oval = Vec::with_capacity(17);
    for i in 0..=16 {
        let a = (i as f32) * (TAU / 16.0);
        top_oval.push(pos2(c.x + a.cos() * rx, top_y + a.sin() * ry));
    }
    painter.add(PathShape::line(top_oval, stroke));

    painter.line_segment([pos2(c.x - rx, top_y), pos2(c.x - rx, bot_y)], stroke);
    painter.line_segment([pos2(c.x + rx, top_y), pos2(c.x + rx, bot_y)], stroke);

    for cy in [mid_y, bot_y] {
        let mut arc = Vec::with_capacity(9);
        for i in 0..=8 {
            let a = (i as f32) * (TAU * 0.5 / 8.0);
            arc.push(pos2(c.x + a.cos() * rx, cy + a.sin() * ry));
        }
        painter.add(PathShape::line(arc, stroke));
    }
}
