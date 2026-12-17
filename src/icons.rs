use eframe::egui::{Color32, ColorImage};
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

#[derive(Debug, Clone)]
pub struct DesktopIconItem {
    pub id: String,
    pub name: String,
    pub ext: String,
    pub accent: Color32,
    pub icon_image: Option<ColorImage>,
}

const ACCENT_PALETTE: [Color32; 10] = [
    Color32::from_rgb(56, 189, 248),
    Color32::from_rgb(244, 114, 182),
    Color32::from_rgb(52, 211, 153),
    Color32::from_rgb(251, 191, 36),
    Color32::from_rgb(167, 139, 250),
    Color32::from_rgb(251, 113, 133),
    Color32::from_rgb(96, 165, 250),
    Color32::from_rgb(74, 222, 128),
    Color32::from_rgb(249, 115, 22),
    Color32::from_rgb(45, 212, 191),
];

fn pick_accent(seed: &str) -> Color32 {
    let mut hash: u32 = 2166136261;
    for b in seed.bytes() {
        hash ^= b as u32;
        hash = hash.wrapping_mul(16777619);
    }
    ACCENT_PALETTE[(hash as usize) % ACCENT_PALETTE.len()]
}

pub fn home_dir() -> PathBuf {
    std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."))
}

pub fn get_desktop_directory() -> PathBuf {
    #[cfg(target_os = "linux")]
    {
        if let Ok(output) = Command::new("xdg-user-dir").arg("DESKTOP").output() {
            if output.status.success() {
                let s = String::from_utf8_lossy(&output.stdout).trim().to_string();
                if !s.is_empty() {
                    let p = PathBuf::from(s);
                    if p.exists() {
                        return p;
                    }
                }
            }
        }
        let home = home_dir();
        for name in ["桌面", "Desktop"] {
            let p = home.join(name);
            if p.exists() {
                return p;
            }
        }
    }

    home_dir().join("Desktop")
}

pub fn load_image_from_path(path: &Path, target_size: u32) -> Option<ColorImage> {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    if ext == "svg" {
        return rasterize_svg(path, target_size);
    }

    let bytes = fs::read(path).ok()?;
    let dyn_img = image::load_from_memory(&bytes).ok()?;
    let resized = if target_size > 0 && (dyn_img.width() > target_size || dyn_img.height() > target_size) {
        dyn_img.thumbnail(target_size, target_size)
    } else {
        dyn_img
    };
    let rgba = resized.to_rgba8();
    let size = [rgba.width() as usize, rgba.height() as usize];
    Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()))
}

fn rasterize_svg(path: &Path, size: u32) -> Option<ColorImage> {
    let data = fs::read(path).ok()?;
    let opt = resvg::usvg::Options::default();
    let tree = resvg::usvg::Tree::from_data(&data, &opt).ok()?;
    let tree_size = tree.size();
    let w = tree_size.width().max(1.0);
    let h = tree_size.height().max(1.0);
    let target = size.max(32);

    let scale = (target as f32 / w).min(target as f32 / h);
    let px_w = ((w * scale).round() as u32).clamp(1, target);
    let px_h = ((h * scale).round() as u32).clamp(1, target);

    let mut pixmap = resvg::tiny_skia::Pixmap::new(px_w, px_h)?;
    let transform = resvg::tiny_skia::Transform::from_scale(scale, scale);
    resvg::render(&tree, transform, &mut pixmap.as_mut());

    // Convert premultiplied RGBA from tiny_skia to unmultiplied ColorImage
    let mut pixels = pixmap.data().to_vec();
    for chunk in pixels.chunks_exact_mut(4) {
        let a = chunk[3];
        if a > 0 && a < 255 {
            let af = a as f32 / 255.0;
            chunk[0] = ((chunk[0] as f32 / af).min(255.0)) as u8;
            chunk[1] = ((chunk[1] as f32 / af).min(255.0)) as u8;
            chunk[2] = ((chunk[2] as f32 / af).min(255.0)) as u8;
        }
    }
    Some(ColorImage::from_rgba_unmultiplied(
        [px_w as usize, px_h as usize],
        &pixels,
    ))
}

struct ParsedDesktopEntry {
    name: String,
    icon: Option<String>,
    no_display: bool,
    is_app: bool,
}

