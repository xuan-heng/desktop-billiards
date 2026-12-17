use crate::audio::{SoundEffect, SoundEngine};
use crate::balls::{build_ball_rack, create_cue_ball, spawn_extra_ball, BallSourceMode, FormationMode};
use crate::cue::{CueControlMode, CueController};
use crate::icons::{
    load_wallpaper_image, pick_folder_native, scan_desktop_items, scan_directory_items,
    scan_installed_apps, DesktopIconItem,
};
use crate::physics::{
    apply_shot_impulse, are_all_balls_at_rest, compute_aim_preview, create_table_config,
    step_physics, Ball, PhysicsEvent, TableConfig, Vec2,
};
use crate::renderer::{
    draw_aim_and_cue, draw_ball_in_hand_ghost, draw_balls, draw_effects, draw_table,
    BackgroundMode, FloatingText, Particle,
};
use eframe::egui::{self, Color32, CornerRadius, FontId, Pos2, Rect, RichText, Stroke, TextureHandle, TextureOptions};
use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Instant;

pub struct DesktopBilliardsApp {
    table: TableConfig,
    balls: Vec<Ball>,
    cue: CueController,
    audio: SoundEngine,

    source_mode: BallSourceMode,
    formation_mode: FormationMode,
    bg_mode: BackgroundMode,
    rapid_fire_mode: bool,

    desktop_dir: PathBuf,
    desktop_items: Vec<DesktopIconItem>,
    app_items: Vec<DesktopIconItem>,
    folder_items: Vec<DesktopIconItem>,
    custom_folder_path: Option<PathBuf>,

    icon_textures: HashMap<String, TextureHandle>,
    live_screen_texture: Option<TextureHandle>,
    wallpaper_texture: Option<TextureHandle>,
    textures_loaded: bool,
    hud_visible: bool,

    score: u32,
    combo: u32,
    shot_pockets: u32,
    shot_in_progress: bool,
    ball_in_hand: bool,
    cleared: bool,

    toast_message: Option<(String, Instant)>,
    particles: Vec<Particle>,
    floating_texts: Vec<FloatingText>,

    last_frame: Instant,
    rack_seed: u64,
    hud_rect: Rect,
}

impl DesktopBilliardsApp {
    pub fn new(cc: &eframe::CreationContext<'_>, live_screen: Option<egui::ColorImage>) -> Self {
        let initial_table = create_table_config(1280.0, 720.0);
        let (desktop_dir, desktop_items) = scan_desktop_items();
        let app_items = scan_installed_apps(15);
        let has_live_screen = live_screen.is_some();

        // Four-tier auto-fallback if desktop has zero icons
        let (source_mode, initial_toast) = if !desktop_items.is_empty() {
            let msg = if desktop_items.len() < 5 {
                format!(
                    "已加载 {} 个桌面图标（可按 Space 随时补球或切换球源）",
                    desktop_items.len()
                )
            } else {
                format!("已将 {} 个桌面图标摆上球台！", desktop_items.len())
            };
            (BallSourceMode::Desktop, Some(msg))
        } else if !app_items.is_empty() {
            (
                BallSourceMode::Apps,
                Some(format!(
                    "桌面目录 ({}) 暂无图标，已自动加载 {} 个本机应用图标！",
                    desktop_dir.display(),
                    app_items.len()
                )),
            )
        } else {
            (
                BallSourceMode::Classic8Ball,
                Some("桌面暂无图标，已自动切换为经典 8 球模式！".to_string()),
            )
        };

        let mut app = Self {
            table: initial_table.clone(),
            balls: Vec::new(),
            cue: CueController::new(CueControlMode::Drag),
            audio: SoundEngine::new(),
            source_mode,
            formation_mode: FormationMode::Rack,
            bg_mode: if has_live_screen {
                BackgroundMode::LiveDesktop
            } else {
                BackgroundMode::Transparent
            },
            rapid_fire_mode: false,
            desktop_dir,
            desktop_items,
            app_items,
            folder_items: Vec::new(),
            custom_folder_path: None,
            icon_textures: HashMap::new(),
            live_screen_texture: live_screen.map(|img| {
                cc.egui_ctx
                    .load_texture("live-desktop-screen", img, TextureOptions::LINEAR)
            }),
            wallpaper_texture: None,
            textures_loaded: false,
            hud_visible: true,
            score: 0,
            combo: 0,
            shot_pockets: 0,
            shot_in_progress: false,
            ball_in_hand: false,
            cleared: false,
            toast_message: initial_toast.map(|m| (m, Instant::now())),
            particles: Vec::new(),
            floating_texts: Vec::new(),
            last_frame: Instant::now(),
            rack_seed: 1,
            hud_rect: Rect::NOTHING,
        };

        app.upload_textures(&cc.egui_ctx);
        app.reset_rack();
        app
    }

