use eframe::egui::{Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Sun,
    Tomorrow,
    Alert,
    Inbox,
    Archive,
    List,
    Board,
    Calendar,
    Clock,
    Plus,
    Search,
    Sync,
    Settings,
    Pin,
    Lock,
    Unlock,
    ChevronLeft,
    ChevronRight,
    Close,
    Trash,
    Check,
    BrandLogo,
    Matrix,
    Play,
    Pause,
    Copy,
    Power,
    Sidebar,
    Cloud,
    Repeat,
    Command,
    Grip,
    CheckCircle,
    Focus,
    CloudSun,
    CloudRain,
    Snow,
    Fog,
    Bolt,
    Moon,
    MapPin,
    ExternalLink,
    Sort,
    CalendarDay,
    Download,
    Star,
    StarFilled,
    Video,
}

/// Paints razor-sharp anti-aliased vector icons directly via `egui::Painter`
/// (zero emoji font dependency, consistent stroke weight across Windows & Linux).
pub fn paint_icon(painter: &Painter, rect: Rect, icon: Icon, color: Color32) {
    let c = rect.center();
    let s = rect.width().min(rect.height());
    let sw = (s * 0.11).clamp(1.25, 2.0);
    let stroke = Stroke::new(sw, color);

    match icon {
        Icon::BrandLogo => {
            painter.rect_filled(rect, CornerRadius::same((s * 0.25) as u8), color);
            let card = rect.shrink(s * 0.22);
            painter.rect_filled(
                card,
                CornerRadius::same((s * 0.12) as u8),
                Color32::from_rgba_unmultiplied(255, 255, 255, 240),
            );
            let chk = Stroke::new((s * 0.10).max(1.5), color);
            let p1 = Pos2::new(card.left() + card.width() * 0.23, card.top() + card.height() * 0.56);
            let p2 = Pos2::new(card.left() + card.width() * 0.44, card.top() + card.height() * 0.76);
            let p3 = Pos2::new(card.left() + card.width() * 0.78, card.top() + card.height() * 0.34);
            painter.line_segment([p1, p2], chk);
            painter.line_segment([p2, p3], chk);
        }
        Icon::Sun => {
            painter.circle_stroke(c, s * 0.21, stroke);
            for i in 0..8 {
                let a = i as f32 * PI * 0.25;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([c + dir * (s * 0.32), c + dir * (s * 0.43)], stroke);
            }
        }
        Icon::Tomorrow => {
            // Horizon line + rising sun arc
            let y = c.y + s * 0.18;
            painter.line_segment([Pos2::new(c.x - s * 0.38, y), Pos2::new(c.x + s * 0.38, y)], stroke);
            let r = s * 0.20;
            let pts: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let a = PI + (i as f32 / 8.0) * PI;
                    Pos2::new(c.x + a.cos() * r, y + a.sin() * r)
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts, stroke));
            painter.line_segment([Pos2::new(c.x, y - s * 0.34), Pos2::new(c.x, y - s * 0.44)], stroke);
        }
        Icon::Alert => {
            painter.circle_stroke(c, s * 0.38, stroke);
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.18), Pos2::new(c.x, c.y + s * 0.04)],
                stroke,
            );
            painter.circle_filled(Pos2::new(c.x, c.y + s * 0.19), sw * 0.65, color);
        }
        Icon::Inbox => {
            let box_r = Rect::from_center_size(c, Vec2::splat(s * 0.74));
            painter.rect_stroke(box_r, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let mid_y = c.y + s * 0.06;
            painter.line_segment([Pos2::new(box_r.left(), mid_y), Pos2::new(c.x - s * 0.12, mid_y)], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.12, mid_y), Pos2::new(box_r.right(), mid_y)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.12, mid_y), Pos2::new(c.x - s * 0.07, mid_y + s * 0.10)], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.12, mid_y), Pos2::new(c.x + s * 0.07, mid_y + s * 0.10)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.07, mid_y + s * 0.10), Pos2::new(c.x + s * 0.07, mid_y + s * 0.10)], stroke);
        }
        Icon::Archive => {
            let lid = Rect::from_center_size(Pos2::new(c.x, c.y - s * 0.24), Vec2::new(s * 0.80, s * 0.18));
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.12), Vec2::new(s * 0.68, s * 0.50));
            painter.rect_stroke(lid, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.12, c.y + s * 0.08), Pos2::new(c.x + s * 0.12, c.y + s * 0.08)],
                stroke,
            );
        }
        Icon::List => {
            for dy in [-0.24, 0.0, 0.24] {
                let y = c.y + s * dy;
                painter.circle_filled(Pos2::new(c.x - s * 0.30, y), sw * 0.65, color);
                painter.line_segment(
                    [Pos2::new(c.x - s * 0.14, y), Pos2::new(c.x + s * 0.34, y)],
                    stroke,
                );
            }
        }
        Icon::Board => {
            let w = s * 0.20;
            for (dx, h) in [(-0.27, 0.66), (0.0, 0.46), (0.27, 0.56)] {
                let r = Rect::from_min_size(
                    Pos2::new(c.x + s * dx - w * 0.5, c.y - s * 0.33),
                    Vec2::new(w, s * h),
                );
                painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            }
        }
        Icon::Calendar => {
            let box_r = Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.05), Vec2::new(s * 0.74, s * 0.68));
            painter.rect_stroke(box_r, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let bar_y = box_r.top() + s * 0.22;
            painter.line_segment([Pos2::new(box_r.left(), bar_y), Pos2::new(box_r.right(), bar_y)], stroke);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.18, box_r.top() - s * 0.10), Pos2::new(c.x - s * 0.18, box_r.top() + s * 0.06)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.18, box_r.top() - s * 0.10), Pos2::new(c.x + s * 0.18, box_r.top() + s * 0.06)],
                stroke,
            );
        }
        Icon::Clock => {
            painter.circle_stroke(c, s * 0.38, stroke);
            painter.line_segment([c, Pos2::new(c.x, c.y - s * 0.20)], stroke);
            painter.line_segment([c, Pos2::new(c.x + s * 0.16, c.y + s * 0.08)], stroke);
        }
        Icon::Plus => {
            let r = s * 0.32;
            painter.line_segment([Pos2::new(c.x - r, c.y), Pos2::new(c.x + r, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x, c.y - r), Pos2::new(c.x, c.y + r)], stroke);
        }
        Icon::Search => {
            let lc = Pos2::new(c.x - s * 0.08, c.y - s * 0.08);
            painter.circle_stroke(lc, s * 0.26, stroke);
            painter.line_segment(
                [lc + Vec2::splat(s * 0.19), Pos2::new(c.x + s * 0.36, c.y + s * 0.36)],
                stroke,
            );
        }
        Icon::Sync => {
            let r = s * 0.33;
            let arc1: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = -PI * 0.8 + (i as f32 / 10.0) * (PI * 1.15);
                    Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
                })
                .collect();
            painter.add(eframe::egui::Shape::line(arc1, stroke));
            let tip = Pos2::new(c.x + r * (PI * 0.35).cos(), c.y + r * (PI * 0.35).sin());
            painter.line_segment([tip, tip + Vec2::new(-s * 0.14, -s * 0.02)], stroke);
            painter.line_segment([tip, tip + Vec2::new(s * 0.04, -s * 0.15)], stroke);
        }
        Icon::Settings => {
            // Crisp modern horizontal sliders icon (clear & sharp at 14px–24px)
            let y1 = c.y - s * 0.21;
            let y2 = c.y + s * 0.21;
            let left = c.x - s * 0.36;
            let right = c.x + s * 0.36;
            let knob_r = (s * 0.13).max(2.0);
            let k1x = c.x + s * 0.14;
            let k2x = c.x - s * 0.14;

            // Top slider track split cleanly around knob 1
            painter.line_segment([Pos2::new(left, y1), Pos2::new(k1x - knob_r, y1)], stroke);
            painter.line_segment([Pos2::new(k1x + knob_r, y1), Pos2::new(right, y1)], stroke);
            painter.circle_stroke(Pos2::new(k1x, y1), knob_r, stroke);

            // Bottom slider track split cleanly around knob 2
            painter.line_segment([Pos2::new(left, y2), Pos2::new(k2x - knob_r, y2)], stroke);
            painter.line_segment([Pos2::new(k2x + knob_r, y2), Pos2::new(right, y2)], stroke);
            painter.circle_stroke(Pos2::new(k2x, y2), knob_r, stroke);
        }
        Icon::Pin => {
            // Minimalist desktop widget tile icon
            let outer = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.64));
            painter.rect_stroke(outer, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let tile = Rect::from_min_size(
                Pos2::new(outer.right() - s * 0.30, outer.top() + s * 0.12),
                Vec2::new(s * 0.20, s * 0.40),
            );
            painter.rect_filled(tile, CornerRadius::same(2), color);
        }
        Icon::Lock => {
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.14), Vec2::new(s * 0.58, s * 0.44));
            painter.rect_stroke(body, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let r = s * 0.18;
            let pts: Vec<Pos2> = (0..=8)
                .map(|i| {
                    let a = PI + (i as f32 / 8.0) * PI;
                    Pos2::new(c.x + a.cos() * r, body.top() + a.sin() * r)
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts, stroke));
        }
        Icon::Unlock => {
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.14), Vec2::new(s * 0.58, s * 0.44));
            painter.rect_stroke(body, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let r = s * 0.18;
            let pts: Vec<Pos2> = (0..=6)
                .map(|i| {
                    let a = PI + (i as f32 / 8.0) * PI;
                    Pos2::new(c.x + a.cos() * r, body.top() - s * 0.04 + a.sin() * r)
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts, stroke));
        }
        Icon::ChevronLeft => {
            let p1 = Pos2::new(c.x + s * 0.14, c.y - s * 0.28);
            let p2 = Pos2::new(c.x - s * 0.16, c.y);
            let p3 = Pos2::new(c.x + s * 0.14, c.y + s * 0.28);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::ChevronRight => {
            let p1 = Pos2::new(c.x - s * 0.14, c.y - s * 0.28);
            let p2 = Pos2::new(c.x + s * 0.16, c.y);
            let p3 = Pos2::new(c.x - s * 0.14, c.y + s * 0.28);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::Close => {
            let r = s * 0.26;
            painter.line_segment([Pos2::new(c.x - r, c.y - r), Pos2::new(c.x + r, c.y + r)], stroke);
            painter.line_segment([Pos2::new(c.x + r, c.y - r), Pos2::new(c.x - r, c.y + r)], stroke);
        }
        Icon::Trash => {
            painter.line_segment(
                [Pos2::new(c.x - s * 0.34, c.y - s * 0.22), Pos2::new(c.x + s * 0.34, c.y - s * 0.22)],
                stroke,
            );
            let body = Rect::from_center_size(Pos2::new(c.x, c.y + s * 0.12), Vec2::new(s * 0.48, s * 0.56));
            painter.rect_stroke(body, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.line_segment(
                [Pos2::new(c.x - s * 0.12, c.y - s * 0.34), Pos2::new(c.x + s * 0.12, c.y - s * 0.34)],
                stroke,
            );
        }
        Icon::Check => {
            let p1 = Pos2::new(c.x - s * 0.28, c.y + s * 0.02);
            let p2 = Pos2::new(c.x - s * 0.06, c.y + s * 0.24);
            let p3 = Pos2::new(c.x + s * 0.32, c.y - s * 0.22);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::Matrix => {
            let cell = s * 0.31;
            let off = s * 0.21;
            for (dx, dy) in [(-off, -off), (off, -off), (-off, off), (off, off)] {
                let r = Rect::from_center_size(Pos2::new(c.x + dx, c.y + dy), Vec2::splat(cell));
                painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            }
        }
        Icon::Play => {
            let pts = vec![
                Pos2::new(c.x - s * 0.20, c.y - s * 0.28),
                Pos2::new(c.x + s * 0.30, c.y),
                Pos2::new(c.x - s * 0.20, c.y + s * 0.28),
            ];
            painter.add(eframe::egui::Shape::convex_polygon(pts, color, Stroke::NONE));
        }
        Icon::Pause => {
            let w = s * 0.16;
            let h = s * 0.56;
            let r1 = Rect::from_center_size(Pos2::new(c.x - s * 0.16, c.y), Vec2::new(w, h));
            let r2 = Rect::from_center_size(Pos2::new(c.x + s * 0.16, c.y), Vec2::new(w, h));
            painter.rect_filled(r1, CornerRadius::same(1), color);
            painter.rect_filled(r2, CornerRadius::same(1), color);
        }
        Icon::Copy => {
            let back = Rect::from_center_size(Pos2::new(c.x - s * 0.10, c.y - s * 0.10), Vec2::splat(s * 0.50));
            let front = Rect::from_center_size(Pos2::new(c.x + s * 0.10, c.y + s * 0.10), Vec2::splat(s * 0.50));
            painter.rect_stroke(back, CornerRadius::same(2), stroke, StrokeKind::Middle);
            painter.rect_stroke(front, CornerRadius::same(2), stroke, StrokeKind::Middle);
        }
        Icon::Power => {
            let r = s * 0.34;
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -PI * 0.22 + (i as f32 / 14.0) * (PI * 1.44);
                    Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts, stroke));
            painter.line_segment(
                [Pos2::new(c.x, c.y - s * 0.42), Pos2::new(c.x, c.y - s * 0.04)],
                stroke,
            );
        }
        Icon::Sidebar => {
            let r = Rect::from_center_size(c, Vec2::new(s * 0.78, s * 0.68));
            painter.rect_stroke(r, CornerRadius::same(2), stroke, StrokeKind::Middle);
            let div_x = r.left() + r.width() * 0.34;
            painter.line_segment([Pos2::new(div_x, r.top()), Pos2::new(div_x, r.bottom())], stroke);
        }
        Icon::Cloud => {
            // Crisp minimal cloud outline using 3 overlapping arcs/circles + flat base
            let base_y = c.y + s * 0.22;
            painter.line_segment(
                [Pos2::new(c.x - s * 0.28, base_y), Pos2::new(c.x + s * 0.28, base_y)],
                stroke,
            );
            painter.circle_stroke(Pos2::new(c.x - s * 0.20, c.y + s * 0.08), s * 0.14, stroke);
            painter.circle_stroke(Pos2::new(c.x + s * 0.22, c.y + s * 0.10), s * 0.12, stroke);
            painter.circle_stroke(Pos2::new(c.x - s * 0.01, c.y - s * 0.04), s * 0.20, stroke);
        }
        Icon::Repeat => {
            let y1 = c.y - s * 0.18;
            let y2 = c.y + s * 0.18;
            painter.line_segment([Pos2::new(c.x - s * 0.30, y1), Pos2::new(c.x + s * 0.30, y1)], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.16, y1 - s * 0.14), Pos2::new(c.x + s * 0.30, y1)], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.16, y1 + s * 0.14), Pos2::new(c.x + s * 0.30, y1)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.30, y2), Pos2::new(c.x + s * 0.30, y2)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.16, y2 - s * 0.14), Pos2::new(c.x - s * 0.30, y2)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.16, y2 + s * 0.14), Pos2::new(c.x - s * 0.30, y2)], stroke);
        }
        Icon::Command => {
            // Crisp >_ terminal / command glyph
            painter.line_segment(
                [Pos2::new(c.x - s * 0.30, c.y - s * 0.22), Pos2::new(c.x - s * 0.04, c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x - s * 0.30, c.y + s * 0.22), Pos2::new(c.x - s * 0.04, c.y)],
                stroke,
            );
            painter.line_segment(
                [Pos2::new(c.x + s * 0.04, c.y + s * 0.22), Pos2::new(c.x + s * 0.34, c.y + s * 0.22)],
                stroke,
            );
        }
        Icon::Grip => {
            // 6-dot Kanban drag handle (2 cols x 3 rows)
            let dx = s * 0.16;
            let dy = s * 0.24;
            let r = (s * 0.07).max(1.2);
            for cx in [c.x - dx, c.x + dx] {
                for cy in [c.y - dy, c.y, c.y + dy] {
                    painter.circle_filled(Pos2::new(cx, cy), r, color);
                }
            }
        }
        Icon::CheckCircle => {
            painter.circle_stroke(c, s * 0.38, stroke);
            let p1 = Pos2::new(c.x - s * 0.17, c.y + s * 0.01);
            let p2 = Pos2::new(c.x - s * 0.03, c.y + s * 0.15);
            let p3 = Pos2::new(c.x + s * 0.20, c.y - s * 0.13);
            painter.line_segment([p1, p2], stroke);
            painter.line_segment([p2, p3], stroke);
        }
        Icon::Focus => {
            // Clean concentric focus target / Pomodoro ring
            painter.circle_stroke(c, s * 0.38, stroke);
            painter.circle_stroke(c, s * 0.20, stroke);
            painter.circle_filled(c, (s * 0.08).max(1.4), color);
        }
        Icon::CloudSun => {
            let sun_c = Pos2::new(c.x + s * 0.14, c.y - s * 0.16);
            painter.circle_stroke(sun_c, s * 0.14, stroke);
            for i in [0, 1, 2, 6, 7] {
                let a = i as f32 * PI * 0.25 - PI * 0.5;
                let dir = Vec2::new(a.cos(), a.sin());
                painter.line_segment([sun_c + dir * (s * 0.20), sun_c + dir * (s * 0.28)], stroke);
            }
            let base_y = c.y + s * 0.28;
            painter.line_segment([Pos2::new(c.x - s * 0.30, base_y), Pos2::new(c.x + s * 0.18, base_y)], stroke);
            painter.circle_stroke(Pos2::new(c.x - s * 0.22, c.y + s * 0.14), s * 0.13, stroke);
            painter.circle_stroke(Pos2::new(c.x + s * 0.12, c.y + s * 0.16), s * 0.11, stroke);
            painter.circle_stroke(Pos2::new(c.x - s * 0.06, c.y + s * 0.04), s * 0.17, stroke);
        }
        Icon::CloudRain => {
            let base_y = c.y + s * 0.08;
            painter.line_segment([Pos2::new(c.x - s * 0.26, base_y), Pos2::new(c.x + s * 0.26, base_y)], stroke);
            painter.circle_stroke(Pos2::new(c.x - s * 0.18, c.y - s * 0.04), s * 0.12, stroke);
            painter.circle_stroke(Pos2::new(c.x + s * 0.20, c.y - s * 0.02), s * 0.10, stroke);
            painter.circle_stroke(Pos2::new(c.x, c.y - s * 0.16), s * 0.17, stroke);
            for dx in [-0.18, 0.0, 0.18] {
                painter.line_segment(
                    [
                        Pos2::new(c.x + s * dx, c.y + s * 0.20),
                        Pos2::new(c.x + s * (dx - 0.06), c.y + s * 0.38),
                    ],
                    stroke,
                );
            }
        }
        Icon::Snow => {
            let r = s * 0.34;
            for i in 0..3 {
                let a = i as f32 * PI / 3.0;
                let d = Vec2::new(a.cos() * r, a.sin() * r);
                painter.line_segment([c - d, c + d], stroke);
            }
            painter.circle_filled(c, sw * 0.7, color);
        }
        Icon::Fog => {
            for (dy, w) in [(-0.22, 0.34), (0.0, 0.40), (0.22, 0.28)] {
                let y = c.y + s * dy;
                painter.line_segment([Pos2::new(c.x - s * w, y), Pos2::new(c.x + s * w, y)], stroke);
            }
        }
        Icon::Bolt => {
            let pts = vec![
                Pos2::new(c.x + s * 0.06, c.y - s * 0.40),
                Pos2::new(c.x - s * 0.20, c.y + s * 0.04),
                Pos2::new(c.x + s * 0.02, c.y + s * 0.04),
                Pos2::new(c.x - s * 0.08, c.y + s * 0.40),
                Pos2::new(c.x + s * 0.22, c.y - s * 0.06),
                Pos2::new(c.x, c.y - s * 0.06),
            ];
            painter.add(eframe::egui::Shape::line(pts, stroke));
        }
        Icon::Moon => {
            let r = s * 0.34;
            let pts: Vec<Pos2> = (0..=14)
                .map(|i| {
                    let a = -PI * 0.35 + (i as f32 / 14.0) * (PI * 1.45);
                    Pos2::new(c.x + a.cos() * r, c.y + a.sin() * r)
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts, stroke));
            let pts2: Vec<Pos2> = (0..=10)
                .map(|i| {
                    let a = PI * 0.25 + (i as f32 / 10.0) * (PI * 0.90);
                    Pos2::new(c.x + s * 0.14 + a.cos() * (r * 0.72), c.y - s * 0.10 + a.sin() * (r * 0.72))
                })
                .collect();
            painter.add(eframe::egui::Shape::line(pts2, stroke));
        }
        Icon::MapPin => {
            let head = Pos2::new(c.x, c.y - s * 0.10);
            painter.circle_stroke(head, s * 0.24, stroke);
            painter.circle_filled(head, (s * 0.07).max(1.2), color);
            painter.line_segment([Pos2::new(c.x - s * 0.18, c.y + s * 0.06), Pos2::new(c.x, c.y + s * 0.38)], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.18, c.y + s * 0.06), Pos2::new(c.x, c.y + s * 0.38)], stroke);
        }
        Icon::ExternalLink => {
            let box_r = Rect::from_min_max(
                Pos2::new(c.x - s * 0.34, c.y - s * 0.16),
                Pos2::new(c.x + s * 0.16, c.y + s * 0.34),
            );
            painter.line_segment([box_r.left_top(), box_r.left_bottom()], stroke);
            painter.line_segment([box_r.left_bottom(), box_r.right_bottom()], stroke);
            painter.line_segment([box_r.right_bottom(), Pos2::new(box_r.right(), c.y + s * 0.04)], stroke);
            painter.line_segment([box_r.left_top(), Pos2::new(c.x - s * 0.04, box_r.top())], stroke);
            let tip = Pos2::new(c.x + s * 0.36, c.y - s * 0.36);
            painter.line_segment([Pos2::new(c.x - s * 0.04, c.y + s * 0.04), tip], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.10, tip.y), tip], stroke);
            painter.line_segment([Pos2::new(tip.x, c.y - s * 0.10), tip], stroke);
        }
        Icon::Sort => {
            painter.line_segment([Pos2::new(c.x - s * 0.34, c.y - s * 0.24), Pos2::new(c.x + s * 0.34, c.y - s * 0.24)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.22, c.y), Pos2::new(c.x + s * 0.22, c.y)], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.10, c.y + s * 0.24), Pos2::new(c.x + s * 0.10, c.y + s * 0.24)], stroke);
        }
        Icon::CalendarDay => {
            let r = Rect::from_center_size(c, Vec2::splat(s * 0.76));
            painter.rect_stroke(r, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let bar_y = r.top() + r.height() * 0.32;
            painter.line_segment([Pos2::new(r.left(), bar_y), Pos2::new(r.right(), bar_y)], stroke);
            painter.circle_filled(Pos2::new(c.x, c.y + s * 0.14), (s * 0.11).max(1.8), color);
        }
        Icon::Download => {
            let top = Pos2::new(c.x, c.y - s * 0.36);
            let tip = Pos2::new(c.x, c.y + s * 0.12);
            painter.line_segment([top, tip], stroke);
            painter.line_segment([Pos2::new(c.x - s * 0.22, c.y - s * 0.08), tip], stroke);
            painter.line_segment([Pos2::new(c.x + s * 0.22, c.y - s * 0.08), tip], stroke);
            let tray_y = c.y + s * 0.34;
            let tray_l = c.x - s * 0.34;
            let tray_r = c.x + s * 0.34;
            painter.line_segment([Pos2::new(tray_l, c.y + s * 0.18), Pos2::new(tray_l, tray_y)], stroke);
            painter.line_segment([Pos2::new(tray_l, tray_y), Pos2::new(tray_r, tray_y)], stroke);
            painter.line_segment([Pos2::new(tray_r, tray_y), Pos2::new(tray_r, c.y + s * 0.18)], stroke);
        }
        Icon::Star | Icon::StarFilled => {
            let outer_r = s * 0.42;
            let inner_r = s * 0.19;
            let mut pts = Vec::with_capacity(10);
            for k in 0..10 {
                let angle = -PI * 0.5 + (k as f32) * (PI / 5.0);
                let r = if k % 2 == 0 { outer_r } else { inner_r };
                pts.push(Pos2::new(c.x + r * angle.cos(), c.y + r * angle.sin()));
            }
            if matches!(icon, Icon::StarFilled) {
                painter.add(eframe::egui::Shape::convex_polygon(
                    pts.clone(),
                    color,
                    Stroke::NONE,
                ));
                // Also fill 5 star triangles from center so concave star tips render solidly!
                for k in 0..5 {
                    let p_prev = pts[(k * 2 + 9) % 10];
                    let p_tip = pts[k * 2];
                    let p_next = pts[k * 2 + 1];
                    painter.add(eframe::egui::Shape::convex_polygon(
                        vec![c, p_prev, p_tip, p_next],
                        color,
                        Stroke::NONE,
                    ));
                }
            } else {
                pts.push(pts[0]);
                painter.add(eframe::egui::Shape::line(pts, stroke));
            }
        }
        Icon::Video => {
            let body = Rect::from_min_max(
                Pos2::new(c.x - s * 0.40, c.y - s * 0.26),
                Pos2::new(c.x + s * 0.14, c.y + s * 0.26),
            );
            painter.rect_stroke(body, CornerRadius::same(3), stroke, StrokeKind::Middle);
            let lens = vec![
                Pos2::new(c.x + s * 0.16, c.y - s * 0.10),
                Pos2::new(c.x + s * 0.40, c.y - s * 0.24),
                Pos2::new(c.x + s * 0.40, c.y + s * 0.24),
                Pos2::new(c.x + s * 0.16, c.y + s * 0.10),
                Pos2::new(c.x + s * 0.16, c.y - s * 0.10),
            ];
            painter.add(eframe::egui::Shape::line(lens, stroke));
        }
    }
}
