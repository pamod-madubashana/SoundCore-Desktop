use std::fs;
use std::io::Cursor;
use std::path::Path;

fn main() {
    let manifest_dir = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    let devices_dir = Path::new(&manifest_dir).join("assets/devices");
    let out_dir = std::env::var("OUT_DIR").unwrap();
    let dest = Path::new(&out_dir).join("embedded_devices.rs");

    let mut entries: Vec<(String, String)> = Vec::new();

    if let Ok(read_dir) = fs::read_dir(&devices_dir) {
        for entry in read_dir.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "png") {
                let filename = path.file_name().unwrap().to_string_lossy().to_string();
                let abs_path = path.canonicalize().unwrap().to_string_lossy().to_string();
                // Use forward slashes for include_bytes on all platforms
                let abs_path = abs_path.replace('\\', "/");
                entries.push((filename, abs_path));
            }
        }
    }

    entries.sort_by(|a, b| a.0.cmp(&b.0));

    let thumb_dir = Path::new(&out_dir).join("device_thumbs");
    fs::create_dir_all(&thumb_dir).expect("failed to create device thumbnail dir");
    let embedded: Vec<(String, String)> = entries
        .iter()
        .map(|(filename, abs_path)| {
            let dest = thumb_dir.join(filename);
            let path = bake_device_thumbnail(abs_path, &dest);
            (filename.clone(), path)
        })
        .collect();

    let mut code = String::from(
        "/// Auto-generated embedded device images. DO NOT EDIT.\n\
         /// Returns pre-scaled 120x120 PNG bytes for the given filename, or None.\n\
         pub fn get_embedded_image(filename: &str) -> Option<&'static [u8]> {\n\
         match filename {\n",
    );

    for (filename, abs_path) in &embedded {
        code.push_str(&format!(
            "    \"{filename}\" => Some(include_bytes!(\"{abs_path}\")),\n"
        ));
    }

    code.push_str("    _ => None,\n}\n}\n");

    fs::write(&dest, code).expect("failed to write embedded_devices.rs");
    println!("cargo:rerun-if-changed=assets/devices");

    // Bake the window background PNG now (see bake_background below) so the
    // first paint only decodes static bytes instead of running the
    // gradient/glow/sheen/mask loops + PNG encode on the UI thread.
    bake_background(&out_dir);

    // 8 MiB main stack for all Windows builds. The old 64 MiB reserve was
    // only needed by the removed dx hot-patch flow and inflated commit/WS.
    #[cfg(windows)]
    println!("cargo:rustc-link-arg=/STACK:8388608");

    // Windows exe/window icon: PE resource ID 1 (gpui `load_icon` reads this).
    #[cfg(windows)]
    {
        let icons_dir = Path::new(&manifest_dir).join("assets/icons");
        let rc = icons_dir.join("app.rc");
        if rc.is_file() {
            println!("cargo:rerun-if-changed={}", rc.display());
            println!(
                "cargo:rerun-if-changed={}",
                icons_dir.join("icon.ico").display()
            );
            let _ = embed_resource::compile(&rc, embed_resource::ParamsIncludeDirs([icons_dir]));
        }
    }
}

fn bake_device_thumbnail(src: &str, dest: &Path) -> String {
    if let Ok(bytes) = fs::read(src) {
        if let Ok(img) = image::load_from_memory(&bytes) {
            let thumb = img.resize(120, 120, image::imageops::FilterType::Lanczos3);
            let mut out = Vec::new();
            if thumb
                .write_to(&mut Cursor::new(&mut out), image::ImageFormat::Png)
                .is_ok()
                && fs::write(dest, &out).is_ok()
            {
                return dest
                    .canonicalize()
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
            }
        }
    }

    let _ = fs::copy(src, dest);
    dest.canonicalize()
        .unwrap()
        .to_string_lossy()
        .replace('\\', "/")
}

