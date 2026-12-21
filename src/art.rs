use windows_sys::Win32::Graphics::Gdi::*;

#[derive(Clone, Copy)]
pub(crate) struct RasterArea {
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    pub width: usize,
    pub height: usize,
}
impl RasterArea {
    pub fn new(dc: HDC, x: i32, y: i32, w: i32, h: i32) -> Self {
        use windows_sys::Win32::Foundation::POINT;
        let mut edges = [POINT { x, y }, POINT { x: x + w, y: y + h }];
        unsafe {
            LPtoDP(dc, edges.as_mut_ptr(), 2);
        }
        Self {
            x,
            y,
            w,
            h,
            width: edges[1].x.abs_diff(edges[0].x).clamp(1, 2048) as usize,
            height: edges[1].y.abs_diff(edges[0].y).clamp(1, 2048) as usize,
        }
    }
    pub fn show(self, dc: HDC, pixels: &[u32]) {
        assert_eq!(pixels.len(), self.width * self.height);
        let mut info = BITMAPINFO::default();
        info.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
        info.bmiHeader.biWidth = self.width as i32;
        info.bmiHeader.biHeight = -(self.height as i32);
        info.bmiHeader.biPlanes = 1;
        info.bmiHeader.biBitCount = 32;
        unsafe {
            StretchDIBits(
                dc,
                self.x,
                self.y,
                self.w,
                self.h,
                0,
                0,
                self.width as i32,
                self.height as i32,
                pixels.as_ptr().cast(),
                &info,
                DIB_RGB_COLORS,
                SRCCOPY,
            );
        }
    }
    fn sample(self, n: usize, f: impl Fn(f32, f32) -> u32) -> Vec<u32> {
        let mut dib = Vec::with_capacity(self.width * self.height);
        let dx = self.w as f32 / (self.width * n) as f32;
        let dy = self.h as f32 / (self.height * n) as f32;
        for row in 0..self.height {
            for col in 0..self.width {
                let mut rgb = [0u32; 3];
                for v in 0..n {
                    for u in 0..n {
                        let p = f(
                            ((col * n + u) as f32 + 0.5) * dx,
                            ((row * n + v) as f32 + 0.5) * dy,
                        )
                        .to_le_bytes();
                        for k in 0..3 {
                            rgb[k] += u32::from(p[k]);
                        }
                    }
                }
                let count = (n * n) as u32;
                let [r, g, b] = rgb.map(|c| (c + count / 2) / count);
                dib.push((r << 16) | (g << 8) | b);
            }
        }
        dib
    }
}

pub fn logo(dc: HDC, x: i32, y: i32) {
    let area = RasterArea::new(dc, x, y, 33, 20);
    let pixels = area.sample(4, |u, v| {
        let offset = u + v * 0.5 - 10.;
        if !(0.0..23.0).contains(&offset) || offset % 9. >= 5. {
            crate::SIDEBAR
        } else if offset < 9. {
            crate::settings::shade(0.6)
        } else {
            crate::green()
        }
    });
    area.show(dc, &pixels);
}
