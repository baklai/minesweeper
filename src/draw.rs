//! Custom painting: palette, cells, flags, mines, 7-segment counters, the face.

use crate::game::{CELL_EXPLODED, CELL_FLAG, CELL_HIDDEN, CELL_MINE, CELL_WRONG_FLAG};
use eframe::egui;

pub struct Palette {
    pub hidden: egui::Color32,
    pub revealed: egui::Color32,
    pub exploded: egui::Color32,
    pub grid: egui::Color32,
    pub ink: egui::Color32,
    pub mine_shine: egui::Color32,
    pub bevel_light: egui::Color32,
    pub bevel_dark: egui::Color32,
    pub button: egui::Color32,
    pub numbers: [egui::Color32; 8],
}

impl Palette {
    pub fn new(dark: bool) -> Self {
        use egui::Color32 as C;
        if dark {
            Self {
                hidden: C::from_gray(80),
                revealed: C::from_gray(38),
                exploded: C::from_rgb(170, 40, 40),
                grid: C::from_gray(18),
                ink: C::from_gray(235),
                mine_shine: C::from_gray(40),
                bevel_light: C::from_gray(130),
                bevel_dark: C::from_gray(15),
                button: C::from_gray(80),
                numbers: [
                    C::from_rgb(90, 150, 255),
                    C::from_rgb(80, 200, 80),
                    C::from_rgb(255, 90, 90),
                    C::from_rgb(150, 150, 255),
                    C::from_rgb(220, 120, 100),
                    C::from_rgb(60, 200, 200),
                    C::from_gray(230),
                    C::from_gray(170),
                ],
            }
        } else {
            Self {
                hidden: C::from_gray(190),
                revealed: C::from_gray(222),
                exploded: C::from_rgb(230, 80, 80),
                grid: C::from_gray(120),
                ink: C::BLACK,
                mine_shine: C::WHITE,
                bevel_light: C::WHITE,
                bevel_dark: C::from_gray(110),
                button: C::from_gray(192),
                numbers: [
                    C::from_rgb(0, 0, 255),
                    C::from_rgb(0, 128, 0),
                    C::from_rgb(255, 0, 0),
                    C::from_rgb(0, 0, 128),
                    C::from_rgb(128, 0, 0),
                    C::from_rgb(0, 128, 128),
                    C::BLACK,
                    C::from_gray(90),
                ],
            }
        }
    }
}

fn draw_flag(painter: &egui::Painter, rect: egui::Rect, pal: &Palette) {
    let s: f32 = rect.width();
    let c: egui::Pos2 = rect.center();
    let top: f32 = c.y - s * 0.28;
    let bottom: f32 = c.y + s * 0.25;
    let pole_x: f32 = c.x - s * 0.02;
    painter.add(egui::Shape::convex_polygon(
        vec![
            egui::pos2(pole_x, top),
            egui::pos2(pole_x + s * 0.28, top + s * 0.14),
            egui::pos2(pole_x, top + s * 0.28),
        ],
        egui::Color32::from_rgb(220, 30, 30),
        egui::Stroke::NONE,
    ));
    let ink: egui::Stroke = egui::Stroke::new((s * 0.07).max(1.5), pal.ink);
    painter.line_segment([egui::pos2(pole_x, top), egui::pos2(pole_x, bottom)], ink);
    painter.line_segment(
        [
            egui::pos2(c.x - s * 0.2, bottom),
            egui::pos2(c.x + s * 0.2, bottom),
        ],
        ink,
    );
}

fn draw_mine(painter: &egui::Painter, rect: egui::Rect, pal: &Palette) {
    let s: f32 = rect.width();
    let c: egui::Pos2 = rect.center();
    let r: f32 = s * 0.22;
    let stroke: egui::Stroke = egui::Stroke::new((s * 0.07).max(1.5), pal.ink);
    let spike: f32 = r * 1.6;
    let d: f32 = spike * std::f32::consts::FRAC_1_SQRT_2;
    for (dx, dy) in [(spike, 0.0), (0.0, spike), (d, d), (d, -d)] {
        painter.line_segment(
            [
                egui::pos2(c.x - dx, c.y - dy),
                egui::pos2(c.x + dx, c.y + dy),
            ],
            stroke,
        );
    }
    painter.circle_filled(c, r, pal.ink);
    painter.circle_filled(
        egui::pos2(c.x - r * 0.35, c.y - r * 0.35),
        r * 0.3,
        pal.mine_shine,
    );
}

