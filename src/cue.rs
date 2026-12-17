use crate::physics::Vec2;
use std::f32::consts::PI;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CueControlMode {
    Drag,
    Hold,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CuePhase {
    Hidden,
    Aiming,
    Pulling,
    Charging,
    Striking,
}

#[derive(Debug, Clone, Copy)]
pub struct CueSnapshot {
    pub phase: CuePhase,
    pub aim_angle: f32,
    pub power: f32,
    pub pullback_offset: f32,
    pub precision_aim: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct FiredShot {
    pub angle: f32,
    pub power: f32,
}

fn normalize_angle_delta(mut delta: f32) -> f32 {
    while delta > PI {
        delta -= 2.0 * PI;
    }
    while delta < -PI {
        delta += 2.0 * PI;
    }
    delta
}

pub struct CueController {
    mode: CueControlMode,
    phase: CuePhase,
    aim_angle: f32,
    power: f32,
    precision_aim: bool,

    press_origin: Vec2,
    charge_elapsed: f32,

    strike_elapsed: f32,
    strike_start_power: f32,
    strike_pending_fire: bool,

    max_pull_distance: f32,
    max_visual_pullback: f32,
    charge_half_period: f32,
    strike_duration: f32,
    min_fire_power: f32,
}

impl Default for CueController {
    fn default() -> Self {
        Self::new(CueControlMode::Drag)
    }
}

impl CueController {
    pub fn new(mode: CueControlMode) -> Self {
        Self {
            mode,
            phase: CuePhase::Aiming,
            aim_angle: 0.0,
            power: 0.0,
            precision_aim: false,
            press_origin: Vec2::ZERO,
            charge_elapsed: 0.0,
            strike_elapsed: 0.0,
            strike_start_power: 0.0,
            strike_pending_fire: false,
            max_pull_distance: 220.0,
            max_visual_pullback: 120.0,
            charge_half_period: 1.15,
            strike_duration: 0.08,
            min_fire_power: 0.04,
        }
    }

    pub fn mode(&self) -> CueControlMode {
        self.mode
    }

    pub fn set_mode(&mut self, mode: CueControlMode) {
        if self.mode == mode {
            return;
        }
        self.mode = mode;
        if matches!(self.phase, CuePhase::Pulling | CuePhase::Charging) {
            self.cancel();
        }
    }

    pub fn set_precision_aim(&mut self, enabled: bool) {
        self.precision_aim = enabled;
    }

    pub fn set_enabled(&mut self, can_aim: bool) {
        if !can_aim {
            if self.phase != CuePhase::Striking {
                self.phase = CuePhase::Hidden;
                self.power = 0.0;
            }
        } else if self.phase == CuePhase::Hidden {
            self.phase = CuePhase::Aiming;
            self.power = 0.0;
        }
    }

    pub fn is_charging_or_pulling(&self) -> bool {
        matches!(self.phase, CuePhase::Pulling | CuePhase::Charging)
    }

    pub fn on_pointer_move(&mut self, pointer: Vec2, cue_ball_pos: Vec2) {
        match self.phase {
            CuePhase::Aiming => {
                let target_angle = (pointer.y - cue_ball_pos.y).atan2(pointer.x - cue_ball_pos.x);
                if self.precision_aim {
                    let delta = normalize_angle_delta(target_angle - self.aim_angle);
                    self.aim_angle += delta * 0.25;
                } else {
                    self.aim_angle = target_angle;
                }
            }
            CuePhase::Pulling => {
                // Project drag vector onto reverse aim direction (-cos(angle), -sin(angle))
                let dx = pointer.x - self.press_origin.x;
                let dy = pointer.y - self.press_origin.y;
                let back_x = -self.aim_angle.cos();
                let back_y = -self.aim_angle.sin();
                let projected = dx * back_x + dy * back_y;
                if projected <= 8.0 {
                    self.power = 0.0;
                } else {
                    self.power = ((projected - 8.0) / (self.max_pull_distance - 8.0)).clamp(0.0, 1.0);
                }
            }
            _ => {}
        }
    }

    pub fn on_primary_down(&mut self, pointer: Vec2, cue_ball_pos: Vec2) {
        if self.phase != CuePhase::Aiming {
            return;
        }

        let dist = (pointer.x - cue_ball_pos.x).hypot(pointer.y - cue_ball_pos.y);
        if dist > 4.0 {
            self.aim_angle = (pointer.y - cue_ball_pos.y).atan2(pointer.x - cue_ball_pos.x);
        }

        match self.mode {
            CueControlMode::Drag => {
                self.phase = CuePhase::Pulling;
                self.press_origin = pointer;
                self.power = 0.0;
            }
            CueControlMode::Hold => {
                self.phase = CuePhase::Charging;
                self.charge_elapsed = 0.0;
                self.power = 0.0;
            }
        }
    }

    pub fn on_primary_up(&mut self) {
        if matches!(self.phase, CuePhase::Pulling | CuePhase::Charging) {
            if self.power >= self.min_fire_power {
                self.phase = CuePhase::Striking;
                self.strike_elapsed = 0.0;
                self.strike_start_power = self.power;
                self.strike_pending_fire = true;
            } else {
                self.cancel();
            }
        }
    }

    pub fn cancel(&mut self) -> bool {
        if matches!(self.phase, CuePhase::Pulling | CuePhase::Charging) {
            self.phase = CuePhase::Aiming;
            self.power = 0.0;
            self.charge_elapsed = 0.0;
            true
        } else {
            false
        }
    }

    pub fn update(&mut self, dt: f32) -> Option<FiredShot> {
        let safe_dt = dt.clamp(0.0, 0.1);

        match self.phase {
            CuePhase::Charging => {
                self.charge_elapsed += safe_dt;
                let cycle = (self.charge_elapsed / self.charge_half_period) % 2.0;
                self.power = if cycle <= 1.0 { cycle } else { 2.0 - cycle };
                None
            }
            CuePhase::Striking => {
                self.strike_elapsed += safe_dt;
                let t = (self.strike_elapsed / self.strike_duration).min(1.0);
                self.power = self.strike_start_power * (1.0 - t * t);
                if t >= 1.0 && self.strike_pending_fire {
                    self.strike_pending_fire = false;
                    let shot = FiredShot {
                        angle: self.aim_angle,
                        power: self.strike_start_power,
                    };
                    self.phase = CuePhase::Hidden;
                    self.power = 0.0;
                    Some(shot)
                } else {
                    None
                }
            }
            _ => None,
        }
    }

    pub fn snapshot(&self) -> CueSnapshot {
        CueSnapshot {
            phase: self.phase,
            aim_angle: self.aim_angle,
            power: self.power,
            pullback_offset: self.power * self.max_visual_pullback,
            precision_aim: self.precision_aim,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drag_mode_maps_pullback_and_fires_shot() {
        let mut cue = CueController::new(CueControlMode::Drag);
        let ball = Vec2::new(300.0, 300.0);

        // Aim right (+X)
        cue.on_pointer_move(Vec2::new(500.0, 300.0), ball);
        assert!((cue.snapshot().aim_angle - 0.0).abs() < 1e-4);

        // Press and pull backward (-X) by ~114px (~50% power)
        cue.on_primary_down(Vec2::new(500.0, 300.0), ball);
        assert_eq!(cue.snapshot().phase, CuePhase::Pulling);

        cue.on_pointer_move(Vec2::new(386.0, 300.0), ball);
        let snap = cue.snapshot();
        assert!(snap.power > 0.45 && snap.power < 0.55, "power={}", snap.power);

        // Release and finish 80ms strike animation
        cue.on_primary_up();
        assert_eq!(cue.snapshot().phase, CuePhase::Striking);

        let shot = cue.update(0.09);
        assert!(shot.is_some());
        let shot = shot.unwrap();
        assert!((shot.angle - 0.0).abs() < 1e-4);
        assert!(shot.power > 0.45);
        assert_eq!(cue.snapshot().phase, CuePhase::Hidden);
    }

    #[test]
    fn drag_mode_cancels_when_pulled_back_to_zero() {
        let mut cue = CueController::new(CueControlMode::Drag);
        let ball = Vec2::new(300.0, 300.0);

        cue.on_pointer_move(Vec2::new(500.0, 300.0), ball);
        cue.on_primary_down(Vec2::new(500.0, 300.0), ball);
        cue.on_pointer_move(Vec2::new(350.0, 300.0), ball);
        assert!(cue.snapshot().power > 0.5);

        // Move back to press origin (cancel zone)
        cue.on_pointer_move(Vec2::new(500.0, 300.0), ball);
        assert_eq!(cue.snapshot().power, 0.0);
        cue.on_primary_up();
        assert_eq!(cue.snapshot().phase, CuePhase::Aiming);
    }

    #[test]
    fn hold_mode_ping_pong_charges_and_locks_angle() {
        let mut cue = CueController::new(CueControlMode::Hold);
        let ball = Vec2::new(300.0, 300.0);

        // Aim straight down (+PI/2)
        cue.on_pointer_move(Vec2::new(300.0, 500.0), ball);
        cue.on_primary_down(Vec2::new(300.0, 500.0), ball);
        assert_eq!(cue.snapshot().phase, CuePhase::Charging);

        // Moving pointer during charge must NOT change locked angle
        cue.on_pointer_move(Vec2::new(600.0, 300.0), ball);
        assert!((cue.snapshot().aim_angle - PI * 0.5).abs() < 1e-4);

        // Advance half period -> ~100% power
        for _ in 0..23 {
            assert!(cue.update(0.05).is_none());
        }
        assert!(
            cue.snapshot().power > 0.95,
            "expected near peak power, got {}",
            cue.snapshot().power
        );

        // Advance another 0.575s -> ping-pong descends to ~50%
        for _ in 0..12 {
            cue.update(0.048);
        }
        let p = cue.snapshot().power;
        assert!(p > 0.40 && p < 0.60, "expected ping-pong mid descent, got {}", p);

        // Cancel works cleanly
        assert!(cue.cancel());
        assert_eq!(cue.snapshot().phase, CuePhase::Aiming);
        assert_eq!(cue.snapshot().power, 0.0);
    }
}
