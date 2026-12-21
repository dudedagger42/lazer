use super::fill;
use windows_sys::Win32::{
    Foundation::{POINT, RECT},
    Graphics::Gdi::*,
};

/// Draw a compact top-down illustration of an angular ergonomic gaming mouse.
pub fn mouse(dc: HDC, x: i32, y: i32, accent: u32) {
    unsafe {
        // Soft offset shadow and sculpted outer shell.
        let outline = [
            (11, 32),
            (36, 4),
            (125, 4),
            (151, 28),
            (149, 85),
            (159, 132),
            (149, 180),
            (122, 207),
            (94, 216),
            (55, 216),
            (27, 200),
            (11, 171),
            (16, 100),
        ];
        for (offset, color) in [(4, 0x090a0b), (0, 0x25282b)] {
            let points = outline.map(|(px, py)| POINT {
                x: x + px + offset,
                y: y + py + offset,
            });
            let brush = CreateSolidBrush(color);
            let old = SelectObject(dc, brush);
            Polygon(dc, points.as_ptr(), points.len() as i32);
            SelectObject(dc, old);
            DeleteObject(brush);
        }

        // Main palm shell facets.
        fill(
            dc,
            RECT {
                left: x + 24,
                top: y + 96,
                right: x + 141,
                bottom: y + 184,
            },
            0x303438,
        );
        fill(
            dc,
            RECT {
                left: x + 24,
                top: y + 100,
                right: x + 31,
                bottom: y + 177,
            },
            0x42474a,
        );
        fill(
            dc,
            RECT {
                left: x + 132,
                top: y + 103,
                right: x + 140,
                bottom: y + 174,
            },
            0x181a1c,
        );

        // Left and right click plates, separated by a defined center seam.
        let left = CreateSolidBrush(0x34383b);
        let old = SelectObject(dc, left);
        RoundRect(dc, x + 18, y + 10, x + 80, y + 100, 34, 32);
        SelectObject(dc, old);
        DeleteObject(left);
        let right = CreateSolidBrush(0x303437);
        let old = SelectObject(dc, right);
        RoundRect(dc, x + 84, y + 10, x + 147, y + 100, 34, 32);
        SelectObject(dc, old);
        DeleteObject(right);
        fill(
            dc,
            RECT {
                left: x + 81,
                top: y + 24,
                right: x + 84,
                bottom: y + 99,
            },
            0x111315,
        );
        fill(
            dc,
            RECT {
                left: x + 25,
                top: y + 22,
                right: x + 67,
                bottom: y + 25,
            },
            0x55595b,
        );
        fill(
            dc,
            RECT {
                left: x + 96,
                top: y + 22,
                right: x + 137,
                bottom: y + 25,
            },
            0x505456,
        );

        // Wheel well and rubberized scroll wheel.
        let well = CreateSolidBrush(0x111315);
        let old = SelectObject(dc, well);
        RoundRect(dc, x + 62, y + 36, x + 104, y + 83, 17, 17);
        SelectObject(dc, old);
        DeleteObject(well);
        fill(
            dc,
            RECT {
                left: x + 72,
                top: y + 39,
                right: x + 95,
                bottom: y + 79,
            },
            0x090a0b,
        );
        fill(
            dc,
            RECT {
                left: x + 76,
                top: y + 40,
                right: x + 91,
                bottom: y + 77,
            },
            0x595d5f,
        );
        for stripe in [46, 53, 60, 67] {
            fill(
                dc,
                RECT {
                    left: x + 76,
                    top: y + stripe,
                    right: x + 91,
                    bottom: y + stripe + 2,
                },
                0x202325,
            );
        }

        // Side thumb buttons and thumb rest contour.
        fill(
            dc,
            RECT {
                left: x + 7,
                top: y + 110,
                right: x + 20,
                bottom: y + 174,
            },
            0x111315,
        );
        fill(
            dc,
            RECT {
                left: x + 9,
                top: y + 116,
                right: x + 17,
                bottom: y + 138,
            },
            0x4a4e50,
        );
        fill(
            dc,
            RECT {
                left: x + 9,
                top: y + 145,
                right: x + 17,
                bottom: y + 167,
            },
            0x414547,
        );
        fill(
            dc,
            RECT {
                left: x + 21,
                top: y + 111,
                right: x + 24,
                bottom: y + 171,
            },
            accent,
        );
        fill(
            dc,
            RECT {
                left: x + 142,
                top: y + 116,
                right: x + 151,
                bottom: y + 169,
            },
            0x17191b,
        );

        // Rear accent strips.
        fill(
            dc,
            RECT {
                left: x + 38,
                top: y + 186,
                right: x + 72,
                bottom: y + 190,
            },
            accent,
        );
        fill(
            dc,
            RECT {
                left: x + 72,
                top: y + 186,
                right: x + 107,
                bottom: y + 190,
            },
            accent,
        );
        fill(
            dc,
            RECT {
                left: x + 57,
                top: y + 201,
                right: x + 108,
                bottom: y + 204,
            },
            0x55595a,
        );
    }
}