fn draw_cross(painter: &egui::Painter, rect: egui::Rect) {
    let s: f32 = rect.width();
    let c: egui::Pos2 = rect.center();
    let k: f32 = s * 0.3;
    let stroke: egui::Stroke =
        egui::Stroke::new((s * 0.09).max(2.0), egui::Color32::from_rgb(200, 0, 0));
    painter.line_segment(
        [egui::pos2(c.x - k, c.y - k), egui::pos2(c.x + k, c.y + k)],
        stroke,
    );
    painter.line_segment(
        [egui::pos2(c.x - k, c.y + k), egui::pos2(c.x + k, c.y - k)],
        stroke,
    );
}

pub fn draw_cell(painter: &egui::Painter, rect: egui::Rect, value: u8, pal: &Palette) {
    let fill: egui::Color32 = match value {
        CELL_HIDDEN | CELL_FLAG => pal.hidden,
        CELL_EXPLODED => pal.exploded,
        _ => pal.revealed,
    };

    painter.rect_filled(rect, 0.0, fill);

    match value {
        1..=8 => {
            painter.text(
                rect.center(),
                egui::Align2::CENTER_CENTER,
                value.to_string(),
                egui::FontId::monospace(rect.height() * 0.65),
                pal.numbers[value as usize - 1],
            );
        }
        CELL_FLAG => draw_flag(painter, rect, pal),
        CELL_MINE | CELL_EXPLODED => draw_mine(painter, rect, pal),
        CELL_WRONG_FLAG => {
            draw_flag(painter, rect, pal);
            draw_cross(painter, rect);
        }
        _ => {}
    }
}

const SEG_MASKS: [u8; 11] = [
    0x3F, 0x06, 0x5B, 0x4F, 0x66, 0x6D, 0x7D, 0x07, 0x7F, 0x6F, 0x40,
];

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Face {
    Smile,
    Surprised,
    Dead,
    Cool,
}

fn draw_bevel(p: &egui::Painter, r: egui::Rect, raised: bool, w: f32, pal: &Palette) {
    let light: egui::Color32 = pal.bevel_light;
    let dark: egui::Color32 = pal.bevel_dark;
    let (tl, br) = if raised { (light, dark) } else { (dark, light) };
    p.rect_filled(
        egui::Rect::from_min_max(r.min, egui::pos2(r.max.x, r.min.y + w)),
        0.0,
        tl,
    );
    p.rect_filled(
        egui::Rect::from_min_max(r.min, egui::pos2(r.min.x + w, r.max.y)),
        0.0,
        tl,
    );
    p.rect_filled(
        egui::Rect::from_min_max(egui::pos2(r.min.x, r.max.y - w), r.max),
        0.0,
        br,
    );
    p.rect_filled(
        egui::Rect::from_min_max(egui::pos2(r.max.x - w, r.min.y), r.max),
        0.0,
        br,
    );
}

fn draw_digit(p: &egui::Painter, r: egui::Rect, d: u8) {
    let mask: u8 = SEG_MASKS[d as usize];
    let th: f32 = (r.width() * 0.22).max(2.0);
    let (l, rt, t, b) = (r.left(), r.right(), r.top(), r.bottom());
    let my: f32 = (t + b) / 2.0;
    let rect = |x0: f32, y0: f32, x1: f32, y1: f32| {
        egui::Rect::from_min_max(egui::pos2(x0, y0), egui::pos2(x1, y1))
    };
    let segs: [egui::Rect; 7] = [
        rect(l + th, t, rt - th, t + th),
        rect(rt - th, t + th * 0.5, rt, my),
        rect(rt - th, my, rt, b - th * 0.5),
        rect(l + th, b - th, rt - th, b),
        rect(l, my, l + th, b - th * 0.5),
        rect(l, t + th * 0.5, l + th, my),
        rect(l + th, my - th * 0.5, rt - th, my + th * 0.5),
    ];
    let on: egui::Color32 = egui::Color32::from_rgb(255, 0, 0);
    let off: egui::Color32 = egui::Color32::from_rgb(45, 0, 0);
    for (i, s) in segs.iter().enumerate() {
        p.rect_filled(*s, 0.0, if mask & (1 << i) != 0 { on } else { off });
    }
}

