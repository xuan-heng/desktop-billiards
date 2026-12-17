use crate::cue::{CuePhase, CueSnapshot};
use crate::physics::{AimHitType, AimPreview, Ball, TableConfig, Vec2};
use eframe::egui::{self, Align2, Color32, FontId, Painter, Pos2, Rect, Stroke, TextureHandle};
use std::collections::HashMap;
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackgroundMode {
    LiveDesktop,
    Transparent,
    Wallpaper,
    Felt,
}

impl BackgroundMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::LiveDesktop => "当前桌面",
            Self::Transparent => "真透明穿透",
            Self::Wallpaper => "系统壁纸",
            Self::Felt => "绿呢台桌",
        }
    }
}

#[derive(Debug, Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: Color32,
    pub size: f32,
}

#[derive(Debug, Clone)]
pub struct FloatingText {
    pub x: f32,
    pub y: f32,
    pub text: String,
    pub color: Color32,
    pub life: f32,
    pub max_life: f32,
}

pub fn draw_table(
    painter: &Painter,
    rect: Rect,
    table: &TableConfig,
    bg_mode: BackgroundMode,
    live_screen: Option<&TextureHandle>,
    wallpaper: Option<&TextureHandle>,
) {
    match bg_mode {
        BackgroundMode::LiveDesktop => {
            // Render the captured 1:1 live desktop seamlessly edge-to-edge with zero "window" chrome
            if let Some(tex) = live_screen {
                painter.image(
                    tex.id(),
                    rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::WHITE,
                );
            } else if let Some(tex) = wallpaper {
                let uv = compute_cover_uv(tex.size_vec2(), rect.size());
                painter.image(tex.id(), rect, uv, Color32::WHITE);
            }
            // Ultra-subtle edge cushion line so it feels like playing directly on the screen
            draw_subtle_edge_guide(painter, table);
        }
        BackgroundMode::Transparent => {
            // Leave center completely transparent so live desktop/windows shine through
            draw_subtle_edge_guide(painter, table);
        }
        BackgroundMode::Wallpaper => {
            if let Some(tex) = wallpaper {
                let uv = compute_cover_uv(tex.size_vec2(), rect.size());
                painter.image(tex.id(), rect, uv, Color32::WHITE);
                // Subtle vignette tint so balls & aim lines stand out cleanly
                painter.rect_filled(rect, 0.0, Color32::from_rgba_unmultiplied(10, 14, 22, 55));
            } else {
                painter.rect_filled(rect, 0.0, Color32::from_rgb(18, 24, 38));
            }
            draw_rails(painter, rect, table, false);
        }
        BackgroundMode::Felt => {
            painter.rect_filled(rect, 0.0, Color32::from_rgb(13, 86, 54));
            let play_rect = Rect::from_min_max(
                Pos2::new(table.play_left, table.play_top),
                Pos2::new(table.play_right, table.play_bottom),
            );
            painter.rect_filled(play_rect, 8.0, Color32::from_rgb(17, 108, 68));

            // Baulk line & break spot
            let baulk_x = table.play_left + (table.play_right - table.play_left) * 0.25;
            painter.line_segment(
                [
                    Pos2::new(baulk_x, table.play_top + 10.0),
                    Pos2::new(baulk_x, table.play_bottom - 10.0),
                ],
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 42)),
            );
            let rack_x = table.play_left + (table.play_right - table.play_left) * 0.68;
            let mid_y = (table.play_top + table.play_bottom) * 0.5;
            painter.circle_filled(
                Pos2::new(rack_x, mid_y),
                4.0,
                Color32::from_rgba_unmultiplied(255, 255, 255, 70),
            );

            draw_rails(painter, rect, table, false);
        }
    }

    // Draw the 6 pockets on top of rails
    for pocket in &table.pockets {
        let center = Pos2::new(pocket.x, pocket.y);
        // Metallic outer rim
        painter.circle_filled(
            center,
            pocket.radius + 5.0,
            Color32::from_rgba_unmultiplied(212, 168, 83, 210),
        );
        // Dark pocket rim bevel
        painter.circle_filled(
            center,
            pocket.radius + 1.5,
            Color32::from_rgba_unmultiplied(30, 24, 18, 245),
        );
        // Deep dark hole interior
        painter.circle_filled(center, pocket.radius * 0.90, Color32::from_rgb(7, 9, 13));
        // Subtle inner rim highlight
        painter.circle_stroke(
            center,
            pocket.radius * 0.92,
            Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 28)),
        );
    }

    // Subtle jaw bumper indicators around side pockets
    for jaw in &table.jaws {
        painter.circle_filled(
            Pos2::new(jaw.x, jaw.y),
            jaw.radius * 0.8,
            Color32::from_rgba_unmultiplied(212, 168, 83, 120),
        );
    }
}

