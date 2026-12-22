use std::env;
use std::fs::{self, File};
use std::io::Write;
use std::path::{Path, PathBuf};

use image::codecs::png::PngEncoder;
use image::imageops::FilterType;
use image::{ColorType, DynamicImage, GenericImageView, ImageEncoder, RgbaImage};

const UAC_MANIFEST: &str = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>
<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0">
  <assemblyIdentity
    version="2.0.0.0"
    processorArchitecture="*"
    name="SVHYPERX.RAMX.V2"
    type="win32"
  />
  <description>RAM X V2 — Ultimate Memory Engine (SVHYPER-X)</description>
  <trustInfo xmlns="urn:schemas-microsoft-com:asm.v3">
    <security>
      <requestedPrivileges>
        <requestedExecutionLevel level="requireAdministrator" uiAccess="false" />
      </requestedPrivileges>
    </security>
  </trustInfo>
  <compatibility xmlns="urn:schemas-microsoft-com:compatibility.v1">
    <application>
      <supportedOS Id="{8e0f7a12-bfb3-4fe8-b9a5-48fd50a15a9a}" />
      <supportedOS Id="{1f676c76-80e1-4239-95bb-83d0f6d0da78}" />
      <supportedOS Id="{4a2f28e3-53b9-4441-ba9c-d69d4a4a6e38}" />
    </application>
  </compatibility>
  <application xmlns="urn:schemas-microsoft-com:asm.v3">
    <windowsSettings>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
    </windowsSettings>
  </application>
</assembly>
"#;

const ICO_SIZES: &[u32] = &[16, 24, 32, 48, 64, 128, 256];

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=assets/logo.jpg");
    println!("cargo:rerun-if-changed=assets/logo.jpeg");
    println!("cargo:rerun-if-changed=assets/DarkestCurse.otf");

    let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR missing"));
    let logo_path = locate_logo_asset();

    let src_img = image::open(&logo_path)
        .unwrap_or_else(|e| panic!("failed to open {}: {e}", logo_path.display()));
    let cropped = center_crop_square(&src_img);
    // Pre-scale huge source images once to 512x512 so Lanczos3 icon generation is crisp and instant.
    let square_src = if cropped.width() > 512 {
        cropped.resize_exact(512, 512, FilterType::Lanczos3)
    } else {
        cropped
    };

    // Pre-render compact raw RGBA assets for runtime (zero JPEG/PNG decoder in final binary).
    let tray_32 = render_squircle_icon(&square_src, 32);
    let window_64 = render_squircle_icon(&square_src, 64);
    let header_96 = render_squircle_icon(&square_src, 96);

    fs::write(out_dir.join("tray_32.rgba"), tray_32.as_raw()).expect("failed to write tray_32.rgba");
    fs::write(out_dir.join("window_64.rgba"), window_64.as_raw())
        .expect("failed to write window_64.rgba");
    fs::write(out_dir.join("header_96.rgba"), header_96.as_raw())
        .expect("failed to write header_96.rgba");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }

    // Build crisp multi-resolution PNG-compressed Windows .ico and embed via winresource.
    let ico_path = out_dir.join("ram_x_v2.ico");
    write_png_compressed_ico(&ico_path, &square_src, ICO_SIZES)
        .expect("failed to write ram_x_v2.ico");

    let mut res = winresource::WindowsResource::new();
    res.set_icon(ico_path.to_str().expect("valid UTF-8 ico path"));
    res.set_manifest(UAC_MANIFEST);
    res.set("ProductName", "RAM X V2");
    res.set("FileDescription", "RAM X V2 — Ultimate Memory Engine");
    res.set("CompanyName", "SVHYPER-X");
    res.set("OriginalFilename", "ram-x-v2.exe");
    res.set("InternalName", "ram-x-v2");
    res.set("LegalCopyright", "Copyright (c) SVHYPER-X");
    res.set_version_info(winresource::VersionInfo::FILEVERSION, 0x0002_0000_0000_0000);
    res.set_version_info(
        winresource::VersionInfo::PRODUCTVERSION,
        0x0002_0000_0000_0000,
    );

    res.compile()
        .expect("failed to compile Windows resources (rc.exe)");
}

fn locate_logo_asset() -> PathBuf {
    for candidate in ["assets/logo.jpg", "assets/logo.jpeg"] {
        let p = Path::new(candidate);
        if p.exists() {
            return p.to_path_buf();
        }
    }
    panic!("Logo asset not found! Place your image at assets/logo.jpg or assets/logo.jpeg");
}

fn center_crop_square(img: &DynamicImage) -> DynamicImage {
    let (w, h) = img.dimensions();
    if w == h {
        return img.clone();
    }
    let side = w.min(h);
    let x = (w - side) / 2;
    let y = (h - side) / 2;
    img.crop_imm(x, y, side, side)
}

