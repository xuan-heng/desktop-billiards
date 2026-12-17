#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod audio;
mod balls;
mod cue;
mod icons;
mod physics;
mod renderer;

use app::DesktopBilliardsApp;
use eframe::egui;
use std::fs;
use std::path::PathBuf;

fn load_system_cjk_font(ctx: &egui::Context) {
    let mut candidates: Vec<PathBuf> = Vec::new();

    #[cfg(target_os = "linux")]
    {
        if let Some(home) = std::env::var_os("HOME") {
            let h = PathBuf::from(home);
            candidates.push(h.join(".fonts/MapleMono-NF-CN/MapleMono-NFMono-CN-Medium.ttf"));
        }
        candidates.push(PathBuf::from("/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf"));
        candidates.push(PathBuf::from("/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc"));
        candidates.push(PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-microhei.ttc"));
        candidates.push(PathBuf::from("/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc"));
    }

    #[cfg(target_os = "windows")]
    {
        candidates.push(PathBuf::from("C:\\Windows\\Fonts\\msyh.ttc"));
        candidates.push(PathBuf::from("C:\\Windows\\Fonts\\simhei.ttf"));
    }

    #[cfg(target_os = "macos")]
    {
        candidates.push(PathBuf::from("/System/Library/Fonts/PingFang.ttc"));
        candidates.push(PathBuf::from("/System/Library/Fonts/STHeiti Medium.ttc"));
    }

    for path in candidates {
        if let Ok(bytes) = fs::read(&path) {
            let mut fonts = egui::FontDefinitions::default();
            fonts.font_data.insert(
                "system_cjk".to_owned(),
                egui::FontData::from_owned(bytes).into(),
            );
            if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Proportional) {
                family.push("system_cjk".to_owned());
            }
            if let Some(family) = fonts.families.get_mut(&egui::FontFamily::Monospace) {
                family.push("system_cjk".to_owned());
            }
            ctx.set_fonts(fonts);
            return;
        }
    }
}

fn main() -> eframe::Result<()> {
    // Capture the live desktop 1:1 BEFORE creating the overlay window so the screen
    // seamlessly turns into a billiards table with zero "pop-up window" visual break.
    let live_screen = icons::capture_live_screen();

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Desktop Billiards - 桌面台球")
            .with_transparent(true)
            .with_decorations(false)
            .with_always_on_top()
            .with_fullscreen(true)
            .with_taskbar(false),
        ..Default::default()
    };

    eframe::run_native(
        "Desktop Billiards",
        options,
        Box::new(move |cc| {
            load_system_cjk_font(&cc.egui_ctx);
            Ok(Box::new(DesktopBilliardsApp::new(cc, live_screen)))
        }),
    )
}