fn draw_subtle_edge_guide(painter: &Painter, table: &TableConfig) {
    let inner = Rect::from_min_max(
        Pos2::new(table.play_left, table.play_top),
        Pos2::new(table.play_right, table.play_bottom),
    );
    painter.rect_stroke(
        inner,
        4.0,
        Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(56, 189, 248, 70)),
        egui::StrokeKind::Inside,
    );
}

fn draw_rails(painter: &Painter, rect: Rect, table: &TableConfig, transparent_mode: bool) {
    let t = table.rail_thickness;
    let rail_color = if transparent_mode {
        Color32::from_rgba_unmultiplied(28, 20, 16, 175)
    } else {
        Color32::from_rgb(56, 33, 21)
    };
    let cushion_color = if transparent_mode {
        Color32::from_rgba_unmultiplied(56, 189, 248, 120)
    } else {
        Color32::from_rgb(16, 128, 78)
    };

    // Four outer rail bars
    painter.rect_filled(
        Rect::from_min_max(rect.min, Pos2::new(rect.max.x, table.play_top)),
        0.0,
        rail_color,
    );
    painter.rect_filled(
        Rect::from_min_max(Pos2::new(rect.min.x, table.play_bottom), rect.max),
        0.0,
        rail_color,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(rect.min.x, table.play_top),
            Pos2::new(table.play_left, table.play_bottom),
        ),
        0.0,
        rail_color,
    );
    painter.rect_filled(
        Rect::from_min_max(
            Pos2::new(table.play_right, table.play_top),
            Pos2::new(rect.max.x, table.play_bottom),
        ),
        0.0,
        rail_color,
    );

    // Inner cushion accent line
    let inner = Rect::from_min_max(
        Pos2::new(table.play_left, table.play_top),
        Pos2::new(table.play_right, table.play_bottom),
    );
    painter.rect_stroke(
        inner,
        4.0,
        Stroke::new((t * 0.16).max(2.0), cushion_color),
        egui::StrokeKind::Inside,
    );
}

fn compute_cover_uv(tex_size: egui::Vec2, rect_size: egui::Vec2) -> Rect {
    if tex_size.x <= 0.0 || tex_size.y <= 0.0 || rect_size.x <= 0.0 || rect_size.y <= 0.0 {
        return Rect::from_min_max(Pos2::new(0.0, 0.0), Pos2::new(1.0, 1.0));
    }
    let tex_aspect = tex_size.x / tex_size.y;
    let rect_aspect = rect_size.x / rect_size.y;
    if tex_aspect > rect_aspect {
        let visible_w = rect_aspect / tex_aspect;
        let pad = (1.0 - visible_w) * 0.5;
        Rect::from_min_max(Pos2::new(pad, 0.0), Pos2::new(1.0 - pad, 1.0))
    } else {
        let visible_h = tex_aspect / rect_aspect;
        let pad = (1.0 - visible_h) * 0.5;
        Rect::from_min_max(Pos2::new(0.0, pad), Pos2::new(1.0, 1.0 - pad))
    }
}

