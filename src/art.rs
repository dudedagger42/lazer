use windows_sys::Win32::Graphics::Gdi::*;

// Row bounds for the left thumb rest, left shell edge and right shell edge.
const SHAPE: [[f32; 4]; 18] = [
    [3., 74., 74., 104.],
    [5., 54., 54., 119.],
    [10., 39., 39., 132.],
    [17., 33., 33., 139.],
    [30., 30., 30., 142.],
    [52., 28., 28., 144.],
    [75., 24., 30., 143.],
    [96., 20., 34., 141.],
    [116., 13., 36., 142.],
    [137., 5., 36., 146.],
    [149., 4., 34., 148.],
    [162., 10., 32., 148.],
    [177., 21., 33., 145.],
    [191., 35., 38., 139.],
    [202., 49., 49., 129.],
    [211., 64., 64., 114.],
    [216., 78., 78., 101.],
    [217., 87., 87., 94.],
];

fn gray(n: f32) -> u32 {
    (n.clamp(0., 255.) as u32) * 0x010101
}
fn pixel(x: f32, y: f32, bounds: [f32; 3], zones: [u32; 3]) -> Option<u32> {
    let [left, shell, right] = bounds;
    let edge = (x - left).min(right - x).min((217. - y) * 1.35);
    if edge < 0. {
        return None;
    }
    let u = x - 87.;
    let a = u.abs();
    let side = (x - shell).min(right - x);
    let light = 1. - ((x - 69.) / 80.).powi(2);
    let base = 26. + light * 19. + (1. - (y - 104.).abs() / 125.) * 10.;
    let grain = ((x as i32 * 137 + y as i32 * 83) % 7) as f32;
    let color = if edge < 0.8 {
        gray(12.)
    } else if edge < 3.4 && y > 29. {
        zones[2]
    } else if edge < 5. {
        gray(8.)
    } else if side < 0. {
        if (x + 0.13 * y - 39.).abs() < 4. && (70.0..109.).contains(&y) {
            gray(if (y - 88.).abs() < 1. { 5. } else { 63. })
        } else {
            gray(20. + grain + if (x + y * 0.45) % 5. < 1. { 12. } else { 0. })
        }
    } else if side < 3. {
        gray(9.)
    } else if side < 5. {
        gray(71.)
    } else if side < 10. && y > 56. && y < 178. {
        gray(16. + grain)
    } else if a < 12. && (26.0..68.).contains(&y) {
        if a > 9. || !(29.0..65.).contains(&y) {
            gray(6.)
        } else if a > 6.5 {
            zones[0]
        } else {
            gray(if (y - 29.) % 4. < 1.3 {
                8.
            } else {
                65. - a * 5.
            })
        }
    } else if a < 8. && (71.0..104.).contains(&y) {
        let t = (y - 71.) % 16.5;
        gray(if a > 6. || t < 2. {
            5.
        } else if t < 3.5 {
            91.
        } else {
            31.
        })
    } else if y < 108. - a * 0.57 {
        let gap = if y < 19. {
            2.
        } else if y < 68. {
            14.
        } else {
            10.
        };
        if a < gap {
            gray(12.)
        } else if a < gap + 1.5 {
            gray(86.)
        } else if y < 11. + a * 0.105 {
            gray(22.)
        } else if y < 13. + a * 0.105 {
            gray(94.)
        } else {
            gray(base + grain + (a - 26.).abs() * 0.35 - 10.)
        }
    } else if y < 110. - a * 0.57 {
        gray(6.)
    } else if y < 111. - a * 0.57 {
        gray(71.)
    } else if (147.0..174.).contains(&y) && {
        let v = y - 147.;
        ((u + v * 0.47 - 2.).abs() < 2.6 && v < 15.)
            || ((u + v * 0.47 - 10.).abs() < 2.6 && v > 11.)
            || (a < 6. && (11.0..15.).contains(&v))
    } {
        zones[1]
    } else {
        gray(base + grain - ((y - 140.).max(0.) / 15.).powi(2) - (12. - side).max(0.) * 4.)
    };
    Some(color)
}

// Render from the same shape for the live DIB and the transparent PNG export.
fn raster(scale: usize, zones: [u32; 3]) -> Vec<u8> {
    let mut out = vec![0; 170 * 222 * scale * scale * 4];
    for (row, line) in out.chunks_exact_mut(170 * scale * 4).enumerate() {
        let y = row as f32 / scale as f32;
        let Some(pair) = SHAPE.windows(2).find(|p| p[0][0] <= y && y < p[1][0]) else {
            continue;
        };
        let f = (y - pair[0][0]) / (pair[1][0] - pair[0][0]);
        let bounds = std::array::from_fn(|i| pair[0][i + 1] * (1. - f) + pair[1][i + 1] * f);
        for (col, p) in line.as_chunks_mut::<4>().0.iter_mut().enumerate() {
            if let Some(c) = pixel(col as f32 / scale as f32, y, bounds, zones) {
                *p = (c | 0xff000000).to_le_bytes();
            }
        }
    }
    out
}