/// Bake the HyperGlass-style frosted navy background PNG into
/// OUT_DIR/background.png: 400x560 logical @ scale 1.8 (720x1008, fits a
/// 1024x1024 atlas tile), corner radius 28 (shell::CORNER_RADIUS). The
/// alpha mask preserves the rounded popup shape on the transparent HWND.
fn bake_background(out_dir: &str) {
    const W: usize = 400;
    const H: usize = 560;
    const SCALE: f32 = 1.8;
    const CORNER_RADIUS: f32 = 28.0;

    fn lerp3(a: (u8, u8, u8), b: (u8, u8, u8), t: f32) -> (u8, u8, u8) {
        let t = t.clamp(0.0, 1.0);
        (
            (a.0 as f32 + (b.0 as f32 - a.0 as f32) * t) as u8,
            (a.1 as f32 + (b.1 as f32 - a.1 as f32) * t) as u8,
            (a.2 as f32 + (b.2 as f32 - a.2 as f32) * t) as u8,
        )
    }

    fn add_glow(
        buf: &mut [u8],
        w: usize,
        h: usize,
        cx: f32,
        cy: f32,
        radius: f32,
        color: (u8, u8, u8),
        peak: f32,
    ) {
        let px_c = cx * w as f32;
        let py_c = cy * h as f32;
        let pr = radius * (w as f32 + h as f32) * 0.5;
        let x0 = ((px_c - pr).max(0.0)) as usize;
        let x1 = ((px_c + pr).min(w as f32 - 1.0)) as usize;
        let y0 = ((py_c - pr).max(0.0)) as usize;
        let y1 = ((py_c + pr).min(h as f32 - 1.0)) as usize;
        for y in y0..=y1 {
            for x in x0..=x1 {
                let dx = x as f32 - px_c;
                let dy = y as f32 - py_c;
                let d = (dx * dx + dy * dy).sqrt() / pr;
                if d >= 1.0 {
                    continue;
                }
                let fall = (1.0 - d) * (1.0 - d);
                let a = fall * peak;
                let i = (y * w + x) * 4;
                let (cr, cg, cb) = color;
                for c in 0..3 {
                    let base = buf[i + c] as f32 / 255.0;
                    let gl = comps_color(c, cr, cg, cb) as f32 / 255.0;
                    let out = 1.0 - (1.0 - base) * (1.0 - gl * a);
                    buf[i + c] = (out * 255.0) as u8;
                }
            }
        }
    }

    fn comps_color(c: usize, cr: u8, cg: u8, cb: u8) -> u8 {
        match c {
            0 => cr,
            1 => cg,
            _ => cb,
        }
    }

    fn add_sheen(buf: &mut [u8], w: usize, h: usize) {
        for y in 0..h {
            let t = y as f32 / h as f32;
            let a = 0.065 + (0.02 - 0.065) * t;
            for x in 0..w {
                let i = (y * w + x) * 4;
                for c in 0..3 {
                    let base = buf[i + c] as f32;
                    buf[i + c] = (base + (255.0 - base) * a) as u8;
                }
            }
        }
    }

    fn add_frost_grain(buf: &mut [u8], w: usize, h: usize) {
        for y in 0..h {
            for x in 0..w {
                let mut hash =
                    (x as u32).wrapping_mul(374761393) ^ (y as u32).wrapping_mul(668265263);
                hash = (hash ^ (hash >> 13)).wrapping_mul(1274126177);
                let delta = (((hash ^ (hash >> 16)) & 255) as f32 / 255.0 - 0.5) * 5.0;
                let i = (y * w + x) * 4;
                for c in 0..3 {
                    buf[i + c] = (buf[i + c] as f32 + delta).clamp(0.0, 255.0) as u8;
                }
            }
        }
    }

    fn round_rect_sdf(x: usize, y: usize, r: f32, hw: f32, hh: f32) -> f32 {
        let dx = x as f32 + 0.5 - hw;
        let dy = y as f32 + 0.5 - hh;
        let qx = dx.abs() - hw + r;
        let qy = dy.abs() - hh + r;
        let ax = qx.max(0.0);
        let ay = qy.max(0.0);
        (ax * ax + ay * ay).sqrt() + qx.max(qy).min(0.0) - r
    }

    fn mask_rounded_rect(buf: &mut [u8], w: usize, h: usize) {
        let r = CORNER_RADIUS * SCALE;
        let hw = w as f32 * 0.5;
        let hh = h as f32 * 0.5;
        let aa = SCALE;
        for y in 0..h {
            for x in 0..w {
                let sdf = round_rect_sdf(x, y, r, hw, hh);
                let i = (y * w + x) * 4;
                if sdf >= 0.0 {
                    buf[i + 3] = 0;
                } else if sdf > -aa {
                    let cover = (-sdf / aa).clamp(0.0, 1.0);
                    buf[i + 3] = (buf[i + 3] as f32 * cover) as u8;
                }
            }
        }
    }

    let w = (W as f32 * SCALE) as usize;
    let h = (H as f32 * SCALE) as usize;
    let mut buf = vec![0u8; w * h * 4];
    let c0 = (0x0bu8, 0x11u8, 0x1du8);
    let c1 = (0x0du8, 0x16u8, 0x26u8);
    let c2 = (0x12u8, 0x1du8, 0x30u8);
    for y in 0..h {
        for x in 0..w {
            let t = (x as f32 / w as f32 + y as f32 / h as f32) * 0.5;
            let (r, g, b) = if t < 0.55 {
                let u = t / 0.55;
                lerp3(c0, c1, u)
            } else {
                let u = (t - 0.55) / 0.45;
                lerp3(c1, c2, u)
            };
            let i = (y * w + x) * 4;
            buf[i] = r;
            buf[i + 1] = g;
            buf[i + 2] = b;
            buf[i + 3] = 255u8;
        }
    }
    add_glow(&mut buf, w, h, 0.875, 0.10, 0.62, (0x60, 0xcd, 0xff), 0.18);
    add_glow(&mut buf, w, h, 0.12, 0.90, 0.65, (0x5b, 0x8c, 0xff), 0.20);
    add_sheen(&mut buf, w, h);
    add_frost_grain(&mut buf, w, h);
    mask_rounded_rect(&mut buf, w, h);

    let mut out = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut out, w as u32, h as u32);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().expect("png header");
        writer.write_image_data(&buf).expect("png data");
    }
    let dest = Path::new(out_dir).join("background.png");
    fs::write(&dest, &out).expect("failed to write background.png");
}