pub fn draw_balls(
    painter: &Painter,
    balls: &[Ball],
    textures: &HashMap<String, TextureHandle>,
    hover_pos: Option<Pos2>,
) {
    let mut hovered_ball: Option<&Ball> = None;

    for ball in balls {
        if ball.pocketed {
            continue;
        }
        let scale = if ball.pocketing {
            (1.0 - ball.pocket_progress * 0.72).max(0.15)
        } else {
            1.0
        };
        let alpha_factor = if ball.pocketing {
            (1.0 - ball.pocket_progress * 0.85).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let r = ball.radius * scale;
        let center = Pos2::new(ball.x, ball.y);

        if !ball.pocketing {
            if let Some(hp) = hover_pos {
                if (hp.x - ball.x).hypot(hp.y - ball.y) <= ball.radius * 1.15 {
                    hovered_ball = Some(ball);
                }
            }
        }

        // Drop shadow
        let shadow_alpha = (115.0 * alpha_factor) as u8;
        painter.circle_filled(
            Pos2::new(center.x + 3.5 * scale, center.y + 5.0 * scale),
            r * 1.02,
            Color32::from_rgba_unmultiplied(0, 0, 0, shadow_alpha),
        );

        let a_u8 = (255.0 * alpha_factor) as u8;

        if ball.is_cue_ball {
            // Pearl-white cue ball
            painter.circle_filled(center, r, Color32::from_rgba_unmultiplied(245, 248, 252, a_u8));
            painter.circle_stroke(
                center,
                r,
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(180, 192, 210, a_u8)),
            );
            // Rotating red training dot to convey rolling motion
            let dot_x = center.x + ball.spin_angle.cos() * r * 0.42;
            let dot_y = center.y + ball.spin_angle.sin() * r * 0.42;
            painter.circle_filled(
                Pos2::new(dot_x, dot_y),
                r * 0.16,
                Color32::from_rgba_unmultiplied(220, 38, 38, a_u8),
            );
        } else if let Some(icon_key) = &ball.icon_key {
            // Real desktop / installed app icon ball!
            painter.circle_filled(
                center,
                r,
                Color32::from_rgba_unmultiplied(24, 30, 44, (230.0 * alpha_factor) as u8),
            );
            if let Some(tex) = textures.get(icon_key) {
                let icon_half = r * 0.72;
                let img_rect = Rect::from_center_size(center, egui::vec2(icon_half * 2.0, icon_half * 2.0));
                painter.image(
                    tex.id(),
                    img_rect,
                    Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, a_u8),
                );
            }
            // Glossy colored outer sphere rim
            let rim = Color32::from_rgba_unmultiplied(ball.color.r(), ball.color.g(), ball.color.b(), a_u8);
            painter.circle_stroke(center, r, Stroke::new(2.4 * scale, rim));
        } else if let Some(num) = ball.number {
            // Classic 8-ball solid or stripe
            let c = Color32::from_rgba_unmultiplied(ball.color.r(), ball.color.g(), ball.color.b(), a_u8);
            if ball.stripe {
                painter.circle_filled(center, r, Color32::from_rgba_unmultiplied(248, 250, 252, a_u8));
                let stripe_rect = Rect::from_center_size(center, egui::vec2(r * 1.88, r * 1.05));
                painter.rect_filled(stripe_rect, r * 0.35, c);
                painter.circle_stroke(center, r, Stroke::new(1.6_f32, Color32::from_rgba_unmultiplied(226, 232, 240, a_u8)));
            } else {
                painter.circle_filled(center, r, c);
            }
            // White number disk
            painter.circle_filled(
                center,
                r * 0.48,
                Color32::from_rgba_unmultiplied(252, 252, 252, a_u8),
            );
            painter.text(
                center,
                Align2::CENTER_CENTER,
                num.to_string(),
                FontId::proportional((r * 0.62).max(9.0)),
                Color32::from_rgba_unmultiplied(15, 23, 42, a_u8),
            );
        } else {
            // Stress-relief Bug ball or Fallback File badge ball
            let c = Color32::from_rgba_unmultiplied(ball.color.r(), ball.color.g(), ball.color.b(), a_u8);
            painter.circle_filled(center, r, c);
            painter.circle_filled(
                center,
                r * 0.80,
                Color32::from_rgba_unmultiplied(15, 23, 42, (95.0 * alpha_factor) as u8),
            );
            painter.circle_stroke(
                center,
                r,
                Stroke::new(2.0 * scale, Color32::from_rgba_unmultiplied(255, 255, 255, (180.0 * alpha_factor) as u8)),
            );
            if let Some(tag) = &ball.tag {
                let short: String = tag.chars().take(4).collect();
                painter.text(
                    center,
                    Align2::CENTER_CENTER,
                    short,
                    FontId::proportional((r * 0.56).max(9.0)),
                    Color32::from_rgba_unmultiplied(255, 255, 255, a_u8),
                );
            }
        }

        // Specular 3D glass highlight (top-left crescent)
        painter.circle_filled(
            Pos2::new(center.x - r * 0.30, center.y - r * 0.32),
            r * 0.24,
            Color32::from_rgba_unmultiplied(255, 255, 255, (92.0 * alpha_factor) as u8),
        );
    }

    // Hover name pill above inspected icon ball
    if let Some(ball) = hovered_ball {
        if !ball.is_cue_ball {
            let pill_pos = Pos2::new(ball.x, ball.y - ball.radius - 16.0);
            let galley = painter.layout_no_wrap(
                ball.label.clone(),
                FontId::proportional(13.0),
                Color32::WHITE,
            );
            let pad = egui::vec2(10.0, 5.0);
            let pill_rect = Rect::from_center_size(pill_pos, galley.size() + pad * 2.0);
            painter.rect_filled(
                pill_rect,
                8.0,
                Color32::from_rgba_unmultiplied(15, 23, 42, 225),
            );
            painter.rect_stroke(
                pill_rect,
                8.0,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 45)),
                egui::StrokeKind::Inside,
            );
            painter.galley(pill_rect.min + pad, galley, Color32::WHITE);
        }
    }
}

