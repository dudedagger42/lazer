use super::*;
use scenes::Layer;
use std::time::Instant;
pub const COUNT: usize = 312;
pub const EFFECTS: [&str; 6] = ["Static", "Breath", "Wave", "Wheel", "Cycle", "Stars"];
pub const RANGES: [(usize, usize); 4] = [(0, 3), (3, 201), (201, 216), (216, 312)];
#[derive(Clone)]
pub struct Document {
    pub layers: Vec<Layer>,
    pub active: usize,
}
pub struct Editor {
    pub doc: Document,
    pub undo: Vec<Document>,
    pub redo: Vec<Document>,
    pub selected: Vec<bool>,
    pub zoom: i32,
    pub pan: (i32, i32),
    pub drag: Option<Drag>,
    pub positions: Vec<(f32, f32)>,
    pub start: Instant,
    pub paused: Option<f32>,
}
pub enum Drag {
    Box((i32, i32), (i32, i32), Vec<bool>),
    Pan((i32, i32), (i32, i32)),
    Speed,
    Hue,
}
impl Editor {
    pub fn new() -> Self {
        Self {
            doc: Document {
                layers: vec![Layer {
                    colors: vec![Some(0x62ed66); COUNT],
                    effect: 0,
                    visible: true,
                    speed: 50,
                    width: 80,
                    angle: 75,
                }],
                active: 0,
            },
            selected: vec![false; COUNT],
            zoom: 100,
            pan: (0, 0),
            drag: None,
            positions: canvas::positions(),
            start: Instant::now(),
            paused: None,
            undo: vec![],
            redo: vec![],
        }
    }
    pub fn checkpoint(&mut self) {
        if self.undo.len() >= 32 {
            self.undo.remove(0);
        }
        self.undo.push(self.doc.clone());
        self.redo.clear();
    }
    pub fn history(&mut self, redo: bool) {
        let (src, dst) = if redo {
            (&mut self.redo, &mut self.undo)
        } else {
            (&mut self.undo, &mut self.redo)
        };
        if let Some(prev) = src.pop() {
            dst.push(std::mem::replace(&mut self.doc, prev));
        }
    }
    pub fn layer(&self) -> &Layer {
        &self.doc.layers[self.doc.active]
    }
    pub fn layer_mut(&mut self) -> &mut Layer {
        &mut self.doc.layers[self.doc.active]
    }
    pub fn count(&self) -> usize {
        self.selected.iter().filter(|v| **v).count()
    }
    pub fn assign(&mut self, value: Option<u32>) {
        for (slot, &yes) in self.doc.layers[self.doc.active]
            .colors
            .iter_mut()
            .zip(&self.selected)
        {
            if yes {
                *slot = value;
            }
        }
    }
    pub fn add(&mut self, effect: usize) -> Result<(), String> {
        if self.doc.layers.len() >= 8 {
            return Err("Eight layers in use. Remove a layer first.".into());
        }
        self.checkpoint();
        self.selected.fill(false);
        let colors = vec![None; COUNT];
        self.doc.layers.insert(
            0,
            Layer {
                effect,
                colors,
                visible: true,
                speed: 50,
                width: 80,
                angle: 75,
            },
        );
        self.doc.active = 0;
        self.paused = None;
        Ok(())
    }
    pub fn animated(&self) -> bool {
        self.doc
            .layers
            .iter()
            .any(|l| l.visible && l.effect != 0 && l.colors.iter().any(Option::is_some))
    }
    pub fn time(&self) -> f32 {
        self.paused
            .unwrap_or_else(|| self.start.elapsed().as_secs_f32())
    }
    pub fn frame(&self) -> Vec<u32> {
        let mut out = vec![0; COUNT];
        let time = self.time();
        for l in self.doc.layers.iter().rev().filter(|l| l.visible) {
            let phase = time * l.speed as f32 / 200.;
            for (i, c) in l.colors.iter().enumerate() {
                let Some(c) = *c else {
                    continue;
                };
                let (x, y) = self.positions[i];
                let pulse = |t: f32| dim(c, (55. + 45. * (t * std::f32::consts::TAU).cos()) as u32);
                out[i] = match l.effect {
                    1 => pulse(phase),
                    2 | 3 => {
                        let angle = (l.angle as f32).to_radians();
                        let pos = if l.effect == 2 {
                            (x * angle.sin() + y * angle.cos()) * 100. / l.width as f32
                        } else {
                            (y - 0.5).atan2(x - 0.5) / std::f32::consts::TAU
                        };
                        if c == 0xffffff {
                            hue(pos - phase)
                        } else {
                            pulse(pos - phase)
                        }
                    }
                    4 => hue(phase),
                    5 => dim(
                        c,
                        (100.
                            * (phase * (2. + (i % 9) as f32 * 0.05) + i as f32 * 7.91)
                                .cos()
                                .max(0.)
                                .powi(8)) as u32,
                    ),
                    _ => c,
                };
            }
        }
        out
    }
    pub fn recall(&mut self) {
        self.selected = self.layer().colors.iter().map(Option::is_some).collect();
    }
    pub fn include(&mut self) {
        let default = if matches!(self.layer().effect, 2..=4) {
            0xffffff
        } else {
            0x62ed66
        };
        if self
            .selected
            .iter()
            .zip(&self.layer().colors)
            .any(|(&v, c)| v && c.is_none())
        {
            self.checkpoint();
            for (c, &yes) in self.doc.layers[self.doc.active]
                .colors
                .iter_mut()
                .zip(&self.selected)
            {
                if yes && c.is_none() {
                    *c = Some(default);
                }
            }
        }
    }
    pub fn zoom_to(&mut self, to: i32) {
        self.zoom_at(to, 0, 0);
    }
    pub fn zoom_at(&mut self, to: i32, x: i32, y: i32) {
        let to = to.clamp(100, 400);
        let axis = |cursor: i32, offset: i32, half: i32| {
            let limit = (to - 100) * half * crate::canvas::scale() / 100_000;
            (cursor - ((cursor - offset) * to) / self.zoom).clamp(-limit, limit)
        };
        self.pan = (axis(x, self.pan.0, 310), axis(y, self.pan.1, 230));
        self.zoom = to;
    }
}
pub fn hue(t: f32) -> u32 {
    let v = t.rem_euclid(1.) * 6.;
    let n = (v.fract() * 255.) as u8;
    let [r, g, b] = match v as i32 {
        0 => [255, n, 0],
        1 => [255 - n, 255, 0],
        2 => [0, 255, n],
        3 => [0, 255 - n, 255],
        4 => [n, 0, 255],
        _ => [255, 0, 255 - n],
    };
    u32::from_le_bytes([r, g, b, 0])
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn masked_layer_edit() {
        let mut e = Editor::new();
        assert_eq!(e.count(), 0);
        e.add(0).unwrap();
        e.selected[3] = true;
        e.selected[311] = true;
        e.assign(Some(0xff));
        let f = e.frame();
        assert_eq!((f[3], f[311], f[4]), (255, 255, 0x62ed66));
        e.layer_mut().visible = false;
        assert_eq!(e.frame()[3], 0x62ed66);
        e.layer_mut().visible = true;
        e.history(false);
        assert_eq!(e.frame()[3], 0x62ed66);
        e.history(true);
        e.selected.fill(false);
        e.recall();
        assert_eq!(e.count(), 2);
        assert!(e.selected[3] && e.selected[311]);
        assert_eq!(e.frame()[311], 255);
    }
}

#[test]
fn zoom_tracks_pointer() {
    let mut e = Editor::new();
    e.zoom_at(200, -240, 50);
    assert_eq!(e.pan, (240, -50));
    e.zoom_at(100, -240, 50);
    assert_eq!(e.pan, (0, 0));
}

#[test]
fn full_selection_moves_every_led_over_time() {
    let mut e = Editor::new();
    e.add(2).unwrap();
    for i in canvas::hit((180, 136, 799, 595), 100, (0, 0)) {
        e.selected[i] = true;
    }
    e.include();
    e.paused = Some(0.);
    let first = e.frame();
    e.paused = Some(0.35);
    let next = e.frame();
    for i in 0..COUNT {
        assert_ne!(first[i], next[i], "LED {i} froze");
    }
}
