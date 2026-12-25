use eframe::egui::IconData;
use std::sync::{Arc, OnceLock};

static CACHED_ICON: OnceLock<Arc<IconData>> = OnceLock::new();

/// Returns the cached 64×64 DeskDo RGBA icon (computed once per process instead of per frame!).
pub fn app_icon_data() -> Arc<IconData> {
    Arc::clone(CACHED_ICON.get_or_init(build_icon_data))
}

fn build_icon_data() -> Arc<IconData> {
    const SIZE: u32 = 64;
    let mut rgba = vec![0u8; (SIZE * SIZE * 4) as usize];

    for y in 0..SIZE {
        for x in 0..SIZE {
            let (mut ar, mut ag, mut ab, mut aa) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
            for sy in 0..2 {
                for sx in 0..2 {
                    let u = (x as f32 + (sx as f32 + 0.5) * 0.5) / SIZE as f32;
                    let v = (y as f32 + (sy as f32 + 0.5) * 0.5) / SIZE as f32;
                    let (r, g, b, a) = sample_icon(u, v);
                    ar += r * a;
                    ag += g * a;
                    ab += b * a;
                    aa += a;
                }
            }
            let a_avg = aa * 0.25;
            let idx = ((y * SIZE + x) * 4) as usize;
            if a_avg > 0.5 {
                rgba[idx] = (ar / aa).clamp(0.0, 255.0).round() as u8;
                rgba[idx + 1] = (ag / aa).clamp(0.0, 255.0).round() as u8;
                rgba[idx + 2] = (ab / aa).clamp(0.0, 255.0).round() as u8;
                rgba[idx + 3] = a_avg.clamp(0.0, 255.0).round() as u8;
            }
        }
    }

    Arc::new(IconData {
        rgba,
        width: SIZE,
        height: SIZE,
    })
}

fn sdf_round_rect(x: f32, y: f32, cx: f32, cy: f32, hw: f32, hh: f32, r: f32) -> f32 {
    let dx = (x - cx).abs() - hw + r;
    let dy = (y - cy).abs() - hh + r;
    dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - r
}

fn dist_seg(px: f32, py: f32, ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    let (vx, vy) = (bx - ax, by - ay);
    let (wx, wy) = (px - ax, py - ay);
    let c1 = vx * wx + vy * wy;
    if c1 <= 0.0 {
        return (px - ax).hypot(py - ay);
    }
    let c2 = vx * vx + vy * vy;
    if c2 <= c1 {
        return (px - bx).hypot(py - by);
    }
    let t = c1 / c2;
    (px - (ax + t * vx)).hypot(py - (ay + t * vy))
}

fn sample_icon(u: f32, v: f32) -> (f32, f32, f32, f32) {
    let d_bg = sdf_round_rect(u, v, 0.5, 0.5, 0.45, 0.45, 0.21);
    if d_bg > 0.015 {
        return (0.0, 0.0, 0.0, 0.0);
    }
    let alpha_bg = ((0.01 - d_bg) / 0.02).clamp(0.0, 1.0);

    let t = (u * 0.45 + v * 0.75).clamp(0.0, 1.0);
    let mut r = 16.0 * (1.0 - t) + 6.0 * t;
    let mut g = 196.0 * (1.0 - t) + 130.0 * t;
    let mut b = 148.0 * (1.0 - t) + 118.0 * t;

    let gloss = (1.0 - (u - 0.30).hypot(v - 0.20) * 1.65).max(0.0);
    r = (r + gloss * 28.0).min(255.0);
    g = (g + gloss * 28.0).min(255.0);
    b = (b + gloss * 24.0).min(255.0);

    let d_card = sdf_round_rect(u, v, 0.5, 0.54, 0.27, 0.25, 0.075);
    let card_a = ((0.008 - d_card) / 0.016).clamp(0.0, 1.0);
    if card_a > 0.0 {
        let (cr, cg, cb) = if v < 0.40 {
            (230.0, 250.0, 244.0)
        } else {
            (252.0, 255.0, 254.0)
        };
        r = r * (1.0 - card_a) + cr * card_a;
        g = g * (1.0 - card_a) + cg * card_a;
        b = b * (1.0 - card_a) + cb * card_a;
    }

    if card_a > 0.5 && (v - 0.405).abs() < 0.012 {
        let line_a = (1.0 - (v - 0.405).abs() / 0.012).max(0.0) * 0.45;
        r = r * (1.0 - line_a) + 13.0 * line_a;
        g = g * (1.0 - line_a) + 148.0 * line_a;
        b = b * (1.0 - line_a) + 112.0 * line_a;
    }

    let d1 = dist_seg(u, v, 0.37, 0.585, 0.465, 0.675);
    let d2 = dist_seg(u, v, 0.465, 0.675, 0.645, 0.485);
    let chk_a = ((0.008 - (d1.min(d2) - 0.036)) / 0.016).clamp(0.0, 1.0);
    if chk_a > 0.0 {
        r = r * (1.0 - chk_a) + 10.0 * chk_a;
        g = g * (1.0 - chk_a) + 138.0 * chk_a;
        b = b * (1.0 - chk_a) + 108.0 * chk_a;
    }

    let d_r1 = sdf_round_rect(u, v, 0.38, 0.27, 0.028, 0.055, 0.025);
    let d_r2 = sdf_round_rect(u, v, 0.62, 0.27, 0.028, 0.055, 0.025);
    let ring_a = ((0.008 - d_r1) / 0.016)
        .clamp(0.0, 1.0)
        .max(((0.008 - d_r2) / 0.016).clamp(0.0, 1.0));
    if ring_a > 0.0 {
        r = r * (1.0 - ring_a) + 255.0 * ring_a;
        g = g * (1.0 - ring_a) + 255.0 * ring_a;
        b = b * (1.0 - ring_a) + 255.0 * ring_a;
    }

    (r, g, b, alpha_bg * 255.0)
}