pub fn draw_aim_and_cue(
    painter: &Painter,
    cue_ball: &Ball,
    cue: &CueSnapshot,
    preview: &AimPreview,
) {
    if cue.phase == CuePhase::Hidden {
        return;
    }

    let show_aim = matches!(
        cue.phase,
        CuePhase::Aiming | CuePhase::Pulling | CuePhase::Charging
    );

    if show_aim {
        // Primary dashed aim line from cue ball to ghost center
        draw_dashed_line(
            painter,
            Pos2::new(preview.start.x, preview.start.y),
            Pos2::new(preview.ghost_center.x, preview.ghost_center.y),
            10.0,
            6.0,
            Stroke::new(2.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 195)),
        );

        // Ghost ball circle at collision point
        let ghost_pos = Pos2::new(preview.ghost_center.x, preview.ghost_center.y);
        if preview.hit_type != AimHitType::None {
            painter.circle_stroke(
                ghost_pos,
                cue_ball.radius,
                Stroke::new(1.6_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 130)),
            );
            painter.circle_filled(
                ghost_pos,
                3.0,
                Color32::from_rgba_unmultiplied(56, 189, 248, 220),
            );
        }

        // Target ball deflection guide
        if let (Some(target), Some(end)) = (preview.target_ball_center, preview.target_deflection_end) {
            painter.line_segment(
                [Pos2::new(target.x, target.y), Pos2::new(end.x, end.y)],
                Stroke::new(2.4_f32, Color32::from_rgba_unmultiplied(56, 189, 248, 215)),
            );
            painter.circle_filled(
                Pos2::new(end.x, end.y),
                3.2,
                Color32::from_rgba_unmultiplied(56, 189, 248, 230),
            );
        }

        // Cue ball tangent / rail bounce hint
        if let Some(end) = preview.cue_deflection_end {
            draw_dashed_line(
                painter,
                ghost_pos,
                Pos2::new(end.x, end.y),
                6.0,
                5.0,
                Stroke::new(1.5_f32, Color32::from_rgba_unmultiplied(251, 191, 36, 165)),
            );
        }
    }

    // Draw segmented pool cue stick behind the cue ball
    let dir_x = cue.aim_angle.cos();
    let dir_y = cue.aim_angle.sin();
    let tip_dist = cue_ball.radius + 9.0 + cue.pullback_offset;
    let cue_len = 310.0;

    let pt = |dist: f32| Pos2::new(cue_ball.x - dir_x * dist, cue_ball.y - dir_y * dist);

    // Shadow beneath cue stick
    let shadow_offset = egui::vec2(4.0, 6.0);
    painter.line_segment(
        [pt(tip_dist) + shadow_offset, pt(tip_dist + cue_len) + shadow_offset],
        Stroke::new(9.5_f32, Color32::from_rgba_unmultiplied(0, 0, 0, 75)),
    );

    // 1. Blue chalk leather tip
    painter.line_segment(
        [pt(tip_dist), pt(tip_dist + 6.0)],
        Stroke::new(6.0_f32, Color32::from_rgb(56, 189, 248)),
    );
    // 2. White ferrule
    painter.line_segment(
        [pt(tip_dist + 6.0), pt(tip_dist + 16.0)],
        Stroke::new(6.4_f32, Color32::from_rgb(241, 245, 249)),
    );
    // 3. Maple wood shaft
    painter.line_segment(
        [pt(tip_dist + 16.0), pt(tip_dist + 175.0)],
        Stroke::new(7.4_f32, Color32::from_rgb(228, 193, 138)),
    );
    // 4. Gold joint ring
    painter.line_segment(
        [pt(tip_dist + 175.0), pt(tip_dist + 184.0)],
        Stroke::new(8.8_f32, Color32::from_rgb(234, 179, 8)),
    );
    // 5. Dark walnut grip butt
    painter.line_segment(
        [pt(tip_dist + 184.0), pt(tip_dist + cue_len)],
        Stroke::new(10.5_f32, Color32::from_rgb(68, 38, 24)),
    );
    // 6. Rubber bumper cap
    painter.line_segment(
        [pt(tip_dist + cue_len), pt(tip_dist + cue_len + 8.0)],
        Stroke::new(10.8_f32, Color32::from_rgb(24, 24, 27)),
    );

    // Power gauge arc & numeric readout while pulling/charging
    if matches!(cue.phase, CuePhase::Pulling | CuePhase::Charging) {
        draw_power_arc(painter, Pos2::new(cue_ball.x, cue_ball.y), cue_ball.radius, cue.power);
    }

    // Subtle precision badge when holding Shift
    if cue.precision_aim && cue.phase == CuePhase::Aiming {
        painter.text(
            Pos2::new(cue_ball.x, cue_ball.y + cue_ball.radius + 20.0),
            Align2::CENTER_CENTER,
            "精细瞄准 (Shift)",
            FontId::proportional(12.0),
            Color32::from_rgb(56, 189, 248),
        );
    }
}

