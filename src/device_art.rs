//! Photo-based device pictures with live LED colours.
//!
//! Each device has an unlit picture and a light map (see
//! tools/device-art/README.md). Drawing a frame only looks up colours: the
//! map says how much LED light shows at each pixel and which LED it is, plus
//! a soft glow and its LED. Pictures are scaled once per size and cached.
//! The Blade's screen shows the user's own Windows wallpaper, read locally.
use std::cell::RefCell;
use windows_sys::Win32::{Foundation::POINT, Graphics::Gdi::*};

struct Source {
    base: &'static [u8],
    light: &'static [u8],
    meta: &'static str,
}
const SOURCES: [Source; 4] = [
    Source {
        base: include_bytes!("../assets/devices/basilisk.png"),
        light: include_bytes!("../assets/devices/basilisk-light.png"),
        meta: include_str!("../assets/devices/basilisk.json"),
    },
    Source {
        base: include_bytes!("../assets/devices/huntsman.png"),
        light: include_bytes!("../assets/devices/huntsman-light.png"),
        meta: include_str!("../assets/devices/huntsman.json"),
    },
    Source {
        base: include_bytes!("../assets/devices/firefly.png"),
        light: include_bytes!("../assets/devices/firefly-light.png"),
        meta: include_str!("../assets/devices/firefly.json"),
    },
    Source {
        base: include_bytes!("../assets/devices/blade.png"),
        light: include_bytes!("../assets/devices/blade-light.png"),
        meta: include_str!("../assets/devices/blade.json"),
    },
];
const NONE: u8 = 255;

/// A device picture at one size: premultiplied BGRA base and RGBA light map.
struct Picture {
    w: usize,
    h: usize,
    base: Vec<[u8; 4]>,
    light: Vec<[u8; 4]>,
    first: usize,
}
#[derive(serde::Deserialize)]
struct Meta {
    first: usize,
    screen: Option<[usize; 4]>,
}

fn decode_png(bytes: &[u8]) -> Option<(usize, usize, Vec<[u8; 4]>)> {
    let mut reader = png::Decoder::new(std::io::Cursor::new(bytes))
        .read_info()
        .ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width as usize, info.height as usize);
    let px = match info.color_type {
        png::ColorType::Rgba => buf
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2], c[3]])
            .collect(),
        png::ColorType::Rgb => buf
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        _ => return None,
    };
    Some((w, h, px))
}
/// The current desktop wallpaper as RGBA, if Windows has one cached.
fn wallpaper() -> Option<(usize, usize, Vec<[u8; 4]>)> {
    let path = std::path::Path::new(&std::env::var_os("APPDATA")?)
        .join(r"Microsoft\Windows\Themes\TranscodedWallpaper");
    let bytes = std::fs::read(path).ok()?;
    if let Some(png) = decode_png(&bytes) {
        return Some(png);
    }
    let mut d = jpeg_decoder::Decoder::new(&bytes[..]);
    let px = d.decode().ok()?;
    let info = d.info()?;
    let rgba = match info.pixel_format {
        jpeg_decoder::PixelFormat::RGB24 => px
            .as_chunks::<3>()
            .0
            .iter()
            .map(|c| [c[0], c[1], c[2], 255])
            .collect(),
        jpeg_decoder::PixelFormat::L8 => px.iter().map(|&l| [l, l, l, 255]).collect(),
        _ => return None,
    };
    Some((info.width as usize, info.height as usize, rgba))
}