pub fn draw_counter(p: &egui::Painter, rect: egui::Rect, value: i32, pal: &Palette) {
    p.rect_filled(rect, 0.0, egui::Color32::BLACK);
    draw_bevel(p, rect, false, 2.0, pal);
    let digits: [u8; 3] = if value < 0 {
        let a: i32 = (-value).min(99);
        [10, (a / 10) as u8, (a % 10) as u8]
    } else {
        let a: i32 = value.min(999);
        [(a / 100) as u8, ((a / 10) % 10) as u8, (a % 10) as u8]
    };
    let inner: egui::Rect = rect.shrink2(egui::vec2(4.0, 4.0));
    let dw: f32 = inner.width() / 3.0;
    for (i, d) in digits.iter().enumerate() {
        let dr: egui::Rect = egui::Rect::from_min_size(
            inner.min + egui::vec2(i as f32 * dw, 0.0),
            egui::vec2(dw, inner.height()),
        )
        .shrink2(egui::vec2(2.0, 0.0));
        draw_digit(p, dr, *d);
    }
}

pub fn draw_face(p: &egui::Painter, rect: egui::Rect, face: Face, pressed: bool, pal: &Palette) {
    p.rect_filled(rect, 0.0, pal.button);
    if pressed {
        p.rect_stroke(
            rect,
            0.0,
            egui::Stroke::new(1.0, pal.bevel_dark),
            egui::StrokeKind::Inside,
        );
    } else {
        draw_bevel(p, rect, true, 2.0, pal);
    }
    let off: egui::Vec2 = if pressed {
        egui::vec2(1.0, 1.0)
    } else {
        egui::Vec2::ZERO
    };
    let c: egui::Pos2 = rect.center() + off;
    let r: f32 = rect.width() * 0.36;
    let black: egui::Color32 = egui::Color32::BLACK;
    let line: egui::Stroke = egui::Stroke::new((r * 0.1).max(1.0), black);

    p.circle(
        c,
        r,
        egui::Color32::from_rgb(255, 255, 0),
        egui::Stroke::new(1.0, black),
    );

    let eye_l: egui::Pos2 = egui::pos2(c.x - r * 0.38, c.y - r * 0.22);
    let eye_r: egui::Pos2 = egui::pos2(c.x + r * 0.38, c.y - r * 0.22);

    let curve = |smile: bool| {
        let mut pts: Vec<egui::Pos2> = Vec::new();
        for k in -6..=6 {
            let t: f32 = k as f32 / 6.0;
            let bow: f32 = r * 0.3 * (1.0 - t * t);
            let y: f32 = if smile {
                c.y + r * 0.25 + bow
            } else {
                c.y + r * 0.55 - bow
            };
            pts.push(egui::pos2(c.x + t * r * 0.5, y));
        }
        egui::Shape::line(pts, line)
    };

    match face {
        Face::Smile => {
            p.circle_filled(eye_l, r * 0.12, black);
            p.circle_filled(eye_r, r * 0.12, black);
            p.add(curve(true));
        }
        Face::Surprised => {
            p.circle_filled(eye_l, r * 0.12, black);
            p.circle_filled(eye_r, r * 0.12, black);
            p.circle_filled(egui::pos2(c.x, c.y + r * 0.42), r * 0.2, black);
        }
        Face::Dead => {
            let k: f32 = r * 0.16;
            for e in [eye_l, eye_r] {
                p.line_segment([e + egui::vec2(-k, -k), e + egui::vec2(k, k)], line);
                p.line_segment([e + egui::vec2(-k, k), e + egui::vec2(k, -k)], line);
            }
            p.add(curve(false));
        }
        Face::Cool => {
            let y0: f32 = c.y - r * 0.42;
            let y1: f32 = c.y - r * 0.02;
            p.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(c.x - r * 0.75, y0),
                    egui::pos2(c.x - r * 0.08, y1),
                ),
                2.0,
                black,
            );
            p.rect_filled(
                egui::Rect::from_min_max(
                    egui::pos2(c.x + r * 0.08, y0),
                    egui::pos2(c.x + r * 0.75, y1),
                ),
                2.0,
                black,
            );
            p.line_segment(
                [
                    egui::pos2(c.x - r * 0.1, y0 + r * 0.1),
                    egui::pos2(c.x + r * 0.1, y0 + r * 0.1),
                ],
                line,
            );
            p.add(curve(true));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn seven_segment_masks_cover_all_digits_and_minus() {
        assert_eq!(SEG_MASKS.len(), 11);
        assert_eq!(SEG_MASKS[8], 0x7F, "8 lights every segment");
        assert_eq!(SEG_MASKS[10], 0x40, "minus is the middle segment only");
    }
}