fn draw_power_arc(painter: &Painter, center: Pos2, ball_r: f32, power: f32) {
    let arc_r = ball_r + 16.0;
    let start_angle = -PI * 0.75;
    let total_sweep = PI * 1.5;
    let steps = 36;

    // Background track
    let bg_pts: Vec<Pos2> = (0..=steps)
        .map(|i| {
            let a = start_angle + total_sweep * (i as f32 / steps as f32);
            Pos2::new(center.x + a.cos() * arc_r, center.y + a.sin() * arc_r)
        })
        .collect();
    painter.add(egui::Shape::line(
        bg_pts,
        Stroke::new(5.0_f32, Color32::from_rgba_unmultiplied(15, 23, 42, 170)),
    ));

    // Active colored arc
    let color = power_color(power);
    let active_steps = ((steps as f32) * power).round() as usize;
    if active_steps >= 1 {
        let fg_pts: Vec<Pos2> = (0..=active_steps)
            .map(|i| {
                let a = start_angle + total_sweep * (i as f32 / steps as f32);
                Pos2::new(center.x + a.cos() * arc_r, center.y + a.sin() * arc_r)
            })
            .collect();
        painter.add(egui::Shape::line(fg_pts, Stroke::new(5.0_f32, color)));
    }

    // Power % badge below ball
    let pct = format!("{}%", (power * 100.0).round() as u32);
    let badge_pos = Pos2::new(center.x, center.y + arc_r + 14.0);
    let badge_rect = Rect::from_center_size(badge_pos, egui::vec2(52.0, 20.0));
    painter.rect_filled(badge_rect, 6.0, Color32::from_rgba_unmultiplied(15, 23, 42, 220));
    painter.text(
        badge_pos,
        Align2::CENTER_CENTER,
        pct,
        FontId::proportional(12.5),
        color,
    );
}

