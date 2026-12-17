use eframe::egui::Color32;

pub const SUBSTEPS: usize = 8;
pub const BALL_RESTITUTION: f32 = 0.94;
pub const RAIL_RESTITUTION: f32 = 0.82;
pub const JAW_RESTITUTION: f32 = 0.78;
pub const ROLLING_DAMPING: f32 = 0.992;
pub const LINEAR_FRICTION: f32 = 28.0;
pub const STOP_SPEED: f32 = 6.5;
pub const MAX_SHOT_SPEED: f32 = 1850.0;
pub const MIN_SHOT_SPEED: f32 = 140.0;
pub const POCKET_ANIM_DURATION: f32 = 0.24;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vec2 {
    pub x: f32,
    pub y: f32,
}

impl Vec2 {
    pub const ZERO: Self = Self { x: 0.0, y: 0.0 };

    pub fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

#[derive(Debug, Clone)]
pub struct Ball {
    pub id: String,
    pub label: String,
    pub is_cue_ball: bool,
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub radius: f32,
    pub mass: f32,
    pub color: Color32,
    pub stripe: bool,
    pub number: Option<u8>,
    pub tag: Option<String>,
    pub icon_key: Option<String>,
    pub spin_angle: f32,
    pub pocketed: bool,
    pub pocketing: bool,
    pub pocket_progress: f32,
    pub pocket_target: Option<Vec2>,
}

#[derive(Debug, Clone, Copy)]
pub struct Pocket {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct JawBumper {
    pub x: f32,
    pub y: f32,
    pub radius: f32,
}

#[derive(Debug, Clone)]
pub struct TableConfig {
    pub width: f32,
    pub height: f32,
    pub rail_thickness: f32,
    pub play_left: f32,
    pub play_right: f32,
    pub play_top: f32,
    pub play_bottom: f32,
    pub ball_radius: f32,
    pub pockets: [Pocket; 6],
    pub jaws: [JawBumper; 4],
}

#[derive(Debug, Clone)]
pub enum PhysicsEvent {
    BallCollision { impact_speed: f32 },
    RailCollision { impact_speed: f32 },
    Pocketed { ball_index: usize, pocket: Pocket },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AimHitType {
    Ball,
    Rail,
    None,
}

#[derive(Debug, Clone)]
pub struct AimPreview {
    pub start: Vec2,
    pub ghost_center: Vec2,
    pub hit_type: AimHitType,
    pub target_ball_center: Option<Vec2>,
    pub target_deflection_end: Option<Vec2>,
    pub cue_deflection_end: Option<Vec2>,
}

pub fn create_table_config(width: f32, height: f32) -> TableConfig {
    let min_dim = width.min(height);
    let ball_radius = (min_dim * 0.024).clamp(16.0, 26.0).round();
    let rail_thickness = (min_dim * 0.009).clamp(8.0, 14.0).round();
    let pocket_radius = (ball_radius * 1.62).round();

    let play_left = rail_thickness;
    let play_right = (width - rail_thickness).max(play_left + 120.0);
    let play_top = rail_thickness;
    let play_bottom = (height - rail_thickness).max(play_top + 120.0);
    let mid_x = (play_left + play_right) * 0.5;

    let corner_inset = pocket_radius * 0.22;
    let side_inset = pocket_radius * 0.30;

    let pockets = [
        Pocket {
            x: play_left + corner_inset,
            y: play_top + corner_inset,
            radius: pocket_radius,
        },
        Pocket {
            x: mid_x,
            y: play_top - side_inset,
            radius: pocket_radius * 0.96,
        },
        Pocket {
            x: play_right - corner_inset,
            y: play_top + corner_inset,
            radius: pocket_radius,
        },
        Pocket {
            x: play_left + corner_inset,
            y: play_bottom - corner_inset,
            radius: pocket_radius,
        },
        Pocket {
            x: mid_x,
            y: play_bottom + side_inset,
            radius: pocket_radius * 0.96,
        },
        Pocket {
            x: play_right - corner_inset,
            y: play_bottom - corner_inset,
            radius: pocket_radius,
        },
    ];

    let mouth_half = pocket_radius * 1.05;
    let jaw_r = (ball_radius * 0.25).max(5.0);
    let jaws = [
        JawBumper {
            x: mid_x - mouth_half,
            y: play_top,
            radius: jaw_r,
        },
        JawBumper {
            x: mid_x + mouth_half,
            y: play_top,
            radius: jaw_r,
        },
        JawBumper {
            x: mid_x - mouth_half,
            y: play_bottom,
            radius: jaw_r,
        },
        JawBumper {
            x: mid_x + mouth_half,
            y: play_bottom,
            radius: jaw_r,
        },
    ];

    TableConfig {
        width,
        height,
        rail_thickness,
        play_left,
        play_right,
        play_top,
        play_bottom,
        ball_radius,
        pockets,
        jaws,
    }
}

pub fn is_near_any_pocket_mouth(x: f32, y: f32, table: &TableConfig) -> bool {
    for p in &table.pockets {
        let dx = x - p.x;
        let dy = y - p.y;
        let mouth_r = p.radius * 1.15;
        if dx * dx + dy * dy < mouth_r * mouth_r {
            return true;
        }
    }
    false
}

pub fn are_all_balls_at_rest(balls: &[Ball]) -> bool {
    for b in balls {
        if b.pocketed {
            continue;
        }
        if b.pocketing || b.vx != 0.0 || b.vy != 0.0 {
            return false;
        }
    }
    true
}

pub fn apply_shot_impulse(cue_ball: &mut Ball, angle: f32, power: f32) {
    let p = power.clamp(0.0, 1.0);
    let eased = 0.28 * p + 0.72 * p * p;
    let speed = MIN_SHOT_SPEED + eased * (MAX_SHOT_SPEED - MIN_SHOT_SPEED);
    cue_ball.vx = angle.cos() * speed;
    cue_ball.vy = angle.sin() * speed;
}

pub fn step_physics(balls: &mut [Ball], table: &TableConfig, dt: f32) -> Vec<PhysicsEvent> {
    let mut events = Vec::new();
    let clamped_dt = dt.clamp(0.0, 0.05);
    if clamped_dt <= 0.0 {
        return events;
    }
    let sub_dt = clamped_dt / SUBSTEPS as f32;

    // 1. Advance active pocketing animations
    for b in balls.iter_mut() {
        if !b.pocketing || b.pocketed {
            continue;
        }
        b.pocket_progress += clamped_dt / POCKET_ANIM_DURATION;
        if let Some(target) = b.pocket_target {
            let lerp = (clamped_dt * 14.0).min(1.0);
            b.x += (target.x - b.x) * lerp;
            b.y += (target.y - b.y) * lerp;
        }
        b.spin_angle += clamped_dt * 12.0;
        if b.pocket_progress >= 1.0 {
            b.pocket_progress = 1.0;
            b.pocketing = false;
            b.pocketed = true;
            b.vx = 0.0;
            b.vy = 0.0;
        }
    }

    // 2. Sub-stepped integration & collision resolution
    for _ in 0..SUBSTEPS {
        // Position integration
        for b in balls.iter_mut() {
            if b.pocketed || b.pocketing {
                continue;
            }
            b.x += b.vx * sub_dt;
            b.y += b.vy * sub_dt;
            let speed = b.vx.hypot(b.vy);
            if speed > 0.0 {
                b.spin_angle += (speed * sub_dt) / b.radius.max(1.0);
            }
        }

        // Pocket capture check
        for (idx, b) in balls.iter_mut().enumerate() {
            if b.pocketed || b.pocketing {
                continue;
            }
            for &pocket in &table.pockets {
                let dx = b.x - pocket.x;
                let dy = b.y - pocket.y;
                let capture_r = pocket.radius * 0.94;
                if dx * dx + dy * dy <= capture_r * capture_r {
                    b.pocketing = true;
                    b.pocket_progress = 0.0;
                    b.pocket_target = Some(Vec2::new(pocket.x, pocket.y));
                    b.vx *= 0.25;
                    b.vy *= 0.25;
                    events.push(PhysicsEvent::Pocketed {
                        ball_index: idx,
                        pocket,
                    });
                    break;
                }
            }
        }

        // Jaw bumper collisions
        for b in balls.iter_mut() {
            if b.pocketed || b.pocketing {
                continue;
            }
            for jaw in &table.jaws {
                let dx = b.x - jaw.x;
                let dy = b.y - jaw.y;
                let min_dist = b.radius + jaw.radius;
                let dist_sq = dx * dx + dy * dy;
                if dist_sq < min_dist * min_dist && dist_sq > 1e-8 {
                    let dist = dist_sq.sqrt();
                    let nx = dx / dist;
                    let ny = dy / dist;
                    let overlap = min_dist - dist;
                    b.x += nx * overlap;
                    b.y += ny * overlap;

                    let vn = b.vx * nx + b.vy * ny;
                    if vn < 0.0 {
                        let impulse = -(1.0 + JAW_RESTITUTION) * vn;
                        b.vx += impulse * nx;
                        b.vy += impulse * ny;
                        events.push(PhysicsEvent::RailCollision {
                            impact_speed: -vn,
                        });
                    }
                }
            }
        }

        // Rail collisions (open at pocket mouths)
        for b in balls.iter_mut() {
            if b.pocketed || b.pocketing {
                continue;
            }
            if is_near_any_pocket_mouth(b.x, b.y, table) {
                continue;
            }

            let min_x = table.play_left + b.radius;
            let max_x = table.play_right - b.radius;
            let min_y = table.play_top + b.radius;
            let max_y = table.play_bottom - b.radius;

            if b.x < min_x {
                b.x = min_x;
                if b.vx < 0.0 {
                    let impact = b.vx.abs();
                    b.vx = -b.vx * RAIL_RESTITUTION;
                    events.push(PhysicsEvent::RailCollision {
                        impact_speed: impact,
                    });
                }
            } else if b.x > max_x {
                b.x = max_x;
                if b.vx > 0.0 {
                    let impact = b.vx.abs();
                    b.vx = -b.vx * RAIL_RESTITUTION;
                    events.push(PhysicsEvent::RailCollision {
                        impact_speed: impact,
                    });
                }
            }

            if b.y < min_y {
                b.y = min_y;
                if b.vy < 0.0 {
                    let impact = b.vy.abs();
                    b.vy = -b.vy * RAIL_RESTITUTION;
                    events.push(PhysicsEvent::RailCollision {
                        impact_speed: impact,
                    });
                }
            } else if b.y > max_y {
                b.y = max_y;
                if b.vy > 0.0 {
                    let impact = b.vy.abs();
                    b.vy = -b.vy * RAIL_RESTITUTION;
                    events.push(PhysicsEvent::RailCollision {
                        impact_speed: impact,
                    });
                }
            }
        }

        // Ball-ball elastic collisions
        let len = balls.len();
        for i in 0..len {
            if balls[i].pocketed || balls[i].pocketing {
                continue;
            }
            for j in (i + 1)..len {
                if balls[j].pocketed || balls[j].pocketing {
                    continue;
                }
                let (left, right) = balls.split_at_mut(j);
                let a = &mut left[i];
                let b = &mut right[0];

                let dx = b.x - a.x;
                let dy = b.y - a.y;
                let min_dist = a.radius + b.radius;
                let dist_sq = dx * dx + dy * dy;

                if dist_sq < min_dist * min_dist {
                    let dist = dist_sq.sqrt().max(0.0001);
                    let nx = dx / dist;
                    let ny = dy / dist;

                    let inv_mass_a = 1.0 / a.mass;
                    let inv_mass_b = 1.0 / b.mass;
                    let inv_mass_sum = inv_mass_a + inv_mass_b;
                    let overlap = min_dist - dist;

                    a.x -= nx * overlap * (inv_mass_a / inv_mass_sum);
                    a.y -= ny * overlap * (inv_mass_a / inv_mass_sum);
                    b.x += nx * overlap * (inv_mass_b / inv_mass_sum);
                    b.y += ny * overlap * (inv_mass_b / inv_mass_sum);

                    let rvx = b.vx - a.vx;
                    let rvy = b.vy - a.vy;
                    let vel_along_normal = rvx * nx + rvy * ny;

                    if vel_along_normal < 0.0 {
                        let impulse =
                            (-(1.0 + BALL_RESTITUTION) * vel_along_normal) / inv_mass_sum;
                        let ix = impulse * nx;
                        let iy = impulse * ny;
                        a.vx -= ix * inv_mass_a;
                        a.vy -= iy * inv_mass_a;
                        b.vx += ix * inv_mass_b;
                        b.vy += iy * inv_mass_b;

                        events.push(PhysicsEvent::BallCollision {
                            impact_speed: -vel_along_normal,
                        });
                    }
                }
            }
        }
    }

    // 3. Two-stage rolling + linear stop friction
    let damping = ROLLING_DAMPING.powf(clamped_dt * 60.0);
    for b in balls.iter_mut() {
        if b.pocketed || b.pocketing {
            continue;
        }
        let speed = b.vx.hypot(b.vy);
        if speed == 0.0 {
            continue;
        }
        let new_speed = speed * damping - LINEAR_FRICTION * clamped_dt;
        if new_speed <= STOP_SPEED {
            b.vx = 0.0;
            b.vy = 0.0;
        } else {
            let ratio = new_speed / speed;
            b.vx *= ratio;
            b.vy *= ratio;
        }
    }

    events
}

pub fn compute_aim_preview(
    cue_ball: &Ball,
    balls: &[Ball],
    table: &TableConfig,
    aim_angle: f32,
) -> AimPreview {
    let dir_x = aim_angle.cos();
    let dir_y = aim_angle.sin();

    let mut best_t = f32::INFINITY;
    let mut hit_type = AimHitType::None;
    let mut hit_ball_idx: Option<usize> = None;
    let mut rail_normal: Option<Vec2> = None;

    let min_x = table.play_left + cue_ball.radius;
    let max_x = table.play_right - cue_ball.radius;
    let min_y = table.play_top + cue_ball.radius;
    let max_y = table.play_bottom - cue_ball.radius;

    if dir_x < -1e-6 {
        let t = (min_x - cue_ball.x) / dir_x;
        if t > 0.0 && t < best_t {
            best_t = t;
            hit_type = AimHitType::Rail;
            rail_normal = Some(Vec2::new(1.0, 0.0));
        }
    } else if dir_x > 1e-6 {
        let t = (max_x - cue_ball.x) / dir_x;
        if t > 0.0 && t < best_t {
            best_t = t;
            hit_type = AimHitType::Rail;
            rail_normal = Some(Vec2::new(-1.0, 0.0));
        }
    }

    if dir_y < -1e-6 {
        let t = (min_y - cue_ball.y) / dir_y;
        if t > 0.0 && t < best_t {
            best_t = t;
            hit_type = AimHitType::Rail;
            rail_normal = Some(Vec2::new(0.0, 1.0));
        }
    } else if dir_y > 1e-6 {
        let t = (max_y - cue_ball.y) / dir_y;
        if t > 0.0 && t < best_t {
            best_t = t;
            hit_type = AimHitType::Rail;
            rail_normal = Some(Vec2::new(0.0, -1.0));
        }
    }

    for (idx, other) in balls.iter().enumerate() {
        if other.id == cue_ball.id || other.pocketed || other.pocketing {
            continue;
        }
        let oc_x = cue_ball.x - other.x;
        let oc_y = cue_ball.y - other.y;
        let sum_r = cue_ball.radius + other.radius;

        let b = oc_x * dir_x + oc_y * dir_y;
        if b >= 0.0 {
            continue;
        }
        let c = oc_x * oc_x + oc_y * oc_y - sum_r * sum_r;
        let disc = b * b - c;
        if disc < 0.0 {
            continue;
        }

        let t = -b - disc.sqrt();
        if t >= 0.0 && t < best_t {
            best_t = t;
            hit_type = AimHitType::Ball;
            hit_ball_idx = Some(idx);
            rail_normal = None;
        }
    }

    if !best_t.is_finite() {
        return AimPreview {
            start: Vec2::new(cue_ball.x, cue_ball.y),
            ghost_center: Vec2::new(cue_ball.x + dir_x * 400.0, cue_ball.y + dir_y * 400.0),
            hit_type: AimHitType::None,
            target_ball_center: None,
            target_deflection_end: None,
            cue_deflection_end: None,
        };
    }

    let ghost_center = Vec2::new(cue_ball.x + dir_x * best_t, cue_ball.y + dir_y * best_t);

    if hit_type == AimHitType::Ball {
        if let Some(idx) = hit_ball_idx {
            let target = &balls[idx];
            let nx = target.x - ghost_center.x;
            let ny = target.y - ghost_center.y;
            let n_len = nx.hypot(ny).max(1e-5);
            let unx = nx / n_len;
            let uny = ny / n_len;

            let target_deflection_end = Vec2::new(target.x + unx * 145.0, target.y + uny * 145.0);

            let dot = dir_x * unx + dir_y * uny;
            let tx = dir_x - dot * unx;
            let ty = dir_y - dot * uny;
            let t_len = tx.hypot(ty);
            let cue_deflection_end = if t_len > 0.08 {
                let len = 75.0 * t_len.clamp(0.25, 1.0);
                Some(Vec2::new(
                    ghost_center.x + (tx / t_len) * len,
                    ghost_center.y + (ty / t_len) * len,
                ))
            } else {
                None
            };

            return AimPreview {
                start: Vec2::new(cue_ball.x, cue_ball.y),
                ghost_center,
                hit_type: AimHitType::Ball,
                target_ball_center: Some(Vec2::new(target.x, target.y)),
                target_deflection_end: Some(target_deflection_end),
                cue_deflection_end,
            };
        }
    }

    if hit_type == AimHitType::Rail {
        if let Some(n) = rail_normal {
            let dot = dir_x * n.x + dir_y * n.y;
            let rx = dir_x - 2.0 * dot * n.x;
            let ry = dir_y - 2.0 * dot * n.y;
            return AimPreview {
                start: Vec2::new(cue_ball.x, cue_ball.y),
                ghost_center,
                hit_type: AimHitType::Rail,
                target_ball_center: None,
                target_deflection_end: None,
                cue_deflection_end: Some(Vec2::new(
                    ghost_center.x + rx * 110.0,
                    ghost_center.y + ry * 110.0,
                )),
            };
        }
    }

    AimPreview {
        start: Vec2::new(cue_ball.x, cue_ball.y),
        ghost_center,
        hit_type: AimHitType::None,
        target_ball_center: None,
        target_deflection_end: None,
        cue_deflection_end: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn make_ball(id: &str, x: f32, y: f32, vx: f32, vy: f32, radius: f32) -> Ball {
        Ball {
            id: id.to_string(),
            label: id.to_string(),
            is_cue_ball: id == "cue",
            x,
            y,
            vx,
            vy,
            radius,
            mass: 1.0,
            color: Color32::WHITE,
            stripe: false,
            number: None,
            tag: None,
            icon_key: None,
            spin_angle: 0.0,
            pocketed: false,
            pocketing: false,
            pocket_progress: 0.0,
            pocket_target: None,
        }
    }

    #[test]
    fn head_on_collision_transfers_momentum() {
        let table = create_table_config(1280.0, 720.0);
        let r = table.ball_radius;
        let mut balls = vec![
            make_ball("cue", 400.0, 360.0, 600.0, 0.0, r),
            make_ball("obj", 400.0 + r * 2.0 + 10.0, 360.0, 0.0, 0.0, r),
        ];

        let mut hit_count = 0;
        for _ in 0..20 {
            let events = step_physics(&mut balls, &table, 1.0 / 60.0);
            for e in events {
                if matches!(e, PhysicsEvent::BallCollision { .. }) {
                    hit_count += 1;
                }
            }
        }

        assert!(hit_count >= 1, "expected at least one ball-ball collision");
        assert!(
            balls[1].vx > 450.0,
            "object ball should gain forward speed, got {}",
            balls[1].vx
        );
        assert!(
            balls[0].vx < 100.0,
            "cue ball should nearly stop on head-on equal-mass collision, got {}",
            balls[0].vx
        );
    }

    #[test]
    fn high_speed_ball_does_not_tunnel_through_rail() {
        let table = create_table_config(1280.0, 720.0);
        let r = table.ball_radius;
        let mut balls = vec![make_ball("cue", 640.0, 360.0, 0.0, -1800.0, r)];

        // Move toward top-left away from middle pocket; 20 frames (~0.33s) hits top rail once
        balls[0].x = 320.0;
        let mut bounced = false;
        for _ in 0..20 {
            let events = step_physics(&mut balls, &table, 1.0 / 60.0);
            if events
                .iter()
                .any(|e| matches!(e, PhysicsEvent::RailCollision { .. }))
            {
                bounced = true;
            }
            assert!(
                balls[0].y >= table.play_top + r - 1.0,
                "ball tunneled past top rail: y={}",
                balls[0].y
            );
        }
        assert!(bounced, "ball should bounce off top rail");
        assert!(balls[0].vy > 0.0, "ball vy should reverse downward");
    }

    #[test]
    fn ball_entering_corner_pocket_gets_pocketed() {
        let table = create_table_config(1280.0, 720.0);
        let p = table.pockets[0]; // top-left corner
        let mut balls = vec![make_ball("obj", p.x + 80.0, p.y + 80.0, -420.0, -420.0, table.ball_radius)];

        let mut pocket_event = false;
        for _ in 0..90 {
            let events = step_physics(&mut balls, &table, 1.0 / 60.0);
            if events
                .iter()
                .any(|e| matches!(e, PhysicsEvent::Pocketed { .. }))
            {
                pocket_event = true;
            }
        }

        assert!(pocket_event, "expected pocketed event");
        assert!(balls[0].pocketed, "ball should finish pocketing animation");
    }

    #[test]
    fn rolling_ball_eventually_stops_cleanly() {
        let table = create_table_config(1280.0, 720.0);
        let mut balls = vec![make_ball("cue", 300.0, 360.0, 120.0, 0.0, table.ball_radius)];
        for _ in 0..300 {
            step_physics(&mut balls, &table, 1.0 / 60.0);
        }
        assert!(are_all_balls_at_rest(&balls));
    }

    #[test]
    fn aim_preview_detects_object_ball_and_deflection() {
        let table = create_table_config(1280.0, 720.0);
        let r = table.ball_radius;
        let balls = vec![
            make_ball("cue", 300.0, 360.0, 0.0, 0.0, r),
            make_ball("obj", 600.0, 360.0, 0.0, 0.0, r),
        ];

        let preview = compute_aim_preview(&balls[0], &balls, &table, 0.0);
        assert_eq!(preview.hit_type, AimHitType::Ball);
        assert!((preview.ghost_center.x - (600.0 - 2.0 * r)).abs() < 0.5);
        assert!(preview.target_deflection_end.is_some());
    }
}