    fn upload_textures(&mut self, ctx: &egui::Context) {
        if self.textures_loaded {
            return;
        }
        self.textures_loaded = true;

        for item in self
            .desktop_items
            .iter()
            .chain(self.app_items.iter())
            .chain(self.folder_items.iter())
        {
            if let Some(img) = &item.icon_image {
                if !self.icon_textures.contains_key(&item.id) {
                    let handle =
                        ctx.load_texture(&item.id, img.clone(), TextureOptions::LINEAR);
                    self.icon_textures.insert(item.id.clone(), handle);
                }
            }
        }

        if let Some(wp) = load_wallpaper_image() {
            self.wallpaper_texture = Some(ctx.load_texture(
                "system-wallpaper",
                wp,
                TextureOptions::LINEAR,
            ));
        }
    }

    fn upload_folder_textures(&mut self, ctx: &egui::Context) {
        for item in &self.folder_items {
            if let Some(img) = &item.icon_image {
                if !self.icon_textures.contains_key(&item.id) {
                    let handle =
                        ctx.load_texture(&item.id, img.clone(), TextureOptions::LINEAR);
                    self.icon_textures.insert(item.id.clone(), handle);
                }
            }
        }
    }

    fn current_items(&self) -> &[DesktopIconItem] {
        match self.source_mode {
            BallSourceMode::Desktop => &self.desktop_items,
            BallSourceMode::Apps => &self.app_items,
            BallSourceMode::Folder => &self.folder_items,
            BallSourceMode::Classic8Ball | BallSourceMode::BugRelief => &[],
        }
    }

    fn reset_rack(&mut self) {
        self.rack_seed = self.rack_seed.wrapping_add(13);
        let items = self.current_items().to_vec();
        self.balls = build_ball_rack(
            self.source_mode,
            self.formation_mode,
            &self.table,
            &items,
            self.rack_seed,
        );
        self.score = 0;
        self.combo = 0;
        self.shot_pockets = 0;
        self.shot_in_progress = false;
        self.ball_in_hand = false;
        self.cleared = false;
        self.cue.cancel();
        self.cue.set_enabled(true);
    }

    fn switch_source(&mut self, ctx: &egui::Context, mode: BallSourceMode) {
        if mode == BallSourceMode::Folder {
            if let Some(folder) = pick_folder_native() {
                let scanned = scan_directory_items(&folder, "folder", 15);
                if scanned.is_empty() {
                    self.show_toast(format!("目录 {} 为空，请换一个目录", folder.display()));
                    return;
                }
                self.custom_folder_path = Some(folder.clone());
                self.folder_items = scanned;
                self.upload_folder_textures(ctx);
                self.source_mode = BallSourceMode::Folder;
                self.reset_rack();
                self.show_toast(format!(
                    "已从 {} 加载 {} 个文件作为桌球！",
                    folder.display(),
                    self.folder_items.len()
                ));
            }
            return;
        }

        if mode == BallSourceMode::Desktop && self.desktop_items.is_empty() {
            // Re-scan in case user dropped files onto Desktop just now
            let (dir, items) = scan_desktop_items();
            self.desktop_dir = dir;
            self.desktop_items = items;
            for item in &self.desktop_items {
                if let Some(img) = &item.icon_image {
                    let handle = ctx.load_texture(&item.id, img.clone(), TextureOptions::LINEAR);
                    self.icon_textures.insert(item.id.clone(), handle);
                }
            }
            if self.desktop_items.is_empty() {
                self.show_toast(format!(
                    "桌面目录 ({}) 当前为空，可尝试「本机应用」或「解压Bug球」",
                    self.desktop_dir.display()
                ));
                return;
            }
        }

        self.source_mode = mode;
        self.reset_rack();
        self.show_toast(format!("已切换球源：{}", mode.display_name()));
    }

