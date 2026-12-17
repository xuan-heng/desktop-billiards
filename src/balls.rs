use crate::icons::DesktopIconItem;
use crate::physics::{Ball, TableConfig, Vec2};
use eframe::egui::Color32;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BallSourceMode {
    Desktop,
    Apps,
    Folder,
    Classic8Ball,
    BugRelief,
}

impl BallSourceMode {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Desktop => "桌面图标",
            Self::Apps => "本机应用",
            Self::Folder => "自选目录",
            Self::Classic8Ball => "经典8球",
            Self::BugRelief => "解压Bug球",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FormationMode {
    Rack,
    Scatter,
}

struct BuiltinBallDef {
    label: &'static str,
    tag: &'static str,
    color: Color32,
    number: Option<u8>,
    stripe: bool,
}

const CLASSIC_BALLS: [BuiltinBallDef; 15] = [
    BuiltinBallDef { label: "1 号黄球", tag: "1", color: Color32::from_rgb(250, 204, 21), number: Some(1), stripe: false },
    BuiltinBallDef { label: "2 号蓝球", tag: "2", color: Color32::from_rgb(37, 99, 235), number: Some(2), stripe: false },
    BuiltinBallDef { label: "3 号红球", tag: "3", color: Color32::from_rgb(220, 38, 38), number: Some(3), stripe: false },
    BuiltinBallDef { label: "4 号紫球", tag: "4", color: Color32::from_rgb(124, 58, 237), number: Some(4), stripe: false },
    BuiltinBallDef { label: "5 号橙球", tag: "5", color: Color32::from_rgb(249, 115, 22), number: Some(5), stripe: false },
    BuiltinBallDef { label: "6 号绿球", tag: "6", color: Color32::from_rgb(22, 163, 74), number: Some(6), stripe: false },
    BuiltinBallDef { label: "7 号栗球", tag: "7", color: Color32::from_rgb(153, 27, 27), number: Some(7), stripe: false },
    BuiltinBallDef { label: "8 号黑球", tag: "8", color: Color32::from_rgb(24, 24, 27), number: Some(8), stripe: false },
    BuiltinBallDef { label: "9 号花球", tag: "9", color: Color32::from_rgb(250, 204, 21), number: Some(9), stripe: true },
    BuiltinBallDef { label: "10 号花球", tag: "10", color: Color32::from_rgb(37, 99, 235), number: Some(10), stripe: true },
    BuiltinBallDef { label: "11 号花球", tag: "11", color: Color32::from_rgb(220, 38, 38), number: Some(11), stripe: true },
    BuiltinBallDef { label: "12 号花球", tag: "12", color: Color32::from_rgb(124, 58, 237), number: Some(12), stripe: true },
    BuiltinBallDef { label: "13 号花球", tag: "13", color: Color32::from_rgb(249, 115, 22), number: Some(13), stripe: true },
    BuiltinBallDef { label: "14 号花球", tag: "14", color: Color32::from_rgb(22, 163, 74), number: Some(14), stripe: true },
    BuiltinBallDef { label: "15 号花球", tag: "15", color: Color32::from_rgb(153, 27, 27), number: Some(15), stripe: true },
];

const BUG_RELIEF_BALLS: [BuiltinBallDef; 15] = [
    BuiltinBallDef { label: "线上 Bug", tag: "BUG", color: Color32::from_rgb(239, 68, 68), number: None, stripe: false },
    BuiltinBallDef { label: "99+ 未读", tag: "99+", color: Color32::from_rgb(244, 63, 94), number: None, stripe: false },
    BuiltinBallDef { label: "紧急 DDL", tag: "DDL", color: Color32::from_rgb(249, 115, 22), number: None, stripe: false },
    BuiltinBallDef { label: "代码冲突", tag: "GIT", color: Color32::from_rgb(234, 179, 8), number: None, stripe: false },
    BuiltinBallDef { label: "404 报错", tag: "404", color: Color32::from_rgb(245, 158, 11), number: None, stripe: false },
    BuiltinBallDef { label: "需求变更", tag: "改!", color: Color32::from_rgb(139, 92, 246), number: None, stripe: false },
    BuiltinBallDef { label: "空指针 NPE", tag: "NPE", color: Color32::from_rgb(236, 72, 153), number: None, stripe: false },
    BuiltinBallDef { label: "周一早会", tag: "会", color: Color32::from_rgb(59, 130, 246), number: None, stripe: false },
    BuiltinBallDef { label: "内存泄漏", tag: "OOM", color: Color32::from_rgb(20, 184, 166), number: None, stripe: false },
    BuiltinBallDef { label: "构建失败", tag: "CI×", color: Color32::from_rgb(220, 38, 38), number: None, stripe: false },
    BuiltinBallDef { label: "续命咖啡", tag: "美式", color: Color32::from_rgb(161, 98, 7), number: None, stripe: false },
    BuiltinBallDef { label: "待审 PR", tag: "PR", color: Color32::from_rgb(99, 102, 241), number: None, stripe: false },
    BuiltinBallDef { label: "深夜告警", tag: "P0", color: Color32::from_rgb(225, 29, 72), number: None, stripe: false },
    BuiltinBallDef { label: "加班申请", tag: "加班", color: Color32::from_rgb(14, 165, 233), number: None, stripe: false },
    BuiltinBallDef { label: "临时加急", tag: "急!", color: Color32::from_rgb(234, 88, 12), number: None, stripe: false },
];

pub fn create_cue_ball(table: &TableConfig) -> Ball {
    let play_w = table.play_right - table.play_left;
    let play_h = table.play_bottom - table.play_top;
    Ball {
        id: "cue-ball".to_string(),
        label: "母球".to_string(),
        is_cue_ball: true,
        x: table.play_left + play_w * 0.25,
        y: table.play_top + play_h * 0.5,
        vx: 0.0,
        vy: 0.0,
        radius: table.ball_radius,
        mass: 1.05,
        color: Color32::from_rgb(248, 250, 252),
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

fn compute_rack_positions(count: usize, table: &TableConfig) -> Vec<Vec2> {
    let mut positions = Vec::with_capacity(count);
    let play_w = table.play_right - table.play_left;
    let play_h = table.play_bottom - table.play_top;
    let apex_x = table.play_left + play_w * 0.68;
    let apex_y = table.play_top + play_h * 0.5;
    let spacing = table.ball_radius * 2.05;
    let dx = spacing * (std::f32::consts::FRAC_PI_6).cos();

    let mut row = 0usize;
    while positions.len() < count {
        for col in 0..=row {
            if positions.len() >= count {
                break;
            }
            let x = apex_x + row as f32 * dx;
            let y = apex_y + (col as f32 - row as f32 * 0.5) * spacing;
            positions.push(Vec2::new(x, y));
        }
        row += 1;
    }
    positions
}

fn pseudo_rand(state: &mut u64) -> f32 {
    *state = state
        .wrapping_mul(6364136223846793005)
        .wrapping_add(1442695040888963407);
    ((*state >> 32) as u32) as f32 / (u32::MAX as f32)
}

fn compute_scatter_positions(count: usize, table: &TableConfig, cue: &Ball, seed: u64) -> Vec<Vec2> {
    let mut rng = seed ^ 0x9E3779B97F4A7C15;
    let mut positions: Vec<Vec2> = Vec::with_capacity(count);
    let margin = table.ball_radius * 3.4;
    let min_x = table.play_left + margin;
    let max_x = (table.play_right - margin).max(min_x + 20.0);
    let min_y = table.play_top + margin;
    let max_y = (table.play_bottom - margin).max(min_y + 20.0);
    let min_spacing = table.ball_radius * 2.9;

    for i in 0..count {
        let mut placed = false;
        for _ in 0..80 {
            let x = min_x + pseudo_rand(&mut rng) * (max_x - min_x);
            let y = min_y + pseudo_rand(&mut rng) * (max_y - min_y);
            if (x - cue.x).hypot(y - cue.y) < table.ball_radius * 5.5 {
                continue;
            }
            if positions
                .iter()
                .all(|p| (x - p.x).hypot(y - p.y) >= min_spacing)
            {
                positions.push(Vec2::new(x, y));
                placed = true;
                break;
            }
        }
        if !placed {
            let cols = (count as f32).sqrt().ceil().max(3.0) as usize;
            let col = i % cols;
            let row = i / cols;
            positions.push(Vec2::new(
                (min_x + col as f32 * table.ball_radius * 3.0).min(max_x),
                (min_y + row as f32 * table.ball_radius * 3.0).min(max_y),
            ));
        }
    }
    positions
}

pub fn build_ball_rack(
    mode: BallSourceMode,
    formation: FormationMode,
    table: &TableConfig,
    items: &[DesktopIconItem],
    seed: u64,
) -> Vec<Ball> {
    let cue = create_cue_ball(table);
    let mut balls = vec![cue.clone()];

    match mode {
        BallSourceMode::Classic8Ball | BallSourceMode::BugRelief => {
            let mut defs: Vec<&BuiltinBallDef> = if mode == BallSourceMode::Classic8Ball {
                CLASSIC_BALLS.iter().collect()
            } else {
                BUG_RELIEF_BALLS.iter().collect()
            };

            if mode == BallSourceMode::Classic8Ball && formation == FormationMode::Rack {
                if let Some(eight_idx) = defs.iter().position(|d| d.number == Some(8)) {
                    defs.swap(4, eight_idx);
                }
            }

            let positions = match formation {
                FormationMode::Rack => compute_rack_positions(defs.len(), table),
                FormationMode::Scatter => compute_scatter_positions(defs.len(), table, &cue, seed),
            };

            for (idx, (def, pos)) in defs.into_iter().zip(positions).enumerate() {
                balls.push(Ball {
                    id: format!("{mode:?}-{idx}"),
                    label: def.label.to_string(),
                    is_cue_ball: false,
                    x: pos.x,
                    y: pos.y,
                    vx: 0.0,
                    vy: 0.0,
                    radius: table.ball_radius,
                    mass: 1.0,
                    color: def.color,
                    stripe: def.stripe,
                    number: def.number,
                    tag: Some(def.tag.to_string()),
                    icon_key: None,
                    spin_angle: 0.0,
                    pocketed: false,
                    pocketing: false,
                    pocket_progress: 0.0,
                    pocket_target: None,
                });
            }
        }
        BallSourceMode::Desktop | BallSourceMode::Apps | BallSourceMode::Folder => {
            let slice = &items[..items.len().min(15)];
            let positions = match formation {
                FormationMode::Rack => compute_rack_positions(slice.len(), table),
                FormationMode::Scatter => compute_scatter_positions(slice.len(), table, &cue, seed),
            };

            for (item, pos) in slice.iter().zip(positions) {
                balls.push(Ball {
                    id: item.id.clone(),
                    label: item.name.clone(),
                    is_cue_ball: false,
                    x: pos.x,
                    y: pos.y,
                    vx: 0.0,
                    vy: 0.0,
                    radius: table.ball_radius,
                    mass: 1.0,
                    color: item.accent,
                    stripe: false,
                    number: None,
                    tag: Some(item.ext.clone()),
                    icon_key: item.icon_image.as_ref().map(|_| item.id.clone()),
                    spin_angle: 0.0,
                    pocketed: false,
                    pocketing: false,
                    pocket_progress: 0.0,
                    pocket_target: None,
                });
            }
        }
    }

    balls
}

pub fn spawn_extra_ball(existing: &[Ball], table: &TableConfig, seed: u64) -> Option<Ball> {
    let mut rng = seed ^ 0xA24BAED4963EE407;
    let margin = table.ball_radius * 3.5;
    let min_x = table.play_left + margin;
    let max_x = (table.play_right - margin).max(min_x + 20.0);
    let min_y = table.play_top + margin;
    let max_y = (table.play_bottom - margin).max(min_y + 20.0);

    for _ in 0..60 {
        let x = min_x + pseudo_rand(&mut rng) * (max_x - min_x);
        let y = min_y + pseudo_rand(&mut rng) * (max_y - min_y);
        let blocked = existing
            .iter()
            .any(|b| !b.pocketed && (b.x - x).hypot(b.y - y) < b.radius * 2.5);
        if !blocked {
            let pick = (seed as usize) % BUG_RELIEF_BALLS.len();
            let def = &BUG_RELIEF_BALLS[pick];
            return Some(Ball {
                id: format!("extra-{seed}"),
                label: def.label.to_string(),
                is_cue_ball: false,
                x,
                y,
                vx: 0.0,
                vy: 0.0,
                radius: table.ball_radius,
                mass: 1.0,
                color: def.color,
                stripe: false,
                number: None,
                tag: Some(def.tag.to_string()),
                icon_key: None,
                spin_angle: 0.0,
                pocketed: false,
                pocketing: false,
                pocket_progress: 0.0,
                pocket_target: None,
            });
        }
    }
    None
}