fn parse_desktop_file(path: &Path) -> Option<ParsedDesktopEntry> {
    let content = fs::read_to_string(path).ok()?;
    let mut in_main = false;
    let mut name: Option<String> = None;
    let mut zh_name: Option<String> = None;
    let mut icon: Option<String> = None;
    let mut no_display = false;
    let mut is_app = false;

    for raw in content.lines() {
        let line = raw.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if line.starts_with('[') {
            in_main = line == "[Desktop Entry]";
            continue;
        }
        if !in_main {
            continue;
        }
        if let Some((k, v)) = line.split_once('=') {
            let k = k.trim();
            let v = v.trim();
            match k {
                "Type" => is_app = v == "Application",
                "NoDisplay" | "Hidden" if v.eq_ignore_ascii_case("true") => no_display = true,
                "Name" => name = Some(v.to_string()),
                "Name[zh_CN]" => zh_name = Some(v.to_string()),
                "Icon" => icon = Some(v.to_string()),
                _ => {}
            }
        }
    }

    let final_name = zh_name
        .or(name)
        .unwrap_or_else(|| path.file_stem().unwrap_or_default().to_string_lossy().into_owned());

    Some(ParsedDesktopEntry {
        name: final_name,
        icon,
        no_display,
        is_app,
    })
}

fn resolve_linux_icon_file(icon_name: &str, cache: &mut HashMap<String, Option<PathBuf>>) -> Option<PathBuf> {
    if icon_name.is_empty() {
        return None;
    }
    if let Some(cached) = cache.get(icon_name) {
        return cached.clone();
    }

    let mut found = None;
    let direct = PathBuf::from(icon_name);
    if direct.is_absolute() && direct.is_file() {
        found = Some(direct);
    } else {
        let home = home_dir();
        let dirs = [
            home.join(".local/share/icons/hicolor/scalable/apps"),
            home.join(".local/share/icons/hicolor/128x128/apps"),
            home.join(".local/share/icons/hicolor/64x64/apps"),
            PathBuf::from("/usr/share/icons/Yaru/scalable/apps"),
            PathBuf::from("/usr/share/icons/Yaru/256x256/apps"),
            PathBuf::from("/usr/share/icons/Yaru/48x48/apps"),
            PathBuf::from("/usr/share/icons/hicolor/scalable/apps"),
            PathBuf::from("/usr/share/icons/hicolor/256x256/apps"),
            PathBuf::from("/usr/share/icons/hicolor/128x128/apps"),
            PathBuf::from("/usr/share/icons/hicolor/64x64/apps"),
            PathBuf::from("/usr/share/icons/hicolor/48x48/apps"),
            PathBuf::from("/usr/share/icons/Adwaita/scalable/apps"),
            PathBuf::from("/usr/share/icons/Adwaita/48x48/apps"),
            PathBuf::from("/usr/share/pixmaps"),
            PathBuf::from("/var/lib/snapd/desktop/icons/hicolor/scalable/apps"),
            PathBuf::from("/var/lib/snapd/desktop/icons/hicolor/256x256/apps"),
            PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor/scalable/apps"),
            PathBuf::from("/var/lib/flatpak/exports/share/icons/hicolor/256x256/apps"),
        ];

        'outer: for dir in &dirs {
            if !dir.is_dir() {
                continue;
            }
            for ext in [".png", ".svg", ""] {
                let candidate = dir.join(format!("{icon_name}{ext}"));
                if candidate.is_file() {
                    found = Some(candidate);
                    break 'outer;
                }
            }
        }
    }

    cache.insert(icon_name.to_string(), found.clone());
    found
}

pub fn scan_directory_items(dir: &Path, source_tag: &str, limit: usize) -> Vec<DesktopIconItem> {
    let Ok(entries) = fs::read_dir(dir) else {
        return Vec::new();
    };

    let mut icon_cache = HashMap::new();
    let mut items = Vec::new();

    for entry in entries.flatten() {
        if items.len() >= limit {
            break;
        }
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name.starts_with('.') || file_name.eq_ignore_ascii_case("desktop.ini") {
            continue;
        }

        let path = entry.path();
        let is_dir = path.is_dir();
        let mut name = file_name.clone();
        let mut ext = if is_dir {
            "DIR".to_string()
        } else {
            path.extension()
                .and_then(|e| e.to_str())
                .map(|s| s.to_ascii_uppercase())
                .unwrap_or_else(|| "FILE".to_string())
        };
        let mut icon_image = None;

        if file_name.ends_with(".desktop") {
            if let Some(parsed) = parse_desktop_file(&path) {
                name = parsed.name;
                ext = "APP".to_string();
                if let Some(icon_name) = parsed.icon {
                    if let Some(icon_path) = resolve_linux_icon_file(&icon_name, &mut icon_cache) {
                        icon_image = load_image_from_path(&icon_path, 96);
                    }
                }
            }
        } else if matches!(ext.as_str(), "PNG" | "JPG" | "JPEG" | "WEBP" | "SVG" | "ICO") {
            icon_image = load_image_from_path(&path, 96);
        }

        items.push(DesktopIconItem {
            id: format!("{source_tag}:{}", path.display()),
            accent: pick_accent(&name),
            name,
            ext,
            icon_image,
        });
    }

    items
}