fn power_color(power: f32) -> Color32 {
    let p = power.clamp(0.0, 1.0);
    if p < 0.5 {
        let t = p * 2.0;
        Color32::from_rgb(
            (34.0 + (250.0 - 34.0) * t) as u8,
            (197.0 + (204.0 - 197.0) * t) as u8,
            (94.0 * (1.0 - t)) as u8,
        )
    } else {
        let t = (p - 0.5) * 2.0;
        Color32::from_rgb(
            (250.0 + (239.0 - 250.0) * t) as u8,
            (204.0 * (1.0 - t) + 68.0 * t) as u8,
            (68.0 * t) as u8,
        )
    }
}

fn draw_dashed_line(
    painter: &Painter,
    start: Pos2,
    end: Pos2,
    dash_len: f32,
    gap_len: f32,
    stroke: Stroke,
) {
    let dx = end.x - start.x;
    let dy = end.y - start.y;
    let dist = dx.hypot(dy);
    if dist < 1.0 {
        return;
    }
    let ux = dx / dist;
    let uy = dy / dist;
    let step = dash_len + gap_len;
    let mut d = 0.0;
    while d < dist {
        let seg_end = (d + dash_len).min(dist);
        painter.line_segment(
            [
                Pos2::new(start.x + ux * d, start.y + uy * d),
                Pos2::new(start.x + ux * seg_end, start.y + uy * seg_end),
            ],
            stroke,
        );
        d += step;
    }
}

pub fn draw_ball_in_hand_ghost(
    painter: &Painter,
    pos: Vec2,
    radius: f32,
    valid: bool,
) {
    let center = Pos2::new(pos.x, pos.y);
    let ring_color = if valid {
        Color32::from_rgb(52, 211, 153)
    } else {
        Color32::from_rgb(239, 68, 68)
    };
    painter.circle_filled(
        center,
        radius,
        Color32::from_rgba_unmultiplied(248, 250, 252, if valid { 185 } else { 95 }),
    );
    painter.circle_stroke(center, radius + 4.0, Stroke::new(2.5_f32, ring_color));
    painter.text(
        Pos2::new(center.x, center.y - radius - 18.0),
        Align2::CENTER_CENTER,
        if valid { "左键放置自由球" } else { "位置重叠，请移动" },
        FontId::proportional(13.0),
        ring_color,
    );
}

pub fn draw_effects(painter: &Painter, particles: &[Particle], texts: &[FloatingText]) {
    for p in particles {
        let t = (p.life / p.max_life).clamp(0.0, 1.0);
        let alpha = (255.0 * (1.0 - t)) as u8;
        let c = Color32::from_rgba_unmultiplied(p.color.r(), p.color.g(), p.color.b(), alpha);
        painter.circle_filled(Pos2::new(p.x, p.y), p.size * (1.0 - t * 0.5), c);
    }

    for ft in texts {
        let t = (ft.life / ft.max_life).clamp(0.0, 1.0);
        let alpha = (255.0 * (1.0 - t * t)) as u8;
        let c = Color32::from_rgba_unmultiplied(ft.color.r(), ft.color.g(), ft.color.b(), alpha);
        painter.text(
            Pos2::new(ft.x, ft.y - t * 38.0),
            Align2::CENTER_CENTER,
            &ft.text,
            FontId::proportional(16.0),
            c,
        );
    }
}