/// Area-averaged downscale of premultiplied RGBA. Index channels (1 and 3 of
/// the light map) take the value at the centre of each block instead.
fn scale(src: &[[u8; 4]], sw: usize, sh: usize, dw: usize, dh: usize, index: bool) -> Vec<[u8; 4]> {
    let mut out = vec![[0; 4]; dw * dh];
    for y in 0..dh {
        let (y0, y1) = (y * sh / dh, ((y + 1) * sh / dh).max(y * sh / dh + 1));
        for x in 0..dw {
            let (x0, x1) = (x * sw / dw, ((x + 1) * sw / dw).max(x * sw / dw + 1));
            let mut sum = [0u32; 4];
            for row in src[y0 * sw..y1 * sw].chunks_exact(sw) {
                for p in &row[x0..x1] {
                    for c in 0..4 {
                        sum[c] += p[c] as u32;
                    }
                }
            }
            let n = ((y1 - y0) * (x1 - x0)) as u32;
            let mut v = sum.map(|s| (s / n) as u8);
            if index {
                let centre = src[(y0 + y1) / 2 * sw + (x0 + x1) / 2];
                // An LED index only counts where its light reaches this block.
                v[1] = if v[0] > 0 { centre[1] } else { NONE };
                v[3] = if v[2] > 0 { centre[3] } else { NONE };
                if v[1] == NONE && v[0] > 0 {
                    v[0] = 0;
                }
            }
            out[y * dw + x] = v;
        }
    }
    out
}
fn premultiply(px: &mut [[u8; 4]]) {
    for p in px {
        let a = p[3] as u32;
        for v in p.iter_mut().take(3) {
            *v = (*v as u32 * a / 255) as u8;
        }
    }
}
/// Fills the screen rectangle with the wallpaper, cropped to cover it.
fn put_wallpaper(base: &mut [[u8; 4]], w: usize, [sx, sy, sw, sh]: [usize; 4]) {
    let Some((ww, wh, wp)) = wallpaper() else {
        for y in sy..sy + sh {
            for x in sx..sx + sw {
                let t = (y - sy) as u32 * 40 / sh as u32;
                base[y * w + x] = [14 + t as u8, 22 + t as u8, 20 + t as u8, 255];
            }
        }
        return;
    };
    let (cw, ch) = if ww * sh > wh * sw {
        (wh * sw / sh, wh)
    } else {
        (ww, ww * sh / sw)
    };
    let (ox, oy) = ((ww - cw) / 2, (wh - ch) / 2);
    let mut crop = Vec::with_capacity(cw * ch);
    for y in oy..oy + ch {
        crop.extend_from_slice(&wp[y * ww + ox..y * ww + ox + cw]);
    }
    let fitted = scale(&crop, cw, ch, sw, sh, false);
    for y in 0..sh {
        base[(sy + y) * w + sx..(sy + y) * w + sx + sw]
            .copy_from_slice(&fitted[y * sw..(y + 1) * sw]);
    }
}
fn picture(device: usize, dw: usize, dh: usize) -> Option<Picture> {
    let s = &SOURCES[device];
    let meta: Meta = serde_json::from_str(s.meta).ok()?;
    let (w, h, mut base) = decode_png(s.base)?;
    let (_, _, light) = decode_png(s.light)?;
    if let Some(screen) = meta.screen {
        put_wallpaper(&mut base, w, screen);
    }
    premultiply(&mut base);
    Some(Picture {
        w: dw,
        h: dh,
        base: scale(&base, w, h, dw, dh, false),
        light: scale(&light, w, h, dw, dh, true),
        first: meta.first,
    })
}
/// Source size of a device picture, for fitting it into a box.
fn size(device: usize) -> (usize, usize) {
    let b = SOURCES[device].base;
    // PNG header: width and height are big-endian at bytes 16 and 20.
    let n = |i: usize| u32::from_be_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]) as usize;
    (n(16), n(20))
}
thread_local! {static CACHE: RefCell<[Option<Picture>; 4]> = RefCell::default();}

