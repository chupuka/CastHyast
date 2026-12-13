fn main() {
    generate_icons();
    #[cfg(windows)]
    {
        winresource::WindowsResource::new()
            .set_icon("assets/icon.ico")
            .compile()
            .expect("Не удалось встроить иконку в исполняемый файл");
    }
    println!("cargo:rerun-if-changed=build.rs");
}

fn generate_icons() {
    let dir = std::path::Path::new("assets");
    std::fs::create_dir_all(dir).expect("Не удалось создать каталог assets");
    let sizes = [256u32, 48, 32, 16];
    let mut pngs: Vec<(u32, Vec<u8>)> = Vec::new();
    for &size in &sizes {
        let mut buf = Vec::new();
        image::DynamicImage::ImageRgba8(make_icon(size))
            .write_to(&mut std::io::Cursor::new(&mut buf), image::ImageFormat::Png)
            .expect("Не удалось закодировать PNG иконки");
        pngs.push((size, buf));
    }
    std::fs::write(dir.join("icon.png"), &pngs[0].1).expect("Не удалось записать icon.png");
    let mut ico: Vec<u8> = Vec::new();
    ico.extend_from_slice(&0u16.to_le_bytes());
    ico.extend_from_slice(&1u16.to_le_bytes());
    ico.extend_from_slice(&(pngs.len() as u16).to_le_bytes());
    let mut offset = (6 + 16 * pngs.len()) as u32;
    for (size, data) in &pngs {
        let dim = if *size >= 256 { 0 } else { *size as u8 };
        ico.extend_from_slice(&[dim, dim, 0, 0]);
        ico.extend_from_slice(&1u16.to_le_bytes());
        ico.extend_from_slice(&32u16.to_le_bytes());
        ico.extend_from_slice(&(data.len() as u32).to_le_bytes());
        ico.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }
    for (_, data) in &pngs {
        ico.extend_from_slice(data);
    }
    std::fs::write(dir.join("icon.ico"), ico).expect("Не удалось записать icon.ico");
}

fn make_icon(size: u32) -> image::RgbaImage {
    let s = size as f32;
    let mut img = image::RgbaImage::new(size, size);
    let radius = 0.22f32;
    let bars: [(f32, f32); 5] = [
        (-0.32, 0.34),
        (-0.16, 0.58),
        (0.0, 0.44),
        (0.16, 0.68),
        (0.32, 0.38),
    ];
    for y in 0..size {
        for x in 0..size {
            let fx = x as f32 / s;
            let fy = y as f32 / s;
            if !inside_rounded(fx, fy, radius) {
                continue;
            }
            let t = (fx + fy) / 2.0;
            let (mut r, mut g, mut b) = if t < 0.5 {
                lerp_rgb((24.0, 22.0, 36.0), (86.0, 60.0, 144.0), t * 2.0)
            } else {
                lerp_rgb((86.0, 60.0, 144.0), (22.0, 104.0, 132.0), (t - 0.5) * 2.0)
            };
            let dx = fx - 0.5;
            let dy = fy - 0.5;
            let glow = (-(dx * dx + dy * dy) * 6.0).exp() * 64.0;
            r += glow * 0.7;
            g += glow * 0.6;
            b += glow;
            let mut pixel = [r as u8, g as u8, b as u8, 255u8];
            for (bx, bh) in bars {
                if inside_bar(fx, fy, bx, bh) {
                    pixel = [240, 244, 255, 255];
                    break;
                }
            }
            img.put_pixel(x, y, image::Rgba(pixel));
        }
    }
    img
}

fn inside_rounded(fx: f32, fy: f32, radius: f32) -> bool {
    let cx = fx.clamp(radius, 1.0 - radius);
    let cy = fy.clamp(radius, 1.0 - radius);
    let dx = fx - cx;
    let dy = fy - cy;
    dx * dx + dy * dy <= radius * radius
}

fn inside_bar(fx: f32, fy: f32, bx: f32, bh: f32) -> bool {
    let half_w = 0.045f32;
    let half_h = bh / 2.0;
    let radius = 0.045f32;
    let x = fx - 0.5 - bx;
    let y = fy - 0.5;
    if x.abs() > half_w || y.abs() > half_h {
        return false;
    }
    let ix = x.abs() - (half_w - radius);
    let iy = y.abs() - (half_h - radius);
    ix <= 0.0 || iy <= 0.0 || ix * ix + iy * iy <= radius * radius
}

fn lerp_rgb(a: (f32, f32, f32), b: (f32, f32, f32), t: f32) -> (f32, f32, f32) {
    (
        a.0 + (b.0 - a.0) * t,
        a.1 + (b.1 - a.1) * t,
        a.2 + (b.2 - a.2) * t,
    )
}