pub fn mouse(dc: HDC, x: i32, y: i32, colors: [u32; 3]) {
    let pixels = raster(2, colors);
    let mut dib = Vec::with_capacity(170 * 222);
    for row in pixels.as_chunks::<2720>().0 {
        for col in 0..170 {
            let mut rgb = [0u32; 3];
            for offset in [0, 4, 1360, 1364] {
                let p = &row[col * 8 + offset..];
                for k in 0..3 {
                    rgb[k] += if p[3] == 0 {
                        crate::PANEL.to_le_bytes()[k] as u32
                    } else {
                        p[k] as u32
                    };
                }
            }
            dib.push(((rgb[0] / 4) << 16) | ((rgb[1] / 4) << 8) | (rgb[2] / 4));
        }
    }
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = 170;
        info.bmiHeader.biHeight = -222;
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        StretchDIBits(
            dc,
            x,
            y,
            170,
            222,
            0,
            0,
            170,
            222,
            dib.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}

/// Draw a compact top-down illustration for selected Razer peripherals.
/// Supported product IDs: keyboard `0x0226`, RGB mat `0x0c00`, laptop `0x029f`.
pub fn peripheral(dc: HDC, x: i32, y: i32, model: u16, colors: [u32; 3]) {
    match model {
        0x0226 => keyboard(dc, x, y, colors),
        0x0c00 => mat(dc, x, y, colors),
        0x029f => laptop(dc, x, y, colors),
        _ => {}
    }
}

// Schematic views use the same group order as the device reports.
fn keyboard(dc: HDC, x: i32, y: i32, colors: [u32; 3]) {
    let rect = |a, b, w, h, c| super::block(dc, x + a, y + b, w, h, c);
    rect(0, 55, 170, 68, 0x090909);
    rect(2, 57, 166, 63, 0x313131);
    rect(1, 120, 168, 2, colors[1]);
    for row in 0..6 {
        for col in 0..22 {
            if (row == 5 && (4..=9).contains(&col))
                || (row == 4 && matches!(col, 14 | 16))
                || (row == 3 && (14..=16).contains(&col))
            {
                continue;
            }
            let px = 5 + col * 7 + if col >= 14 { 3 } else { 0 } + if col >= 17 { 3 } else { 0 };
            let py = 62 + row * 9 + if row == 0 { 0 } else { 2 };
            let width = if row == 5 && col == 3 { 48 } else { 6 };
            rect(px, py, width, 8, 0x111111);
            rect(px + 1, py + 1, width - 2, 5, 0x383838);
            rect(px + 2, py + 2, width - 4, 2, colors[0]);
        }
    }
    rect(1, 126, 168, 38, 0x101010);
    rect(3, 128, 164, 32, 0x303030);
    rect(5, 129, 160, 2, 0x454545);
    rect(72, 144, 26, 2, 0x505050);
    rect(3, 161, 164, 2, colors[2]);
}
fn mat(dc: HDC, x: i32, y: i32, colors: [u32; 3]) {
    let rect = |a, b, w, h, c| super::block(dc, x + a, y + b, w, h, c);
    rect(3, 48, 164, 126, 0x111111);
    rect(5, 50, 160, 122, 0x303030);
    rect(5, 51, 3, 120, colors[0]);
    rect(8, 169, 154, 3, colors[1]);
    rect(162, 51, 3, 120, colors[2]);
    rect(22, 46, 25, 7, 0x161616);
    for i in 0..4 {
        rect(139 + i * 2, 156 - i * 2, 3, 3, 0x666666);
    }
}
fn laptop(dc: HDC, x: i32, y: i32, colors: [u32; 3]) {
    let rect = |a, b, w, h, c| super::block(dc, x + a, y + b, w, h, c);
    rect(7, 19, 156, 92, 0x0d0d0d);
    for i in 0..80 {
        rect(
            12,
            24 + i,
            146,
            1,
            0x25201b + ((80 - i) as u32 / 4) * 0x010100,
        );
    }
    rect(4, 112, 162, 92, 0x121212);
    rect(6, 114, 158, 88, 0x363636);
    rect(10, 120, 150, 50, 0x151515);
    for row in 0..6 {
        for col in 0..16 {
            let px = 13 + col * 9;
            let py = 122 + row * 8;
            rect(px, py, 8, 7, 0x2a2a2a);
            rect(px + 2, py + 2, 4, 2, colors[(col * 3 / 16) as usize]);
        }
    }
    rect(56, 174, 58, 25, 0x191919);
    rect(57, 175, 56, 23, 0x303030);
}