fn rgb(c: u32) -> [f32; 3] {
    [
        (c & 255) as f32,
        (c >> 8 & 255) as f32,
        (c >> 16 & 255) as f32,
    ]
}
/// One frame: light map lookups over the base, on a solid background.
fn compose(p: &Picture, colors: &[u32], bg: u32) -> Vec<u8> {
    let led = |i: u8| -> Option<[f32; 3]> {
        (i != NONE)
            .then(|| colors.get(p.first + i as usize).copied())
            .flatten()
            .map(rgb)
    };
    // Glow colour blends between neighbouring LEDs: sample a coarse grid,
    // smooth it, and interpolate.
    const STEP: usize = 6;
    let (gw, gh) = (p.w / STEP + 2, p.h / STEP + 2);
    let mut grid = vec![[0f32; 3]; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let (x, y) = ((gx * STEP).min(p.w - 1), (gy * STEP).min(p.h - 1));
            grid[gy * gw + gx] = led(p.light[y * p.w + x][3]).unwrap_or([0.; 3]);
        }
    }
    let mut smooth = grid.clone();
    for gy in 0..gh {
        for gx in 0..gw {
            let mut s = [0f32; 3];
            let mut n = 0.;
            for (dx, dy) in [(0, 0), (-1, 0), (1, 0), (0, -1), (0, 1)] {
                let (x, y) = (gx as i32 + dx, gy as i32 + dy);
                if x >= 0 && y >= 0 && (x as usize) < gw && (y as usize) < gh {
                    let c = grid[y as usize * gw + x as usize];
                    for k in 0..3 {
                        s[k] += c[k];
                    }
                    n += 1.;
                }
            }
            smooth[gy * gw + gx] = s.map(|v| v / n);
        }
    }
    let bg = rgb(bg);
    let mut out = vec![0u8; p.w * p.h * 4];
    for y in 0..p.h {
        for x in 0..p.w {
            let i = y * p.w + x;
            let [br, bgc, bb, a] = p.base[i];
            let a = a as f32 / 255.;
            let mut c = [
                br as f32 + bg[0] * (1. - a),
                bgc as f32 + bg[1] * (1. - a),
                bb as f32 + bg[2] * (1. - a),
            ];
            let [lr, lz, gs, _] = p.light[i];
            if lr > 0
                && let Some(l) = led(lz)
            {
                let t = lr as f32 / 255.;
                for k in 0..3 {
                    c[k] = c[k] * (1. - t) + (l[k] * 0.8 + 51.) * t;
                }
            }
            if gs > 0 {
                let (fx, fy) = (x as f32 / STEP as f32, y as f32 / STEP as f32);
                let (x0, y0) = (fx as usize, fy as usize);
                let (tx, ty) = (fx - x0 as f32, fy - y0 as f32);
                let g = |xx: usize, yy: usize| smooth[yy.min(gh - 1) * gw + xx.min(gw - 1)];
                // Fade the glow out before the picture's edge so no box shows.
                let edge = (x.min(p.w - 1 - x) as f32 / (p.w as f32 * 0.06))
                    .min(y.min(p.h - 1 - y) as f32 / (p.h as f32 * 0.06))
                    .min(1.);
                let t = gs as f32 / 255. * 0.8 * edge * edge;
                for (k, v) in c.iter_mut().enumerate() {
                    let top = g(x0, y0)[k] * (1. - tx) + g(x0 + 1, y0)[k] * tx;
                    let bot = g(x0, y0 + 1)[k] * (1. - tx) + g(x0 + 1, y0 + 1)[k] * tx;
                    *v += (top * (1. - ty) + bot * ty) * t;
                }
            }
            let o = i * 4;
            out[o] = c[2].min(255.) as u8;
            out[o + 1] = c[1].min(255.) as u8;
            out[o + 2] = c[0].min(255.) as u8;
        }
    }
    out
}
/// Draws a device picture fitted and centred in a logical box, at the
/// screen's own resolution. `colors` is the studio frame (all 312 LEDs).
pub fn draw(dc: HDC, device: usize, [x, y, w, h]: [i32; 4], colors: &[u32], bg: u32) {
    let (sw, sh) = size(device);
    let mut pts = [POINT { x, y }, POINT { x: x + w, y: y + h }];
    unsafe {
        LPtoDP(dc, pts.as_mut_ptr(), 2);
    }
    let (bw, bh) = ((pts[1].x - pts[0].x).max(1), (pts[1].y - pts[0].y).max(1));
    // Fit, keeping the picture's aspect ratio.
    let (dw, dh) = if bw as usize * sh > bh as usize * sw {
        (bh as usize * sw / sh, bh as usize)
    } else {
        (bw as usize, bw as usize * sh / sw)
    };
    if dw < 8 || dh < 8 {
        return;
    }
    let pixels = CACHE.with_borrow_mut(|cache| {
        let slot = &mut cache[device];
        if slot.as_ref().is_none_or(|p| p.w != dw || p.h != dh) {
            *slot = picture(device, dw, dh);
        }
        slot.as_ref().map(|p| compose(p, colors, bg))
    });
    let Some(pixels) = pixels else { return };
    let px = pts[0].x + (bw - dw as i32) / 2;
    let py = pts[0].y + (bh - dh as i32) / 2;
    unsafe {
        let mut info: BITMAPINFO = std::mem::zeroed();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = dw as i32;
        info.bmiHeader.biHeight = -(dh as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        let saved = SaveDC(dc);
        SetMapMode(dc, MM_TEXT);
        SetViewportOrgEx(dc, 0, 0, std::ptr::null_mut());
        SetWindowOrgEx(dc, 0, 0, std::ptr::null_mut());
        StretchDIBits(
            dc,
            px,
            py,
            dw as i32,
            dh as i32,
            0,
            0,
            dw as i32,
            dh as i32,
            pixels.as_ptr().cast(),
            &info,
            DIB_RGB_COLORS,
            SRCCOPY,
        );
        RestoreDC(dc, saved);
    }
}
#[test]
fn every_picture_decodes() {
    for d in 0..4 {
        let p = picture(d, 120, 90).expect("picture");
        assert_eq!(p.base.len(), 120 * 90);
        let frame = compose(&p, &vec![0x00ff00; 312], 0x24201e);
        assert_eq!(frame.len(), 120 * 90 * 4);
    }
}
