//! Logo de BatteryCheck, dessiné par le code (aucun fichier image à fournir).
//!
//! Utilisé pour l'icône de la fenêtre (`main.rs`) et pour l'icône de l'exécutable (`build.rs`).

/// Tuile arrondie en dégradé indigo → violet, batterie blanche et niveau vert.
/// Renvoie des pixels RGBA (non prémultipliés), ligne par ligne.
pub fn render(size: u32) -> Vec<u8> {
    const SS: u32 = 4; // sur-échantillonnage pour lisser les bords
    let mut out = vec![0u8; (size * size * 4) as usize];
    let s = size as f32;

    for py in 0..size {
        for px in 0..size {
            let mut acc = [0.0f32; 4]; // RGB prémultiplié + alpha
            for sy in 0..SS {
                for sx in 0..SS {
                    let u = (px as f32 + (sx as f32 + 0.5) / SS as f32) / s;
                    let v = (py as f32 + (sy as f32 + 0.5) / SS as f32) / s;
                    if let Some(c) = sample(u, v) {
                        acc[0] += c[0];
                        acc[1] += c[1];
                        acc[2] += c[2];
                        acc[3] += 1.0;
                    }
                }
            }
            let n = (SS * SS) as f32;
            let i = ((py * size + px) * 4) as usize;
            if acc[3] > 0.0 {
                out[i] = (acc[0] / acc[3] * 255.0).round() as u8;
                out[i + 1] = (acc[1] / acc[3] * 255.0).round() as u8;
                out[i + 2] = (acc[2] / acc[3] * 255.0).round() as u8;
                out[i + 3] = (acc[3] / n * 255.0).round() as u8;
            }
        }
    }
    out
}

fn rounded(u: f32, v: f32, x0: f32, y0: f32, x1: f32, y1: f32, r: f32) -> bool {
    if u < x0 || u > x1 || v < y0 || v > y1 {
        return false;
    }
    let cx = u.clamp(x0 + r, x1 - r);
    let cy = v.clamp(y0 + r, y1 - r);
    (u - cx).powi(2) + (v - cy).powi(2) <= r * r
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

fn rgb(hex: u32) -> [f32; 3] {
    [
        ((hex >> 16) & 0xFF) as f32 / 255.0,
        ((hex >> 8) & 0xFF) as f32 / 255.0,
        (hex & 0xFF) as f32 / 255.0,
    ]
}

/// Couleur du logo au point (u, v) de [0, 1]², ou `None` si transparent.
fn sample(u: f32, v: f32) -> Option<[f32; 3]> {
    if !rounded(u, v, 0.02, 0.02, 0.98, 0.98, 0.23) {
        return None;
    }
    let white = [1.0, 1.0, 1.0];

    // Batterie : contour blanc, borne, niveau vert.
    let (bx0, by0, bx1, by1) = (0.19, 0.31, 0.73, 0.69);
    let stroke = 0.055;
    let in_body = rounded(u, v, bx0, by0, bx1, by1, 0.09);
    let in_hole = rounded(
        u,
        v,
        bx0 + stroke,
        by0 + stroke,
        bx1 - stroke,
        by1 - stroke,
        0.045,
    );
    if in_body && !in_hole {
        return Some(white);
    }
    if rounded(u, v, 0.755, 0.43, 0.815, 0.57, 0.025) {
        return Some(white);
    }
    let gap = stroke + 0.04;
    if rounded(
        u,
        v,
        bx0 + gap,
        by0 + gap,
        bx0 + gap + 0.27,
        by1 - gap,
        0.03,
    ) {
        return Some(mix(rgb(0x34D399), rgb(0x10B981), (v - by0) / (by1 - by0)));
    }

    // Fond : dégradé diagonal indigo → violet, léger reflet en haut.
    let t = ((u + v) / 2.0).clamp(0.0, 1.0);
    let base = mix(rgb(0x4F46E5), rgb(0x7C3AED), t);
    let shine = (0.35 - v).max(0.0) * 0.35;
    Some(mix(base, white, shine))
}

/// Fichier .ico (images BMP 32 bits) contenant plusieurs tailles.
#[allow(dead_code)]
pub fn ico(sizes: &[u32]) -> Vec<u8> {
    let images: Vec<Vec<u8>> = sizes.iter().map(|&s| bmp_entry(s)).collect();
    let mut out = Vec::new();
    out.extend_from_slice(&[0, 0, 1, 0]);
    out.extend_from_slice(&(sizes.len() as u16).to_le_bytes());
    let mut offset = 6 + 16 * sizes.len() as u32;
    for (&s, img) in sizes.iter().zip(&images) {
        let dim = if s >= 256 { 0 } else { s as u8 };
        out.extend_from_slice(&[dim, dim, 0, 0, 1, 0, 32, 0]);
        out.extend_from_slice(&(img.len() as u32).to_le_bytes());
        out.extend_from_slice(&offset.to_le_bytes());
        offset += img.len() as u32;
    }
    for img in images {
        out.extend_from_slice(&img);
    }
    out
}

fn bmp_entry(size: u32) -> Vec<u8> {
    let rgba = render(size);
    let mask_row = size.div_ceil(32) * 4;
    let mut out = Vec::new();
    // BITMAPINFOHEADER (hauteur doublée : image + masque).
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&(size as i32).to_le_bytes());
    out.extend_from_slice(&(2 * size as i32).to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&[0u8; 24]);
    // Pixels BGRA, de bas en haut.
    for y in (0..size).rev() {
        for x in 0..size {
            let i = ((y * size + x) * 4) as usize;
            out.extend_from_slice(&[rgba[i + 2], rgba[i + 1], rgba[i], rgba[i + 3]]);
        }
    }
    out.extend(std::iter::repeat_n(0u8, (mask_row * size) as usize));
    out
}
