use super::*;

// Store the inverse of each operation. Freehand paths stay in one place when
// unrelated objects move. A crop changes coordinates only for subsequent strokes.
pub(super) enum Change {
    Insert(usize, Stroke),
    Remove(usize),
    Replace(usize, Stroke),
}
impl Stroke {
    fn shift(&mut self, dx: i32, dy: i32) {
        for (x, y) in &mut self.pts {
            *x += dx;
            *y += dy
        }
    }
    unsafe fn bounds(&self, dc: HDC) -> R {
        let (x, y) = self.pts[0];
        if self.tool == TEXT {
            let (w, h) = annotation(dc, (x, y), &self.text, self.width, self.color, false);
            R(x, y, w.max(2), h)
        } else {
            let R(l, t, w, h) = R::between(self.pts[0], self.pts[1]);
            R(l, t, w, h)
        }
    }
    unsafe fn hit(&self, dc: HDC, p: Pt, pad: i32) -> bool {
        if self.tool == TEXT {
            let R(x, y, w, h) = self.bounds(dc);
            return R(x - pad, y - pad, w + 2 * pad, h + 2 * pad).contains(p);
        }
        let (a, b) = (self.pts[0], self.pts[1]);
        let (dx, dy) = ((b.0 - a.0) as f64, (b.1 - a.1) as f64);
        let (x, y) = ((p.0 - a.0) as f64, (p.1 - a.1) as f64);
        let t = ((x * dx + y * dy) / (dx * dx + dy * dy).max(1.)).clamp(0., 1.);
        (x - t * dx).hypot(y - t * dy) <= (pad + self.width / 2) as f64
            || (x - dx).hypot(y - dy) < (self.width * 3) as f64
    }
}
pub(super) unsafe fn annotation(
    d: HDC,
    (x, y): Pt,
    text: &str,
    px: i32,
    color: u32,
    paint: bool,
) -> Pt {
    let f = CreateFontW(
        -px.max(1),
        0,
        0,
        0,
        600,
        0,
        0,
        0,
        1,
        0,
        0,
        4,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let old = SelectObject(d, f);
    let s = wide(if text.is_empty() { " " } else { text });
    let n = (s.len() - 1) as i32;
    let mut size = zeroed();
    GetTextExtentPoint32W(d, s.as_ptr(), n, &mut size);
    if paint {
        SetBkMode(d, TRANSPARENT as _);
        SetTextColor(d, rgb(color));
        TextOutW(d, x, y, s.as_ptr(), n);
    }
    SelectObject(d, old);
    DeleteObject(f);
    (size.cx, size.cy)
}
impl Editor {
    unsafe fn rebuild(&mut self, skip: Option<usize>) {
        self.canvas = self
            .original
            .crop(R(0, 0, self.original.w, self.original.h));
        for (i, s) in self.done.iter().enumerate() {
            if Some(i) != skip {
                Self::apply(&mut self.canvas, s)
            }
        }
    }
    unsafe fn execute(&mut self, c: Change) -> Change {
        let inverse = match c {
            Change::Insert(i, s) => {
                if s.tool == 4 {
                    self.zoom = 1.
                }
                if i == self.done.len() {
                    Self::apply(&mut self.canvas, &s);
                    self.done.push(s);
                    return Change::Remove(i);
                }
                self.done.insert(i, s);
                Change::Remove(i)
            }
            Change::Remove(i) => {
                let old = self.done.remove(i);
                if old.tool == 4 {
                    self.zoom = 1.
                }
                Change::Insert(i, old)
            }
            Change::Replace(i, s) => Change::Replace(i, std::mem::replace(&mut self.done[i], s)),
        };
        self.rebuild(None);
        inverse
    }
    pub(super) unsafe fn record_change(&mut self, c: Change) {
        let inv = self.execute(c);
        self.history.push(inv);
        self.undone.clear();
    }
    pub unsafe fn undo(&mut self) {
        if self.drag.is_some() || self.draft.is_some() {
            return;
        }
        self.selected = None;
        if let Some(c) = self.history.pop() {
            let inv = self.execute(c);
            self.undone.push(inv);
        }
    }
    pub unsafe fn redo(&mut self) {
        if self.drag.is_some() || self.draft.is_some() {
            return;
        }
        self.selected = None;
        if let Some(c) = self.undone.pop() {
            let inv = self.execute(c);
            self.history.push(inv);
        }
    }
    fn offset(&self, i: usize) -> Pt {
        self.done[i + 1..]
            .iter()
            .filter(|s| s.tool == 4)
            .fold((0, 0), |(x, y), s| {
                let r = R::between(s.pts[0], s.pts[1]);
                (x + r.0, y + r.1)
            })
    }
    fn local(&self, i: usize) -> Stroke {
        let mut s = self.done[i].clone();
        let (x, y) = self.offset(i);
        s.shift(-x, -y);
        s
    }
    pub unsafe fn object_at(&self, p: Pt) -> Option<usize> {
        if !self.inside(p) || self.draft.is_some() || self.entry.is_some() {
            return None;
        }
        let (mut x, mut y) = self.point(p);
        let pad = (6 * self.canvas.w / self.area().2).max(2);
        for (i, s) in self.done.iter().enumerate().rev() {
            if s.tool == 4 {
                let r = R::between(s.pts[0], s.pts[1]);
                x += r.0;
                y += r.1;
            } else if matches!(s.tool, 0 | TEXT) && s.hit(self.canvas.dc, (x, y), pad) {
                return Some(i);
            }
        }
        None
    }
    pub fn select(&mut self, i: usize) {
        let s = &self.done[i];
        self.selected = Some(i);
        self.tool = s.tool;
        self.color = COLORS.iter().position(|&c| c == s.color).unwrap_or(0);
        if self.tool == TEXT {
            self.font_size = s.width
        } else {
            self.widths[0] = s.width
        }
    }
    pub unsafe fn begin_drag(&mut self, i: usize, p: Pt) {
        self.select(i);
        self.drag = Some((self.point(p), self.local(i)));
    }
    pub unsafe fn drag_to(&mut self, p: Pt) {
        let Some((a, mut s)) = self.drag.clone() else {
            return;
        };
        let b = self.point(p);
        if self.entry.is_none() && a == b {
            return;
        }
        let R(x, y, w, h) = s.bounds(self.canvas.dc);
        let dx = (b.0 - a.0).clamp(-x, (self.canvas.w - w).max(0) - x);
        let dy = (b.1 - a.1).clamp(-y, (self.canvas.h - h).max(0) - y);
        s.shift(dx, dy);
        if self.entry.is_none() {
            self.rebuild(self.selected)
        }
        self.entry = Some(s);
    }
    pub unsafe fn finish_object(&mut self, commit: bool) {
        self.drag = None;
        let Some(mut s) = self.entry.take() else {
            return;
        };
        if !commit || (s.tool == TEXT && s.text.trim().is_empty()) {
            if self.selected.is_some() {
                self.rebuild(None)
            }
            return;
        }
        if let Some(i) = self.selected {
            let (x, y) = self.offset(i);
            s.shift(x, y);
            if self.done[i] == s {
                self.rebuild(None)
            } else {
                self.record_change(Change::Replace(i, s))
            }
        } else {
            let i = self.done.len();
            self.record_change(Change::Insert(i, s));
            self.selected = Some(i);
        }
    }
    pub unsafe fn new_text(&mut self, p: Pt) {
        self.selected = None;
        self.tool = TEXT;
        self.entry = Some(Stroke {
            tool: TEXT,
            pts: vec![self.point(p)],
            text: String::new(),
            color: COLORS[self.color],
            width: self.font_size,
        });
    }
    pub unsafe fn edit_text(&mut self, i: usize) {
        self.select(i);
        self.entry = Some(self.local(i));
        self.rebuild(Some(i))
    }
    pub fn selected_text(&self) -> Option<usize> {
        self.selected.filter(|&i| self.done[i].tool == TEXT)
    }
    pub unsafe fn remove_selected(&mut self) {
        if self.drag.is_some() || self.entry.is_some() {
            return;
        }
        if let Some(i) = self.selected.take() {
            self.record_change(Change::Remove(i))
        }
    }
    pub unsafe fn style(&mut self) {
        if self.drag.is_some() {
            return;
        }
        let Some(mut s) = self
            .entry
            .clone()
            .or_else(|| self.selected.map(|i| self.local(i)))
        else {
            return;
        };
        s.color = COLORS[self.color];
        if s.tool == TEXT {
            s.width = self.font_size;
            let R(_, _, w, h) = s.bounds(self.canvas.dc);
            s.pts[0].0 = s.pts[0].0.min((self.canvas.w - w).max(0));
            s.pts[0].1 = s.pts[0].1.min((self.canvas.h - h).max(0));
        } else {
            s.width = self.widths[0];
        }
        if self.entry.is_some() {
            self.entry = Some(s)
        } else if let Some(i) = self.selected {
            let (x, y) = self.offset(i);
            s.shift(x, y);
            if self.done[i] != s {
                self.record_change(Change::Replace(i, s))
            }
        }
    }
    pub(super) unsafe fn outline_object(&self, d: HDC, r: R) {
        let Some(s) = self
            .entry
            .clone()
            .or_else(|| self.selected.map(|i| self.local(i)))
        else {
            return;
        };
        let R(x, y, w, h) = s.bounds(self.canvas.dc);
        let sx = |v: i32| r.0 + (v as f64 * r.2 as f64 / self.canvas.w as f64).round() as i32;
        let sy = |v: i32| r.1 + (v as f64 * r.3 as f64 / self.canvas.h as f64).round() as i32;
        if s.tool == TEXT {
            let box_r = R(
                sx(x) - 3,
                sy(y) - 3,
                sx(x + w) - sx(x) + 6,
                sy(y + h) - sy(y) + 6,
            );
            border(d, box_r, MINT, 1);
        } else {
            for (x, y) in s.pts {
                card(d, R(sx(x) - 4, sy(y) - 4, 8, 8), INK, 4);
                card(d, R(sx(x) - 3, sy(y) - 3, 6, 6), MINT, 3);
            }
        }
    }
}
