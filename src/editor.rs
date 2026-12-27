use super::*;
mod objects;
use objects::{annotation, Change};
pub const TEXT: usize = 5;
pub const COLORS: [u32; 5] = [0xff625d, 0xffcf57, 0x63eac2, 0x6babff, 0xffffff];
pub const TOOLS: [&str; 6] = ["Стрелка", "Рамка", "Перо", "Скрыть", "Обрезать", "Текст"];
#[derive(Clone, PartialEq)]
pub struct Stroke {
    pub text: String,
    width: i32,
    pub tool: usize,
    pub color: u32,
    pub pts: Vec<Pt>,
}
impl Stroke {
    pub unsafe fn paint(&self, d: HDC, t: i32) {
        let a = self.pts[0];
        let b = *self.pts.last().unwrap();
        let r = R::between(a, b);
        let c = self.color;
        match self.tool {
            0 => {
                let angle = ((a.1 - b.1) as f64).atan2((a.0 - b.0) as f64);
                let tip = |z: f64| {
                    (
                        (b.0 as f64 + (angle + z).cos() * t as f64 * 5.) as i32,
                        (b.1 as f64 + (angle + z).sin() * t as f64 * 5.) as i32,
                    )
                };
                line(d, &[a, b, tip(0.52), b, tip(-0.52)], c, t);
            }
            1 => border(d, r, c, t),
            2 if self.pts.iter().all(|&p| p == a) => {
                let dot = R(a.0 - t / 2, a.1 - t / 2, t, t);
                if t <= 2 {
                    fill(d, dot, c)
                } else {
                    card(d, dot, c, t / 2)
                }
            }
            2 => line(d, &self.pts, c, t),
            TEXT => {
                annotation(d, a, &self.text, t, c, true);
            }
            3 => fill(d, r, 0x101010),
            _ => border(d, r, MINT, 2),
        }
    }
}
pub const VIEW: R = R(24, 78, 792, 416);
#[cfg(test)]
pub const CENTER: Pt = (420, 286);
pub struct Editor {
    pub view: R,
    pub restore: Option<RECT>,
    pub widths: [i32; 3],
    pub zoom: f64,
    origin: Pt,
    pub pan: Option<(Pt, u32)>,
    original: Surface,
    pub canvas: Surface,
    pub tool: usize,
    pub color: usize,
    pub draft: Option<Stroke>,
    done: Vec<Stroke>,
    history: Vec<Change>,
    undone: Vec<Change>,
    pub font_size: i32,
    pub entry: Option<Stroke>,
    pub selected: Option<usize>,
    pub drag: Option<(Pt, Stroke)>,
}
impl Editor {
    pub unsafe fn new(b: Surface) -> Self {
        let b_width = b.w;
        Self {
            zoom: 1.,
            view: VIEW,
            restore: None,
            widths: read_widths(),
            origin: (0, 0),
            pan: None,
            canvas: b.crop(R(0, 0, b.w, b.h)),
            original: b,
            tool: 2,
            color: 0,
            draft: None,
            done: vec![],
            undone: vec![],
            history: vec![],
            font_size: (b_width / 46).clamp(22, 72),
            entry: None,
            selected: None,
            drag: None,
        }
    }
    pub fn center(&self) -> Pt {
        (self.view.0 + self.view.2 / 2, self.view.1 + self.view.3 / 2)
    }
    pub fn resize(&mut self, w: i32, h: i32) {
        let old = self.area();
        let (x, y) = self.center();
        self.view = R(24, 78, w - 48, h - 164);
        let new = self.area();
        let (cx, cy) = self.center();
        self.place((
            cx - ((x - old.0) as f64 * new.2 as f64 / old.2 as f64).round() as i32,
            cy - ((y - old.1) as f64 * new.3 as f64 / old.3 as f64).round() as i32,
        ));
    }
    pub fn change_width(&mut self, n: i32) {
        if self.tool == TEXT {
            self.font_size = (self.font_size + n * 2).clamp(8, 192);
        } else if let Some(t) = self.widths.get_mut(self.tool) {
            *t = (*t + n).clamp(1, 32);
        }
    }
    pub fn area(&self) -> R {
        let fit = self.view.fit(self.canvas.w, self.canvas.h);
        if self.zoom == 1. {
            return fit;
        }
        R(
            self.origin.0,
            self.origin.1,
            (fit.2 as f64 * self.zoom).round() as i32,
            (fit.3 as f64 * self.zoom).round() as i32,
        )
    }
    pub fn inside(&self, p: Pt) -> bool {
        self.view.contains(p) && self.area().contains(p)
    }
    fn place(&mut self, pos: Pt) {
        let r = self.area();
        let limit = |p: i32, lo: i32, n: i32, total: i32| {
            if n <= total {
                lo + (total - n) / 2
            } else {
                p.clamp(lo + total - n, lo)
            }
        };
        self.origin = (
            limit(pos.0, self.view.0, r.2, self.view.2),
            limit(pos.1, self.view.1, r.3, self.view.3),
        );
    }
    pub fn zoom_at(&mut self, (x, y): Pt, steps: f64) {
        if self.pan.is_some() || self.draft.is_some() || self.drag.is_some() {
            return;
        }
        let old = self.area();
        self.zoom = if steps == 0. {
            1.
        } else {
            (self.zoom * 2f64.powf(steps / 3.)).clamp(1., 16.)
        };
        if self.zoom < 1.00001 {
            self.zoom = 1.;
        }
        let r = self.area();
        self.place((
            x - ((x - old.0) as f64 * r.2 as f64 / old.2 as f64).round() as i32,
            y - ((y - old.1) as f64 * r.3 as f64 / old.3 as f64).round() as i32,
        ));
    }
    pub fn pan_to(&mut self, p: Pt) {
        if let Some((q, button)) = self.pan {
            self.place((self.origin.0 + p.0 - q.0, self.origin.1 + p.1 - q.1));
            self.pan = Some((p, button));
        }
    }
    pub fn point(&self, (x, y): Pt) -> Pt {
        let R(a, b, w, h) = self.area();
        (
            (((x.clamp(self.view.0, self.view.0 + self.view.2) - a).clamp(0, w) as i64
                * self.canvas.w as i64
                + w as i64 / 2)
                / w as i64) as i32,
            (((y.clamp(self.view.1, self.view.1 + self.view.3) - b).clamp(0, h) as i64
                * self.canvas.h as i64
                + h as i64 / 2)
                / h as i64) as i32,
        )
    }
    pub fn start(&mut self, p: Pt) {
        self.selected = None;
        self.draft = Some(Stroke {
            text: String::new(),
            width: self.widths.get(self.tool).copied().unwrap_or(1),
            tool: self.tool,
            color: COLORS[self.color],
            pts: vec![self.point(p)],
        })
    }
    pub fn update(&mut self, p: Pt) {
        let v = self.point(p);
        if let Some(s) = self.draft.as_mut() {
            if s.tool != 2 {
                s.pts.truncate(1)
            }
            s.pts.push(v);
        }
    }
    pub fn dirty(&self) -> bool {
        !self.done.is_empty() || self.entry.as_ref().is_some_and(|s| !s.text.is_empty())
    }
    unsafe fn apply(b: &mut Surface, s: &Stroke) {
        if s.tool == 4 {
            *b = b.crop(R::between(s.pts[0], s.pts[1]))
        } else {
            s.paint(b.dc, s.width)
        }
        b.checker();
    }
    pub unsafe fn finish(&mut self) {
        if let Some(s) = self.draft.take() {
            if s.pts.len() < 2 {
                return;
            }
            let r = R::between(s.pts[0], *s.pts.last().unwrap());
            if matches!(s.tool, 1 | 3 | 4) && (r.2 < 2 || r.3 < 2) {
                return;
            }
            self.record_change(Change::Insert(self.done.len(), s));
        }
    }
    pub unsafe fn draw(&self, d: HDC) {
        let r = self.area();
        let state = SaveDC(d);
        IntersectClipRect(
            d,
            self.view.0,
            self.view.1,
            self.view.0 + self.view.2,
            self.view.1 + self.view.3,
        );
        if r.2 >= self.canvas.w {
            SetStretchBltMode(d, COLORONCOLOR);
            StretchBlt(
                d,
                r.0,
                r.1,
                r.2,
                r.3,
                self.canvas.dc,
                0,
                0,
                self.canvas.w,
                self.canvas.h,
                SRCCOPY,
            );
        } else {
            self.canvas.draw(d, r);
        }
        if let Some(s) = self.draft.as_ref().or(self.entry.as_ref()) {
            let scale = r.2 as f64 / self.canvas.w as f64;
            let prev = Stroke {
                text: s.text.clone(),
                width: s.width,
                tool: s.tool,
                color: s.color,
                pts: s
                    .pts
                    .iter()
                    .map(|&(x, y)| {
                        (
                            r.0 + (x as f64 * scale).round() as i32,
                            r.1 + (y as f64 * r.3 as f64 / self.canvas.h as f64).round() as i32,
                        )
                    })
                    .collect(),
            };
            let saved = SaveDC(d);
            IntersectClipRect(d, r.0, r.1, r.0 + r.2, r.1 + r.3);
            prev.paint(d, (s.width as f64 * scale).round().max(1.) as i32);
            RestoreDC(d, saved);
        }
        self.outline_object(d, r);
        RestoreDC(d, state);
    }
}
pub struct Selection {
    pub lasso: bool,
    pub path: Vec<Pt>,
    frame: u32,
    pub base: Surface,
    dim: Surface,
    pub start: Option<Pt>,
    pub end: Pt,
}
impl Selection {
    unsafe fn region(&self, (dx, dy): Pt) -> HRGN {
        if self.path.len() < 3 {
            return null_mut();
        }
        let points: Vec<_> = self
            .path
            .iter()
            .map(|&(x, y)| POINT {
                x: x - dx,
                y: y - dy,
            })
            .collect();
        CreatePolygonRgn(points.as_ptr(), points.len() as i32, ALTERNATE)
    }
    pub unsafe fn selected(&self) -> Option<Picture> {
        let start = self.start?;
        if !self.lasso {
            let r = R::between(start, self.end);
            return (r.2 > 0 && r.3 > 0).then(|| self.base.crop(r).image());
        }
        let region = self.region((0, 0));
        if region.is_null() {
            return None;
        }
        let mut b = zeroed();
        let valid = GetRgnBox(region, &mut b) > 1;
        DeleteObject(region);
        if !valid {
            return None;
        }
        let r = R(b.left, b.top, b.right - b.left, b.bottom - b.top);
        let local = self.region((r.0, r.1));
        if local.is_null() {
            return None;
        }
        let mut pixels = Surface::new(r.2, r.3);
        pixels.bytes().fill(0);
        let ok = FillRgn(pixels.dc, local, GetStockObject(WHITE_BRUSH));
        DeleteObject(local);
        if ok == 0 {
            return None;
        }
        let mut image = self.base.crop(r);
        image.mask = Some(pixels.bytes().chunks_exact(4).map(|p| p[0]).collect());
        Some(image.image())
    }
    pub unsafe fn new(b: Surface, pos: Pt, frame: u32, lasso: bool) -> Self {
        let mut dim = b.crop(R(0, 0, b.w, b.h));
        // DIB sections have DWORD-aligned scanlines.
        let (_, pixels, _) = dim.bytes().align_to_mut::<u32>();
        for p in pixels {
            *p = ((*p >> 1) & 0x007f7f7f) + 0x00070707;
        }
        Self {
            frame,
            lasso,
            path: Vec::new(),
            base: b,
            dim,
            start: None,
            end: pos,
        }
    }
    pub fn update(&mut self, p: Pt, space: bool) {
        let mut q = (p.0.clamp(0, self.base.w), p.1.clamp(0, self.base.h));
        if self.lasso {
            self.end = q;
            if self.start.is_some() && self.path.last() != Some(&q) {
                self.path.push(q)
            }
            return;
        }
        if space {
            if let Some((x, y)) = self.start {
                let dx = (q.0 - self.end.0).clamp(-x, self.base.w - x);
                let dy = (q.1 - self.end.1).clamp(-y, self.base.h - y);
                self.start = Some((x + dx, y + dy));
                q = (self.end.0 + dx, self.end.1 + dy);
            }
        }
        if self.start.is_some() && !space {
            if q.0 == self.base.w - 1 {
                q.0 += 1
            }
            if q.1 == self.base.h - 1 {
                q.1 += 1
            }
        }
        self.end = q;
    }
    pub unsafe fn draw(&self, d: HDC, dirty: RECT) {
        let (x, y) = self.end;
        let (w, h) = (self.base.w, self.base.h);
        BitBlt(
            d,
            dirty.left,
            dirty.top,
            dirty.right - dirty.left,
            dirty.bottom - dirty.top,
            self.dim.dc,
            dirty.left,
            dirty.top,
            SRCCOPY,
        );
        if self.lasso && self.start.is_some() {
            let region = self.region((0, 0));
            if !region.is_null() {
                let id = SaveDC(d);
                ExtSelectClipRgn(d, region, RGN_AND);
                BitBlt(
                    d,
                    dirty.left,
                    dirty.top,
                    dirty.right - dirty.left,
                    dirty.bottom - dirty.top,
                    self.base.dc,
                    dirty.left,
                    dirty.top,
                    SRCCOPY,
                );
                RestoreDC(d, id);
                DeleteObject(region);
            }
            if self.path.len() > 1 {
                line(d, &self.path, contrast(self.frame), 4);
                line(d, &self.path, self.frame, 2);
                line(d, &[self.path[0], self.end], self.frame, 1);
            }
        } else if let Some(a) = self.start {
            let r = R::between(a, self.end);
            BitBlt(d, r.0, r.1, r.2, r.3, self.base.dc, r.0, r.1, SRCCOPY);
            outline(d, r, self.frame);
            let zoom = GetAsyncKeyState(17) < 0;
            let left = if x + 160 < w { x + 18 } else { x - 150 };
            let top = if y > 180 { y - 44 } else { y + 18 };
            let info = R(left, top, 132, 30);
            if zoom {
                let a = left + 6;
                let b = if y > 180 { top - 126 } else { top + 36 };
                card(d, R(a - 4, b - 4, 128, 128), BG, 6);
                SetStretchBltMode(d, COLORONCOLOR);
                StretchBlt(
                    d,
                    a,
                    b,
                    120,
                    120,
                    self.base.dc,
                    x - 7,
                    y - 7,
                    15,
                    15,
                    SRCCOPY,
                );
                border(d, R(a + 55, b + 55, 10, 10), INK, 2);
                border(d, R(a + 56, b + 56, 8, 8), self.frame, 1);
            }
            card(d, info, BG, 8);
            label(
                d,
                info,
                &format!("{} × {} px", r.2, r.3),
                14,
                MINT,
                true,
                true,
            );
        } else {
            let left = if x + 270 < w { x + 22 } else { x - 260 };
            let top = if y + 62 < h { y + 22 } else { y - 62 };
            let r = R(left, top, 238, 38);
            card(d, r, BG, 10);
            label(
                d,
                r,
                if self.lasso {
                    "Обведите область   ·   Esc — выход"
                } else {
                    "Выделите область   ·   Esc — выход"
                },
                14,
                FG,
                true,
                true,
            );
        }
    }
}
