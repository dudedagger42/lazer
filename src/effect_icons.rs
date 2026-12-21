//! Effect symbols in 24 px local coordinates. Cache antialiased coverage,
//! so changing the active layer only requires tinting the existing masks.
use crate::art::RasterArea;
use windows_sys::Win32::Graphics::Gdi::HDC;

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

fn coverage(effect: usize, width: usize, height: usize) -> Vec<u8> {
    (0..width * height)
        .map(|i| {
            let mut hits = 0;
            for v in 0..4 {
                for u in 0..4 {
                    let x = ((i % width * 4 + u) as f32 + 0.5) * 6. / width as f32 - 12.;
                    let y = ((i / width * 4 + v) as f32 + 0.5) * 6. / height as f32 - 12.;
                    hits += u8::from(symbol(effect, x, y));
                }
            }
            hits
        })
        .collect()
}

#[derive(Default)]
struct Mask {
    width: usize,
    height: usize,
    alpha: Vec<u8>,
}
thread_local! {static MASKS:std::cell::RefCell<[Mask;6]>=Default::default();}

pub fn draw(dc: HDC, x: i32, y: i32, effect: usize, color: u32) {
    let area = RasterArea::new(dc, x, y, 24, 24);
    MASKS.with_borrow_mut(|masks| {
        let Some(mask) = masks.get_mut(effect) else {
            return;
        };
        if (mask.width, mask.height) != (area.width, area.height) {
            *mask = Mask {
                width: area.width,
                height: area.height,
                alpha: coverage(effect, area.width, area.height),
            };
        }
        let pixels: Vec<_> = mask
            .alpha
            .iter()
            .map(|&alpha| {
                let a = u32::from(alpha);
                let channel = |shift: u32| {
                    (((color >> shift) & 255) * a + ((crate::PANEL >> shift) & 255) * (16 - a) + 8)
                        / 16
                };
                (channel(0) << 16) | (channel(8) << 8) | channel(16)
            })
            .collect();
        area.show(dc, &pixels);
    });
}

#[test]
fn symbols_are_distinct_and_antialiased() {
    for (width, height) in [(24, 24), (31, 30), (56, 56)] {
        let masks = std::array::from_fn::<_, 6, _>(|i| coverage(i, width, height));
        for (i, mask) in masks.iter().enumerate() {
            assert_eq!(mask.len(), width * height);
            assert!(mask.contains(&16) && mask.iter().any(|a| (1..16).contains(a)));
            assert!(!masks[..i].contains(mask));
        }
    }
}