    fn show_toast(&mut self, msg: String) {
        self.toast_message = Some((msg, Instant::now()));
    }

    fn spawn_pocket_particles(&mut self, x: f32, y: f32, color: Color32) {
        let count = 18;
        for i in 0..count {
            let angle = (i as f32 / count as f32) * std::f32::consts::TAU + (i as f32 * 0.37);
            let speed = 90.0 + ((i * 53) % 160) as f32;
            self.particles.push(Particle {
                x,
                y,
                vx: angle.cos() * speed,
                vy: angle.sin() * speed,
                life: 0.0,
                max_life: 0.45 + ((i * 19) % 25) as f32 * 0.01,
                color,
                size: 3.5 + ((i * 7) % 4) as f32,
            });
        }
    }

    fn remaining_object_balls(&self) -> usize {
        self.balls
            .iter()
            .filter(|b| !b.is_cue_ball && !b.pocketed && !b.pocketing)
            .count()
    }

    fn is_valid_cue_placement(&self, pos: Vec2) -> bool {
        let r = self.table.ball_radius;
        if pos.x < self.table.play_left + r + 4.0
            || pos.x > self.table.play_right - r - 4.0
            || pos.y < self.table.play_top + r + 4.0
            || pos.y > self.table.play_bottom - r - 4.0
        {
            return false;
        }
        for p in &self.table.pockets {
            if (pos.x - p.x).hypot(pos.y - p.y) < p.radius + r * 0.8 {
                return false;
            }
        }
        for b in &self.balls {
            if b.is_cue_ball || b.pocketed || b.pocketing {
                continue;
            }
            if (pos.x - b.x).hypot(pos.y - b.y) < (r + b.radius) * 1.05 {
                return false;
            }
        }
        true
    }

