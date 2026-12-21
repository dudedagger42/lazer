//! Effect symbols in 24 px local coordinates. Cache antialiased coverage,
//! so changing the active layer only requires tinting the existing masks.
use std::sync::OnceLock;
use windows_sys::Win32::Graphics::Gdi::*;

const SIDE: usize = 24;
type Mask = [u8; SIDE * SIDE];
static MASKS: [OnceLock<Mask>; 6] = [const { OnceLock::new() }; 6];

fn symbol(effect: usize, x: f32, y: f32) -> bool {
    let radius = (x * x + y * y).sqrt();
    match effect {
        0 => radius < 7.8,
        1 => [2.1, 5.9, 9.7].iter().any(|r| (radius - r).abs() < 0.84),
        2 => {
            // Parallel waves with constant stroke width along the slope.
            let (sin, cos) = (x * 0.32).sin_cos();
            let offset = ((y - 3.6 * sin).abs() - 3.0).abs();
            x.abs() <= 10.5 && offset < 0.92 * (1.0 + 1.33 * cos * cos).sqrt()
        }
        3 => {
            let angle = y.atan2(x) + radius * 0.105;
            radius < 1.7 || (3.0..=10.0).contains(&radius) && (angle * 4.0).sin().abs() < 0.52
        }
        4 => {
            // Two opposing arcs and solid, tangent arrowheads.
            let (x, y) = if y > 0.0 { (-x, -y) } else { (x, y) };
            let arc = y < -1.25 && (radius - 8.45).abs() < 1.02;
            let tip = 0.45 * (9.2 - x) - 0.893 * (y + 1.0);
            let across = 0.893 * (9.2 - x) + 0.45 * (y + 1.0);
            arc || (0.0..=5.8).contains(&tip) && across.abs() < 0.66 * tip
        }
        _ => {
            let star = |u: f32, v: f32, size: f32| {
                (u.abs() / (0.85 * size)).sqrt() + (v.abs() / size).sqrt() < 1.13
            };
            star(x + 2.6, y - 1.6, 7.8)
                || star(x - 6.6, y + 6.5, 3.8)
                || star(x - 7.0, y - 6.0, 2.7)
        }
    }
}

fn coverage(effect: usize) -> Mask {
    std::array::from_fn(|index| {
        let x = (index % SIDE) as f32 - 12.0;
        let y = (index / SIDE) as f32 - 12.0;
        let mut total = 0;
        for v in 0..4 {
            for u in 0..4 {
                total += u8::from(symbol(
                    effect,
                    x + (u as f32 + 0.5) * 0.25,
                    y + (v as f32 + 0.5) * 0.25,
                ));
            }
        }
        total
    })
}

pub fn draw(dc: HDC, x: i32, y: i32, effect: usize, color: u32) {
    let Some(mask) = MASKS.get(effect) else {
        return;
    };
    let pixels = mask.get_or_init(|| coverage(effect)).map(|alpha| {
        let a = u32::from(alpha);
        let channel = |shift: u32| {
            (((color >> shift) & 255) * a + ((crate::PANEL >> shift) & 255) * (16 - a) + 8) / 16
        };
        (channel(0) << 16) | (channel(8) << 8) | channel(16)
    });
    let mut info = BITMAPINFO::default();
    info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
    info.bmiHeader.biWidth = SIDE as i32;
    info.bmiHeader.biHeight = -(SIDE as i32);
    info.bmiHeader.biPlanes = 1;
    info.bmiHeader.biBitCount = 32;
    unsafe {
        StretchDIBits(
            dc,
            x,
            y,
            SIDE as i32,
            SIDE as i32,
            0,
            0,
            SIDE as i32,
            SIDE as i32,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
    }
}

#[test]
fn symbols_are_distinct_and_antialiased() {
    let masks = std::array::from_fn::<_, 6, _>(coverage);
    for (i, mask) in masks.iter().enumerate() {
        assert!(mask.contains(&16) && mask.iter().any(|a| (1..16).contains(a)));
        assert!(!masks[..i].contains(mask));
    }
}