pub fn scan_desktop_items() -> (PathBuf, Vec<DesktopIconItem>) {
    let dir = get_desktop_directory();
    let items = scan_directory_items(&dir, "desktop", 15);
    (dir, items)
}

pub fn scan_installed_apps(limit: usize) -> Vec<DesktopIconItem> {
    let mut with_icon = Vec::new();
    let mut without_icon = Vec::new();
    let mut seen = HashSet::new();
    let mut icon_cache = HashMap::new();

    #[cfg(target_os = "linux")]
    {
        let home = home_dir();
        let app_dirs = [
            home.join(".local/share/applications"),
            PathBuf::from("/usr/share/applications"),
            PathBuf::from("/var/lib/snapd/desktop/applications"),
            PathBuf::from("/var/lib/flatpak/exports/share/applications"),
        ];

        for dir in &app_dirs {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("desktop") {
                    continue;
                }
                let Some(parsed) = parse_desktop_file(&path) else {
                    continue;
                };
                if parsed.no_display || !parsed.is_app || !seen.insert(parsed.name.clone()) {
                    continue;
                }

                let icon_image = parsed
                    .icon
                    .as_deref()
                    .and_then(|ic| resolve_linux_icon_file(ic, &mut icon_cache))
                    .and_then(|p| load_image_from_path(&p, 96));

                let item = DesktopIconItem {
                    id: format!("app:{}", path.display()),
                    accent: pick_accent(&parsed.name),
                    name: parsed.name,
                    ext: "APP".to_string(),
                    icon_image,
                };

                if item.icon_image.is_some() {
                    with_icon.push(item);
                } else {
                    without_icon.push(item);
                }

                // Stop scanning early once we have plenty of rich icon apps
                if with_icon.len() >= limit * 2 {
                    break;
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(entries) = fs::read_dir("/Applications") {
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("app") {
                    continue;
                }
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                if !seen.insert(name.clone()) {
                    continue;
                }
                without_icon.push(DesktopIconItem {
                    id: format!("app:{}", path.display()),
                    accent: pick_accent(&name),
                    name,
                    ext: "APP".to_string(),
                    icon_image: None,
                });
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        let dirs = [
            std::env::var_os("ProgramData")
                .map(|p| PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs")),
            std::env::var_os("APPDATA")
                .map(|p| PathBuf::from(p).join("Microsoft\\Windows\\Start Menu\\Programs")),
        ];
        for dir in dirs.into_iter().flatten() {
            let Ok(entries) = fs::read_dir(dir) else {
                continue;
            };
            for entry in entries.flatten() {
                let path = entry.path();
                if path.extension().and_then(|e| e.to_str()) != Some("lnk") {
                    continue;
                }
                let name = path
                    .file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned();
                if !seen.insert(name.clone()) {
                    continue;
                }
                without_icon.push(DesktopIconItem {
                    id: format!("app:{}", path.display()),
                    accent: pick_accent(&name),
                    name,
                    ext: "APP".to_string(),
                    icon_image: None,
                });
            }
        }
    }

    // Light deterministic shuffle using timestamp nanos so every launch feels fresh
    let seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as usize)
        .unwrap_or(42);
    simple_shuffle(&mut with_icon, seed);
    simple_shuffle(&mut without_icon, seed.wrapping_add(17));

    with_icon.into_iter().chain(without_icon).take(limit).collect()
}

fn simple_shuffle<T>(slice: &mut [T], mut state: usize) {
    if slice.len() <= 1 {
        return;
    }
    for i in (1..slice.len()).rev() {
        state = state.wrapping_mul(1103515245).wrapping_add(12345);
        let j = (state >> 16) % (i + 1);
        slice.swap(i, j);
    }
}

pub fn load_wallpaper_image() -> Option<ColorImage> {
    #[cfg(target_os = "linux")]
    {
        for key in ["picture-uri-dark", "picture-uri"] {
            if let Ok(output) = Command::new("gsettings")
                .args(["get", "org.gnome.desktop.background", key])
                .output()
            {
                if !output.status.success() {
                    continue;
                }
                let raw = String::from_utf8_lossy(&output.stdout).trim().to_string();
                let cleaned = raw.trim_matches('\'');
                if cleaned.is_empty() || cleaned == "none" {
                    continue;
                }
                let file_str = cleaned.strip_prefix("file://").unwrap_or(cleaned);
                let decoded = percent_decode(file_str);
                let path = PathBuf::from(decoded);
                if path.is_file() {
                    if let Some(img) = load_image_from_path(&path, 1920) {
                        return Some(img);
                    }
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(output) = Command::new("osascript")
            .args([
                "-e",
                "tell application \"Finder\" to get POSIX path of (desktop picture as alias)",
            ])
            .output()
        {
            if output.status.success() {
                let path = PathBuf::from(String::from_utf8_lossy(&output.stdout).trim());
                return load_image_from_path(&path, 1920);
            }
        }
    }

    #[cfg(target_os = "windows")]
    {
        if let Ok(output) = Command::new("reg")
            .args(["query", "HKCU\\Control Panel\\Desktop", "/v", "WallPaper"])
            .output()
        {
            if output.status.success() {
                let text = String::from_utf8_lossy(&output.stdout);
                for line in text.lines() {
                    if let Some(idx) = line.find("REG_SZ") {
                        let path = PathBuf::from(line[idx + 6..].trim());
                        if let Some(img) = load_image_from_path(&path, 1920) {
                            return Some(img);
                        }
                    }
                }
            }
        }
    }

    None
}

/// Captures the current live desktop screen 1:1 BEFORE opening the overlay window,
/// so the game blends seamlessly into the user's existing desktop without looking
/// like a separate opaque window (even on VMs / compositors where OpenGL alpha fails).
pub fn capture_live_screen() -> Option<ColorImage> {
    #[cfg(target_os = "linux")]
    {
        if let Some(img) = capture_x11_root_screen() {
            return Some(img);
        }
        // Fallback via ImageMagick `import` if X11 direct capture wasn't available
        if let Ok(out) = Command::new("import")
            .args(["-window", "root", "png:-"])
            .output()
        {
            if out.status.success() && !out.stdout.is_empty() {
                if let Ok(dyn_img) = image::load_from_memory(&out.stdout) {
                    let rgba = dyn_img.to_rgba8();
                    let size = [rgba.width() as usize, rgba.height() as usize];
                    return Some(ColorImage::from_rgba_unmultiplied(size, rgba.as_raw()));
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        let tmp = std::env::temp_dir().join("desktop-billiards-live-screen.png");
        if Command::new("screencapture")
            .args(["-x", "-t", "png"])
            .arg(&tmp)
            .status()
            .map(|s| s.success())
            .unwrap_or(false)
        {
            let img = load_image_from_path(&tmp, 0);
            let _ = fs::remove_file(&tmp);
            return img;
        }
    }

    None
}

#[cfg(target_os = "linux")]
fn capture_x11_root_screen() -> Option<ColorImage> {
    use x11rb::connection::Connection;
    use x11rb::protocol::xproto::{ConnectionExt, ImageFormat};

    let (conn, screen_num) = x11rb::connect(None).ok()?;
    let screen = &conn.setup().roots[screen_num];
    let w = screen.width_in_pixels;
    let h = screen.height_in_pixels;
    if w == 0 || h == 0 {
        return None;
    }

    let reply = conn
        .get_image(ImageFormat::Z_PIXMAP, screen.root, 0, 0, w, h, u32::MAX)
        .ok()?
        .reply()
        .ok()?;

    let pixel_count = (w as usize) * (h as usize);
    if reply.data.len() != pixel_count * 4 {
        return None;
    }

    // X11 24/32-bit ZPixmap on little-endian is BGRX/BGRA -> convert to RGBA
    let mut rgba = Vec::with_capacity(pixel_count * 4);
    for px in reply.data.chunks_exact(4) {
        rgba.push(px[2]); // R
        rgba.push(px[1]); // G
        rgba.push(px[0]); // B
        rgba.push(255);   // A
    }

    Some(ColorImage::from_rgba_unmultiplied(
        [w as usize, h as usize],
        &rgba,
    ))
}

pub fn pick_folder_native() -> Option<PathBuf> {
    #[cfg(target_os = "linux")]
    {
        if let Ok(out) = Command::new("zenity")
            .args(["--file-selection", "--directory", "--title=选择文件夹作为桌球球池"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
        if let Ok(out) = Command::new("kdialog")
            .args(["--getexistingdirectory", "."])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
    }

    #[cfg(target_os = "macos")]
    {
        if let Ok(out) = Command::new("osascript")
            .args(["-e", "POSIX path of (choose folder)"])
            .output()
        {
            if out.status.success() {
                let s = String::from_utf8_lossy(&out.stdout).trim().to_string();
                if !s.is_empty() {
                    return Some(PathBuf::from(s));
                }
            }
        }
    }

    None
}

fn percent_decode(input: &str) -> String {
    let bytes = input.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' && i + 2 < bytes.len() {
            if let (Some(h), Some(l)) = (hex_val(bytes[i + 1]), hex_val(bytes[i + 2])) {
                out.push((h << 4) | l);
                i += 3;
                continue;
            }
        }
        out.push(bytes[i]);
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn hex_val(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