    fn handle_keyboard(&mut self, ctx: &egui::Context) {
        let shift = ctx.input(|i| i.modifiers.shift);
        self.cue.set_precision_aim(shift);

        if ctx.input(|i| i.key_pressed(egui::Key::Escape)) {
            if !self.cue.cancel() {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::R)) {
            self.reset_rack();
            self.show_toast("已重新摆球开局！".to_string());
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Space)) {
            self.rack_seed = self.rack_seed.wrapping_add(1);
            if let Some(extra) = spawn_extra_ball(&self.balls, &self.table, self.rack_seed) {
                self.floating_texts.push(FloatingText {
                    x: extra.x,
                    y: extra.y - 12.0,
                    text: format!("+ {}", extra.label),
                    color: extra.color,
                    life: 0.0,
                    max_life: 1.0,
                });
                self.balls.push(extra);
                self.cleared = false;
            }
        }
        if ctx.input(|i| i.key_pressed(egui::Key::Tab)) {
            let next = match self.cue.mode() {
                CueControlMode::Drag => CueControlMode::Hold,
                CueControlMode::Hold => CueControlMode::Drag,
            };
            self.cue.set_mode(next);
            self.show_toast(match next {
                CueControlMode::Drag => "球杆模式：拖拽拉杆（按住往后拖控力）".to_string(),
                CueControlMode::Hold => "球杆模式：长按蓄力（按住时间往复控力）".to_string(),
            });
        }
        if ctx.input(|i| i.key_pressed(egui::Key::M)) {
            let muted = self.audio.toggle_mute();
            self.show_toast(if muted {
                "音效已静音".to_string()
            } else {
                "音效已开启".to_string()
            });
        }
        if ctx.input(|i| i.key_pressed(egui::Key::H)) {
            self.hud_visible = !self.hud_visible;
        }
    }

    fn update_simulation(&mut self, dt: f32) {
        // Cue controller update (charging / strike animation)
        if let Some(shot) = self.cue.update(dt) {
            if let Some(cue_ball) = self.balls.iter_mut().find(|b| b.is_cue_ball) {
                apply_shot_impulse(cue_ball, shot.angle, shot.power);
                self.audio.play(SoundEffect::CueStrike);
                self.shot_in_progress = true;
                self.shot_pockets = 0;
            }
        }

        // Physics simulation step
        let events = step_physics(&mut self.balls, &self.table, dt);
        for event in events {
            match event {
                PhysicsEvent::BallCollision { impact_speed } => {
                    if impact_speed > 45.0 {
                        self.audio.play(SoundEffect::BallClack);
                    }
                }
                PhysicsEvent::RailCollision { impact_speed } => {
                    if impact_speed > 55.0 {
                        self.audio.play(SoundEffect::RailBounce);
                    }
                }
                PhysicsEvent::Pocketed { ball_index, pocket } => {
                    let (is_cue, label, color) = {
                        let b = &self.balls[ball_index];
                        (b.is_cue_ball, b.label.clone(), b.color)
                    };
                    if is_cue {
                        self.audio.play(SoundEffect::ScratchFoul);
                        self.combo = 0;
                        self.spawn_pocket_particles(
                            pocket.x,
                            pocket.y,
                            Color32::from_rgb(239, 68, 68),
                        );
                        self.floating_texts.push(FloatingText {
                            x: pocket.x,
                            y: pocket.y,
                            text: "母球洗袋！获得自由球".to_string(),
                            color: Color32::from_rgb(248, 113, 113),
                            life: 0.0,
                            max_life: 1.5,
                        });
                    } else {
                        self.audio.play(SoundEffect::PocketScore);
                        self.shot_pockets += 1;
                        self.combo += 1;
                        let gained = 100 * self.combo;
                        self.score += gained;
                        self.spawn_pocket_particles(pocket.x, pocket.y, color);
                        self.floating_texts.push(FloatingText {
                            x: pocket.x,
                            y: pocket.y,
                            text: if self.combo > 1 {
                                format!("{} 进袋! +{} ({}连击)", label, gained, self.combo)
                            } else {
                                format!("{} 进袋! +{}", label, gained)
                            },
                            color: Color32::from_rgb(250, 204, 21),
                            life: 0.0,
                            max_life: 1.35,
                        });
                    }
                }
            }
        }

        // Check end of turn when all balls stop
        let all_at_rest = are_all_balls_at_rest(&self.balls);
        if self.shot_in_progress && all_at_rest {
            self.shot_in_progress = false;
            if self.shot_pockets == 0 {
                self.combo = 0;
            }
            if let Some(cue_ball) = self.balls.iter().find(|b| b.is_cue_ball) {
                if cue_ball.pocketed {
                    self.ball_in_hand = true;
                }
            }
            if self.remaining_object_balls() == 0 {
                self.cleared = true;
            }
        }

        let can_aim = !self.ball_in_hand
            && !self.cleared
            && (all_at_rest || self.rapid_fire_mode);
        self.cue.set_enabled(can_aim);

        // Update particles & floating score texts
        for p in &mut self.particles {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.vx *= 0.94;
            p.vy *= 0.94;
            p.life += dt;
        }
        self.particles.retain(|p| p.life < p.max_life);

        for ft in &mut self.floating_texts {
            ft.life += dt;
        }
        self.floating_texts.retain(|ft| ft.life < ft.max_life);

        if let Some((_, ts)) = &self.toast_message {
            if ts.elapsed().as_secs_f32() > 4.5 {
                self.toast_message = None;
            }
        }
    }

    fn render_hud(&mut self, ctx: &egui::Context, screen_rect: Rect) {
        if !self.hud_visible {
            self.hud_rect = Rect::NOTHING;
            let painter = ctx.layer_painter(egui::LayerId::new(
                egui::Order::Foreground,
                egui::Id::new("hidden-hud-hint"),
            ));
            let pos = Pos2::new(screen_rect.center().x, 22.0);
            let galley = painter.layout_no_wrap(
                "H 显示菜单 · Esc 退出桌面台球".to_string(),
                FontId::proportional(12.0),
                Color32::from_rgba_unmultiplied(226, 232, 240, 175),
            );
            let pill = Rect::from_center_size(pos, galley.size() + egui::vec2(18.0, 8.0));
            painter.rect_filled(pill, 9.0, Color32::from_rgba_unmultiplied(15, 23, 42, 130));
            painter.galley(pill.min + egui::vec2(9.0, 4.0), galley, Color32::WHITE);
            return;
        }

        let hud_area = egui::Area::new(egui::Id::new("floating-hud"))
            .anchor(egui::Align2::CENTER_TOP, egui::vec2(0.0, 12.0))
            .order(egui::Order::Foreground)
            .show(ctx, |ui| {
                egui::Frame::NONE
                    .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 212))
                    .stroke(Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(255, 255, 255, 36)))
                    .corner_radius(CornerRadius::same(14))
                    .inner_margin(egui::Margin::symmetric(14, 8))
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            ui.spacing_mut().item_spacing.x = 8.0;

                            // Title & Score
                            ui.label(
                                RichText::new("🎱 桌面台球")
                                    .strong()
                                    .size(14.5)
                                    .color(Color32::WHITE),
                            );
                            ui.label(
                                RichText::new(format!("得分 {}", self.score))
                                    .strong()
                                    .color(Color32::from_rgb(250, 204, 21)),
                            );
                            if self.combo > 1 {
                                ui.label(
                                    RichText::new(format!("🔥{}连击", self.combo))
                                        .strong()
                                        .color(Color32::from_rgb(251, 146, 60)),
                                );
                            }
                            ui.label(
                                RichText::new(format!("剩 {} 球", self.remaining_object_balls()))
                                    .color(Color32::from_rgb(148, 163, 184)),
                            );

                            ui.separator();

                            // Cue Mode Switcher (Drag vs Hold)
                            let drag_active = self.cue.mode() == CueControlMode::Drag;
                            if ui
                                .selectable_label(drag_active, "拖拽拉杆")
                                .on_hover_text("鼠标瞄准，按住左键往后拖拽控制力度，松手出杆（右键取消）")
                                .clicked()
                            {
                                self.cue.set_mode(CueControlMode::Drag);
                            }
                            if ui
                                .selectable_label(!drag_active, "长按蓄力")
                                .on_hover_text("鼠标瞄准，按住左键锁定角度并按时间往复蓄力，松手出杆")
                                .clicked()
                            {
                                self.cue.set_mode(CueControlMode::Hold);
                            }

                            ui.separator();

                            // Ball Source Menu
                            egui::ComboBox::from_id_salt("ball-source")
                                .selected_text(format!("球源: {}", self.source_mode.display_name()))
                                .width(110.0)
                                .show_ui(ui, |ui| {
                                    for mode in [
                                        BallSourceMode::Desktop,
                                        BallSourceMode::Apps,
                                        BallSourceMode::Folder,
                                        BallSourceMode::Classic8Ball,
                                        BallSourceMode::BugRelief,
                                    ] {
                                        if ui
                                            .selectable_label(
                                                self.source_mode == mode,
                                                mode.display_name(),
                                            )
                                            .clicked()
                                        {
                                            self.switch_source(ctx, mode);
                                        }
                                    }
                                });

                            // Background Mode Menu
                            egui::ComboBox::from_id_salt("bg-mode")
                                .selected_text(format!("桌台: {}", self.bg_mode.display_name()))
                                .width(102.0)
                                .show_ui(ui, |ui| {
                                    for bg in [
                                        BackgroundMode::LiveDesktop,
                                        BackgroundMode::Transparent,
                                        BackgroundMode::Wallpaper,
                                        BackgroundMode::Felt,
                                    ] {
                                        if ui
                                            .selectable_label(self.bg_mode == bg, bg.display_name())
                                            .clicked()
                                        {
                                            self.bg_mode = bg;
                                        }
                                    }
                                });

                            // Formation Toggle
                            let form_label = match self.formation_mode {
                                FormationMode::Rack => "三角阵",
                                FormationMode::Scatter => "散落阵",
                            };
                            if ui
                                .button(form_label)
                                .on_hover_text("切换三角开球阵 / 桌面散落布局")
                                .clicked()
                            {
                                self.formation_mode = match self.formation_mode {
                                    FormationMode::Rack => FormationMode::Scatter,
                                    FormationMode::Scatter => FormationMode::Rack,
                                };
                                self.reset_rack();
                            }

                            if ui
                                .selectable_label(self.rapid_fire_mode, "连击")
                                .on_hover_text("开启后无需等球停稳即可随时补杆")
                                .clicked()
                            {
                                self.rapid_fire_mode = !self.rapid_fire_mode;
                            }

                            if ui.button("+球").on_hover_text("随机空投一个新球 (Space)").clicked() {
                                self.rack_seed = self.rack_seed.wrapping_add(1);
                                if let Some(extra) =
                                    spawn_extra_ball(&self.balls, &self.table, self.rack_seed)
                                {
                                    self.balls.push(extra);
                                    self.cleared = false;
                                }
                            }

                            if ui.button("重开").on_hover_text("重新开局 (R)").clicked() {
                                self.reset_rack();
                            }

                            let mute_text = if self.audio.is_muted() { "🔇" } else { "🔊" };
                            if ui.button(mute_text).on_hover_text("开关音效 (M)").clicked() {
                                self.audio.toggle_mute();
                            }

                            if ui.button("隐藏栏").on_hover_text("隐藏顶部菜单，纯桌面沉浸游玩 (H)").clicked() {
                                self.hud_visible = false;
                            }

                            if ui
                                .button(RichText::new("退出 Esc").color(Color32::from_rgb(248, 113, 113)))
                                .on_hover_text("安全退出并原样恢复桌面")
                                .clicked()
                            {
                                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                            }
                        });
                    });
            });
        self.hud_rect = hud_area.response.rect.expand(6.0);

        // Bottom hint strip
        let hint = match self.cue.mode() {
            CueControlMode::Drag => {
                "鼠标瞄准 · 按住左键向后拖拽控力 · 松手击球 · 右键取消 · H 隐藏菜单 · Space 补球 · Esc 秒退"
            }
            CueControlMode::Hold => {
                "鼠标瞄准 · 按住左键锁定角度并按时间往复蓄力 · 松手击球 · 右键取消 · H 隐藏菜单 · Tab 切模式 · Esc 秒退"
            }
        };
        let painter = ctx.layer_painter(egui::LayerId::new(
            egui::Order::Foreground,
            egui::Id::new("bottom-hint"),
        ));
        let hint_pos = Pos2::new(screen_rect.center().x, screen_rect.max.y - 34.0);
        let galley = painter.layout_no_wrap(
            hint.to_string(),
            FontId::proportional(12.0),
            Color32::from_rgba_unmultiplied(226, 232, 240, 215),
        );
        let pill = Rect::from_center_size(hint_pos, galley.size() + egui::vec2(20.0, 10.0));
        painter.rect_filled(pill, 10.0, Color32::from_rgba_unmultiplied(15, 23, 42, 165));
        painter.galley(pill.min + egui::vec2(10.0, 5.0), galley, Color32::WHITE);

        // Toast notification below HUD
        if let Some((msg, _)) = &self.toast_message {
            let toast_pos = Pos2::new(screen_rect.center().x, self.hud_rect.max.y + 22.0);
            let t_galley = painter.layout_no_wrap(
                msg.clone(),
                FontId::proportional(13.0),
                Color32::from_rgb(248, 250, 252),
            );
            let t_rect =
                Rect::from_center_size(toast_pos, t_galley.size() + egui::vec2(24.0, 12.0));
            painter.rect_filled(t_rect, 10.0, Color32::from_rgba_unmultiplied(15, 23, 42, 225));
            painter.rect_stroke(
                t_rect,
                10.0,
                Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(56, 189, 248, 160)),
                egui::StrokeKind::Inside,
            );
            painter.galley(t_rect.min + egui::vec2(12.0, 6.0), t_galley, Color32::WHITE);
        }

        // Victory banner
        if self.cleared {
            egui::Area::new(egui::Id::new("victory-banner"))
                .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::NONE
                        .fill(Color32::from_rgba_unmultiplied(15, 23, 42, 238))
                        .stroke(Stroke::new(1.5_f32, Color32::from_rgb(250, 204, 21)))
                        .corner_radius(CornerRadius::same(16))
                        .inner_margin(egui::Margin::symmetric(32, 22))
                        .show(ui, |ui| {
                            ui.vertical_centered(|ui| {
                                ui.label(
                                    RichText::new("🎉 桌面清台成功！")
                                        .size(26.0)
                                        .strong()
                                        .color(Color32::from_rgb(250, 204, 21)),
                                );
                                ui.add_space(6.0);
                                ui.label(
                                    RichText::new(format!("最终得分：{} 分", self.score))
                                        .size(16.0)
                                        .color(Color32::WHITE),
                                );
                                ui.add_space(14.0);
                                if ui.button(RichText::new("再来一局 (R)").size(15.0)).clicked() {
                                    self.reset_rack();
                                }
                            });
                        });
                });
        }
    }
}