/// Resizes using Lanczos3 and applies a 4x4 supersampled anti-aliased rounded-square
/// (squircle, 22% corner radius) alpha mask with a subtle crisp 1px inner border.
fn render_squircle_icon(square_src: &DynamicImage, size: u32) -> RgbaImage {
    let mut img = square_src
        .resize_exact(size, size, FilterType::Lanczos3)
        .to_rgba8();

    let s = size as f32;
    let half = s * 0.5;
    let inset = (s * 0.01).clamp(0.25, 1.0);
    let half_box = half - inset;
    let radius = s * 0.22;
    let border_w = (s * 0.022).clamp(0.85, 1.8);

    const SUB: usize = 4;
    let inv_sub = 1.0 / (SUB as f32);
    let inv_samples = 1.0 / ((SUB * SUB) as f32);

    // Subtle cool metallic silver-slate inner border tint so dark icons stand out on both Light & Dark UI.
    const BORDER_R: f32 = 208.0;
    const BORDER_G: f32 = 222.0;
    const BORDER_B: f32 = 238.0;
    const BORDER_STRENGTH: f32 = 0.24;

    for y in 0..size {
        for x in 0..size {
            let mut inside_hits = 0.0_f32;
            let mut border_hits = 0.0_f32;

            for sy in 0..SUB {
                for sx in 0..SUB {
                    let px = x as f32 + (sx as f32 + 0.5) * inv_sub;
                    let py = y as f32 + (sy as f32 + 0.5) * inv_sub;

                    let dx = (px - half).abs();
                    let dy = (py - half).abs();
                    let inner_x = dx - (half_box - radius);
                    let inner_y = dy - (half_box - radius);
                    let qx = inner_x.max(0.0);
                    let qy = inner_y.max(0.0);
                    let dist = (qx * qx + qy * qy).sqrt() + inner_x.max(inner_y).min(0.0) - radius;

                    if dist <= 0.0 {
                        inside_hits += 1.0;
                        if dist >= -border_w {
                            border_hits += 1.0;
                        }
                    }
                }
            }

            let cov = (inside_hits * inv_samples).clamp(0.0, 1.0);
            let px = img.get_pixel_mut(x, y);

            if cov <= 0.001 {
                px.0 = [0, 0, 0, 0];
                continue;
            }

            let border_frac = if inside_hits > 0.0 {
                (border_hits / inside_hits) * BORDER_STRENGTH
            } else {
                0.0
            };

            let r = px.0[0] as f32 * (1.0 - border_frac) + BORDER_R * border_frac;
            let g = px.0[1] as f32 * (1.0 - border_frac) + BORDER_G * border_frac;
            let b = px.0[2] as f32 * (1.0 - border_frac) + BORDER_B * border_frac;
            let a = (px.0[3] as f32 * cov).round().clamp(0.0, 255.0) as u8;

            px.0 = [
                r.round().clamp(0.0, 255.0) as u8,
                g.round().clamp(0.0, 255.0) as u8,
                b.round().clamp(0.0, 255.0) as u8,
                a,
            ];
        }
    }

    img
}

/// Writes a multi-resolution Windows .ico file using PNG-compressed frames for crispness & tiny size.
fn write_png_compressed_ico(
    path: &PathBuf,
    square_src: &DynamicImage,
    sizes: &[u32],
) -> std::io::Result<()> {
    let mut frames: Vec<(u32, Vec<u8>)> = Vec::with_capacity(sizes.len());
    for &size in sizes {
        let rgba = render_squircle_icon(square_src, size);
        let mut png_bytes = Vec::new();
        let encoder = PngEncoder::new(&mut png_bytes);
        encoder
            .write_image(rgba.as_raw(), size, size, ColorType::Rgba8.into())
            .expect("failed to encode PNG frame for ICO");
        frames.push((size, png_bytes));
    }

    let mut out = Vec::new();
    // ICONDIR header (6 bytes)
    out.extend_from_slice(&0u16.to_le_bytes()); // Reserved
    out.extend_from_slice(&1u16.to_le_bytes()); // Type = 1 (ICO)
    out.extend_from_slice(&(frames.len() as u16).to_le_bytes());

    let mut offset = 6u32 + (frames.len() as u32) * 16u32;
    for &(size, ref data) in &frames {
        let dim = if size >= 256 { 0u8 } else { size as u8 };
        out.push(dim); // Width (0 encodes 256)
        out.push(dim); // Height (0 encodes 256)
        out.push(0); // Color palette count
        out.push(0); // Reserved
        out.extend_from_slice(&1u16.to_le_bytes()); // Color planes
        out.extend_from_slice(&32u16.to_le_bytes()); // Bits per pixel
        out.extend_from_slice(&(data.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += data.len() as u32;
    }

    for (_, data) in frames {
        out.extend_from_slice(&data);
    }

    let mut file = File::create(path)?;
    file.write_all(&out)
}
