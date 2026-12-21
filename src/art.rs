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
                    rgb[k] += if p[3] == 0 { 0x24 } else { p[k] as u32 };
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
        SetDIBitsToDevice(
            dc,
            x,
            y,
            170,
            222,
            0,
            0,
            0,
            222,
            dib.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
        );
    }
}

#[test]
#[ignore = "explicit artwork export"]
fn export_mouse() {
    let file = std::fs::File::create("assets/basilisk-top.png").unwrap();
    let mut png = png::Encoder::new(file, 680, 888);
    png.set_color(png::ColorType::Rgba);
    png.set_depth(png::BitDepth::Eight);
    png.write_header()
        .unwrap()
        .write_image_data(&raster(4, [0xffe500, 0x7138ff, 0xff64b5]))
        .unwrap();
}