impl eframe::App for DesktopBilliardsApp {
    fn clear_color(&self, _visuals: &egui::Visuals) -> [f32; 4] {
        [0.0, 0.0, 0.0, 0.0]
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32().clamp(0.001, 0.05);
        self.last_frame = now;

        self.handle_keyboard(ctx);

        let screen_rect = ctx.screen_rect();
        if (screen_rect.width() - self.table.width).abs() > 2.0
            || (screen_rect.height() - self.table.height).abs() > 2.0
        {
            self.table = create_table_config(screen_rect.width(), screen_rect.height());
            self.reset_rack();
        }

        // Render HUD first so we know exact HUD bounds & whether user interacted with UI
        self.render_hud(ctx, screen_rect);

        // Process mouse input on the table canvas (ignoring clicks on HUD/ComboBox popups)
        let pointer_pos = ctx.input(|i| i.pointer.hover_pos());
        let pointer_on_ui = ctx.is_pointer_over_area()
            || pointer_pos.map(|p| self.hud_rect.contains(p)).unwrap_or(false);

        if self.ball_in_hand {
            if let Some(pos) = pointer_pos {
                let target = Vec2::new(pos.x, pos.y);
                let primary_clicked =
                    !pointer_on_ui && ctx.input(|i| i.pointer.primary_clicked());
                if primary_clicked && self.is_valid_cue_placement(target) {
                    if let Some(cue_ball) = self.balls.iter_mut().find(|b| b.is_cue_ball) {
                        cue_ball.x = target.x;
                        cue_ball.y = target.y;
                        cue_ball.vx = 0.0;
                        cue_ball.vy = 0.0;
                        cue_ball.pocketed = false;
                        cue_ball.pocketing = false;
                        cue_ball.pocket_progress = 0.0;
                    } else {
                        let mut cb = create_cue_ball(&self.table);
                        cb.x = target.x;
                        cb.y = target.y;
                        self.balls.insert(0, cb);
                    }
                    self.ball_in_hand = false;
                }
            }
        } else if let Some(cue_ball) = self.balls.iter().find(|b| b.is_cue_ball) {
            let cue_pos = Vec2::new(cue_ball.x, cue_ball.y);
            if let Some(pos) = pointer_pos {
                let p = Vec2::new(pos.x, pos.y);
                if !pointer_on_ui || self.cue.is_charging_or_pulling() {
                    self.cue.on_pointer_move(p, cue_pos);
                }
                if !pointer_on_ui && ctx.input(|i| i.pointer.primary_pressed()) {
                    self.cue.on_primary_down(p, cue_pos);
                }
            }
            if ctx.input(|i| i.pointer.secondary_pressed()) {
                self.cue.cancel();
            }
            if ctx.input(|i| i.pointer.primary_released()) {
                self.cue.on_primary_up();
            }
        }

        // Advance cue & physics simulation
        self.update_simulation(dt);

        // Draw table, balls, cue stick, aim lines, and particle bursts on background canvas layer
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE)
            .show(ctx, |ui| {
                let rect = ui.max_rect();
                let painter = ui.painter();

                draw_table(
                    painter,
                    rect,
                    &self.table,
                    self.bg_mode,
                    self.live_screen_texture.as_ref(),
                    self.wallpaper_texture.as_ref(),
                );

                draw_balls(painter, &self.balls, &self.icon_textures, pointer_pos);

                if self.ball_in_hand {
                    if let Some(pos) = pointer_pos {
                        let candidate = Vec2::new(pos.x, pos.y);
                        let valid = self.is_valid_cue_placement(candidate);
                        draw_ball_in_hand_ghost(painter, candidate, self.table.ball_radius, valid);
                    }
                } else if let Some(cue_ball) = self.balls.iter().find(|b| b.is_cue_ball && !b.pocketed) {
                    let snap = self.cue.snapshot();
                    let preview =
                        compute_aim_preview(cue_ball, &self.balls, &self.table, snap.aim_angle);
                    draw_aim_and_cue(painter, cue_ball, &snap, &preview);
                }

                draw_effects(painter, &self.particles, &self.floating_texts);
            });

        // Continuous smooth 60fps repaint
        ctx.request_repaint();
    }
}
