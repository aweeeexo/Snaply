use super::*;
pub const BG: u32 = 0x141619;
pub const PANEL: u32 = 0x202327;
pub const HOVER: u32 = 0x30353b;
pub const EDGE: u32 = 0x35393e;
pub const FG: u32 = 0xf5f7f8;
pub const MUTED: u32 = 0xa7adb7;
pub const MINT: u32 = 0x83efc1;
pub const INK: u32 = 0x0d2920;
pub fn rgb(c: u32) -> u32 {
    c.swap_bytes() >> 8
}
pub fn contrast(c: u32) -> u32 {
    if (c >> 16) * 299 + ((c >> 8) & 255) * 587 + (c & 255) * 114 > 142000 {
        0x101419
    } else {
        0xffffff
    }
}
pub unsafe fn outline(d: HDC, R(x, y, w, h): R, c: u32) {
    border(d, R(x - 3, y - 3, w + 6, h + 6), contrast(c), 1);
    border(d, R(x - 2, y - 2, w + 4, h + 4), c, 2);
}
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct R(pub i32, pub i32, pub i32, pub i32);
pub type Pt = (i32, i32);
impl R {
    pub fn rect(self) -> RECT {
        RECT {
            left: self.0,
            top: self.1,
            right: self.0 + self.2,
            bottom: self.1 + self.3,
        }
    }
    pub fn contains(self, (x, y): Pt) -> bool {
        x >= self.0 && x < self.0 + self.2 && y >= self.1 && y < self.1 + self.3
    }
    pub fn between((x, y): Pt, (a, b): Pt) -> Self {
        Self(x.min(a), y.min(b), (x - a).abs(), (y - b).abs())
    }
    pub fn fit(self, w: i32, h: i32) -> Self {
        let s = (self.2 as f64 / w as f64).min(self.3 as f64 / h as f64);
        let (w, h) = (
            (w as f64 * s).round().max(1.) as i32,
            (h as f64 * s).round().max(1.) as i32,
        );
        Self(self.0 + (self.2 - w) / 2, self.1 + (self.3 - h) / 2, w, h)
    }
}
pub unsafe fn fill(d: HDC, r: R, c: u32) {
    if r.2 <= 0 || r.3 <= 0 {
        return;
    }
    SetDCBrushColor(d, rgb(c));
    FillRect(d, &r.rect(), GetStockObject(DC_BRUSH));
}
pub unsafe fn card(d: HDC, R(x, y, w, h): R, c: u32, rad: i32) {
    let b = SelectObject(d, GetStockObject(DC_BRUSH));
    let p = SelectObject(d, GetStockObject(NULL_PEN));
    SetDCBrushColor(d, rgb(c));
    RoundRect(d, x, y, x + w + 1, y + h + 1, rad * 2, rad * 2);
    SelectObject(d, b);
    SelectObject(d, p);
}
pub unsafe fn border(d: HDC, R(x, y, w, h): R, c: u32, t: i32) {
    for r in [
        R(x, y, w, t),
        R(x, y + h - t, w, t),
        R(x, y, t, h),
        R(x + w - t, y, t, h),
    ] {
        fill(d, r, c)
    }
}
pub unsafe fn label(d: HDC, r: R, s: &str, size: i32, c: u32, bold: bool, center: bool) {
    let f = CreateFontW(
        -size,
        0,
        0,
        0,
        if bold { 600 } else { 400 },
        0,
        0,
        0,
        1,
        0,
        0,
        5,
        0,
        wide("Segoe UI").as_ptr(),
    );
    let old = SelectObject(d, f);
    SetTextColor(d, rgb(c));
    SetBkMode(d, TRANSPARENT as _);
    DrawTextW(
        d,
        wide(s).as_ptr(),
        -1,
        &mut r.rect(),
        DT_VCENTER
            | DT_SINGLELINE
            | DT_NOPREFIX
            | DT_END_ELLIPSIS
            | if center { DT_CENTER } else { 0 },
    );
    SelectObject(d, old);
    DeleteObject(f);
}
pub unsafe fn line(d: HDC, pts: &[Pt], c: u32, t: i32) {
    let p = CreatePen(PS_SOLID, t, rgb(c));
    let old = SelectObject(d, p);
    MoveToEx(d, pts[0].0, pts[0].1, null_mut());
    for &(x, y) in &pts[1..] {
        LineTo(d, x, y);
    }
    SelectObject(d, old);
    DeleteObject(p);
}
pub struct Surface {
    pub mask: Option<Vec<u8>>,
    pub dc: HDC,
    pub w: i32,
    pub h: i32,
    bmp: HBITMAP,
    prev: HGDIOBJ,
    data: *mut u8,
}
impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.prev);
            DeleteObject(self.bmp);
            DeleteDC(self.dc);
        }
    }
}
pub fn info(w: i32, h: i32) -> BITMAPINFO {
    unsafe {
        let mut i: BITMAPINFO = zeroed();
        i.bmiHeader.biSize = 40;
        i.bmiHeader.biWidth = w;
        i.bmiHeader.biHeight = h;
        i.bmiHeader.biPlanes = 1;
        i.bmiHeader.biBitCount = 32;
        i
    }
}
impl Surface {
    pub unsafe fn new(w: i32, h: i32) -> Self {
        assert!(w > 0 && h > 0);
        let dc = CreateCompatibleDC(null_mut());
        let mut bits = null_mut();
        let bmp = CreateDIBSection(dc, &info(w, -h), DIB_RGB_COLORS, &mut bits, null_mut(), 0);
        assert!(!bmp.is_null() && !bits.is_null());
        let prev = SelectObject(dc, bmp);
        Self {
            dc,
            w,
            h,
            bmp,
            prev,
            data: bits.cast(),
            mask: None,
        }
    }
    pub unsafe fn bytes(&mut self) -> &mut [u8] {
        GdiFlush();
        std::slice::from_raw_parts_mut(self.data, self.w as usize * self.h as usize * 4)
    }
    pub unsafe fn crop(&self, R(x, y, w, h): R) -> Self {
        let mut dst = Self::new(w, h);
        BitBlt(dst.dc, 0, 0, w, h, self.dc, x, y, SRCCOPY);
        if let Some(mask) = &self.mask {
            let mut out = Vec::with_capacity((w * h) as usize);
            for row in y..y + h {
                let i = (row * self.w + x) as usize;
                out.extend_from_slice(&mask[i..i + w as usize]);
            }
            dst.mask = Some(out);
        }
        dst
    }
    pub unsafe fn checker(&mut self) {
        if let Some(mask) = self.mask.take() {
            let w = self.w as usize;
            for (i, p) in self.bytes().chunks_exact_mut(4).enumerate() {
                if mask[i] == 0 {
                    let c = if ((i / w / 12) + (i % w / 12)) % 2 == 0 {
                        37
                    } else {
                        46
                    };
                    p.copy_from_slice(&[c + 4, c + 2, c, 0]);
                }
            }
            self.mask = Some(mask);
        }
    }
    pub unsafe fn image(&mut self) -> Picture {
        let mut pixels = self.bytes().to_vec();
        if let Some(m) = &self.mask {
            for (p, &a) in pixels.chunks_exact_mut(4).zip(m) {
                if a == 0 {
                    p.fill(0)
                } else {
                    p[3] = a
                }
            }
        }
        Picture {
            w: self.w,
            h: self.h,
            pixels,
            alpha: self.mask.is_some(),
        }
    }
    pub unsafe fn draw(&self, d: HDC, R(x, y, w, h): R) {
        SetStretchBltMode(d, HALFTONE);
        SetBrushOrgEx(d, 0, 0, null_mut());
        StretchBlt(d, x, y, w, h, self.dc, 0, 0, self.w, self.h, SRCCOPY);
    }
}
pub struct Picture {
    pub alpha: bool,
    pub w: i32,
    pub h: i32,
    pub pixels: Vec<u8>,
}
impl Picture {
    pub unsafe fn surface(&self) -> Surface {
        let mut b = Surface::new(self.w, self.h);
        b.bytes().copy_from_slice(&self.pixels);
        if self.alpha {
            b.mask = Some(self.pixels.chunks_exact(4).map(|p| p[3]).collect());
            b.checker();
        }
        b
    }
    pub fn save(&self, p: &Path) -> std::io::Result<()> {
        let mut f = std::io::BufWriter::new(fs::File::create(p)?);
        self.encode(&mut f)?;
        std::io::Write::flush(&mut f)
    }
    fn encode(&self, f: impl std::io::Write) -> std::io::Result<()> {
        let mut enc = png::Encoder::new(f, self.w as _, self.h as _);
        enc.set_color(if self.alpha {
            png::ColorType::Rgba
        } else {
            png::ColorType::Rgb
        });
        enc.set_compression(png::Compression::Fast);
        let mut out = Vec::with_capacity(self.pixels.len() / 4 * if self.alpha { 4 } else { 3 });
        for px in self.pixels.chunks_exact(4) {
            out.extend_from_slice(&[px[2], px[1], px[0]]);
            if self.alpha {
                out.push(px[3]);
            }
        }
        let mut writer = enc.write_header()?;
        writer.write_image_data(&out)?;
        writer.finish()?;
        Ok(())
    }
    pub fn read(p: &Path) -> Option<Self> {
        let mut reader = png::Decoder::new(std::io::BufReader::new(fs::File::open(p).ok()?))
            .read_info()
            .ok()?;
        if reader.output_buffer_size() > 200_000_000 {
            return None;
        }
        let mut buf = vec![0; reader.output_buffer_size()];
        let i = reader.next_frame(&mut buf).ok()?;
        let alpha = i.color_type == png::ColorType::Rgba;
        if (!alpha && i.color_type != png::ColorType::Rgb) || i.bit_depth != png::BitDepth::Eight {
            return None;
        }
        let mut pixels = Vec::with_capacity(buf.len() / 3 * 4);
        for px in buf.chunks_exact(if alpha { 4 } else { 3 }) {
            pixels.extend_from_slice(&[px[2], px[1], px[0], if alpha { px[3] } else { 255 }]);
        }
        Some(Self {
            w: i.width as _,
            alpha,
            h: i.height as _,
            pixels,
        })
    }
    pub unsafe fn copy(&self, hwnd: HWND) -> bool {
        let block = GlobalAlloc(GMEM_MOVEABLE, 40 + self.pixels.len());
        if block.is_null() {
            return false;
        }
        let ptr = GlobalLock(block).cast::<u8>();
        if ptr.is_null() {
            GlobalFree(block);
            return false;
        }
        std::ptr::write(ptr.cast(), info(self.w, self.h).bmiHeader);
        let stride = self.w as usize * 4;
        for (i, row) in self.pixels.chunks_exact(stride).rev().enumerate() {
            let dst = ptr.add(40 + i * stride);
            std::ptr::copy_nonoverlapping(row.as_ptr(), dst, stride);
            if self.alpha {
                for px in std::slice::from_raw_parts_mut(dst, stride).chunks_exact_mut(4) {
                    if px[3] == 0 {
                        px.fill(255);
                    }
                }
            }
        }
        GlobalUnlock(block);
        let mut png = Vec::new();
        let format = if self.alpha && self.encode(&mut png).is_ok() {
            RegisterClipboardFormatW(wide("PNG").as_ptr())
        } else {
            0
        };
        for _ in 0..12 {
            if OpenClipboard(hwnd) != 0 {
                let empty = EmptyClipboard() != 0;
                let mut transparent = false;
                if empty && format != 0 {
                    let data = GlobalAlloc(GMEM_MOVEABLE, png.len());
                    if !data.is_null() {
                        let dest = GlobalLock(data);
                        if !dest.is_null() {
                            std::ptr::copy_nonoverlapping(png.as_ptr(), dest.cast(), png.len());
                            GlobalUnlock(data);
                            transparent = !SetClipboardData(format, data).is_null();
                        }
                        if !transparent {
                            GlobalFree(data);
                        }
                    }
                }
                let ok = empty && !SetClipboardData(8, block).is_null();
                CloseClipboard();
                if ok {
                    return true;
                }
                if transparent {
                    GlobalFree(block);
                    return true;
                }
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(8));
        }
        GlobalFree(block);
        false
    }
}
pub unsafe fn desktop() -> (i32, i32, i32, i32) {
    (
        GetSystemMetrics(76),
        GetSystemMetrics(77),
        GetSystemMetrics(78),
        GetSystemMetrics(79),
    )
}
pub unsafe fn grab() -> Option<Surface> {
    let (x, y, w, h) = desktop();
    if w <= 0 || h <= 0 {
        return None;
    }
    let screen = GetDC(null_mut());
    if screen.is_null() {
        return None;
    }
    let b = Surface::new(w, h);
    let ok = BitBlt(b.dc, 0, 0, w, h, screen, x, y, SRCCOPY | CAPTUREBLT);
    ReleaseDC(null_mut(), screen);
    (ok != 0).then_some(b)
}
