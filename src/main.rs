#![windows_subsystem = "windows"]
use std::{
    cell::RefCell,
    fs,
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::{Dwm::DwmFlush, Gdi::*},
    System::{
        DataExchange::*, LibraryLoader::*, Memory::*, Registry::*, SystemInformation::*,
        Threading::*,
    },
    UI::{
        Controls::Dialogs::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*,
        WindowsAndMessaging::*,
    },
};
mod editor;
mod graphics;
mod keys;
mod store;
mod text_input;
mod ui;
use editor::*;
use graphics::*;
use store::*;
use ui::Act;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
const HOT: u32 = WM_APP + 10;
const TRAY: u32 = WM_APP + 11;
const READY: u32 = WM_APP + 12;
const OPEN: u32 = WM_APP + 13;
const CLASS: &str = "Snaply.Window.83C56A20";
#[derive(PartialEq, Clone, Copy)]
enum Mode {
    Off,
    Select,
    History,
    Settings,
    Edit,
}
struct App {
    win: HWND,
    mode: Mode,
    lib: Library,
    keys: [u32; 5],
    record: Option<usize>,
    run: bool,
    frame: u32,
    sample: Option<Surface>,
    hits: Vec<(R, Act)>,
    mouse: Pt,
    note: String,
    page: usize,
    editor: Option<Editor>,
    input: Option<text_input::Input>,
    last_click: Option<(usize, Pt, std::time::Instant)>,
    suspended: Option<(Editor, RECT, bool)>,
    sel: Option<Selection>,
    size: Pt,
    restart: u32,
    back: Option<Surface>,
    from_history: bool,
}
impl App {
    unsafe fn new(win: HWND) -> Self {
        let keys = read_keys();
        keys::set(keys);
        Self {
            win,
            mode: Mode::Off,
            lib: Library::open(win),
            keys,
            record: None,
            run: startup(None),
            frame: read_frame(),
            sample: None,
            hits: vec![],
            mouse: (-1, -1),
            note: String::new(),
            page: 0,
            editor: None,
            input: None,
            last_click: None,
            suspended: None,
            sel: None,
            size: (840, 580),
            restart: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            back: None,
            from_history: false,
        }
    }
    unsafe fn tray(&self, op: u32) -> bool {
        let mut n: NOTIFYICONDATAW = zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as _;
        n.hWnd = self.win;
        n.uID = 1;
        n.uFlags = NIF_TIP | NIF_ICON | NIF_MESSAGE;
        n.uCallbackMessage = TRAY;
        n.hIcon = LoadIconW(GetModuleHandleW(null()), 1 as _);
        if n.hIcon.is_null() {
            n.hIcon = LoadIconW(null_mut(), IDI_APPLICATION)
        }
        let tip = wide("Snaply  ·  История снимков");
        n.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(op, &n) != 0
    }
    unsafe fn menu(&mut self) {
        let m = CreatePopupMenu();
        for (i, title) in keys::ACTIONS.iter().enumerate() {
            AppendMenuW(
                m,
                MF_STRING,
                i + 1,
                wide(&format!("{}\t{}", title, keys::name(self.keys[i]))).as_ptr(),
            );
        }
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        AppendMenuW(m, MF_STRING, 6, wide("Настройки").as_ptr());
        AppendMenuW(m, MF_STRING, 7, wide("Выход").as_ptr());
        let mut p = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(self.win);
        let n = TrackPopupMenu(
            m,
            TPM_RETURNCMD | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            self.win,
            null(),
        );
        DestroyMenu(m);
        PostMessageW(self.win, WM_NULL, 0, 0);
        match n {
            1..=5 => {
                PostMessageW(self.win, HOT, (n - 1) as _, 0);
            }
            6 if self.mode != Mode::Edit && self.mode != Mode::Select => self.show(Mode::Settings),
            7 => self.exit(),
            _ => {}
        }
    }
    unsafe fn alert(&self, s: &str) {
        assert!(!cfg!(test), "Unexpected alert: {s}");
        MessageBoxW(
            self.win,
            wide(s).as_ptr(),
            wide("Snaply").as_ptr(),
            MB_OK | MB_ICONINFORMATION | MB_TOPMOST,
        );
    }
    unsafe fn yes(&self, s: &str) -> bool {
        MessageBoxW(
            self.win,
            wide(s).as_ptr(),
            wide("Snaply").as_ptr(),
            MB_YESNO | MB_DEFBUTTON2 | MB_TOPMOST,
        ) == IDYES
    }
    unsafe fn repaint(&self) {
        InvalidateRect(self.win, null(), 0);
    }
    unsafe fn message(&mut self, s: &str) {
        self.note = s.into();
        SetTimer(self.win, 1, 3200, None);
        self.repaint();
    }
    fn cancel_record(&mut self) {
        keys::record(false);
        self.record = None
    }
    unsafe fn hide(&mut self) {
        self.input = None;
        self.last_click = None;
        self.cancel_record();
        self.mode = Mode::Off;
        ReleaseCapture();
        ShowWindow(self.win, SW_HIDE);
        self.editor = None;
        self.sel = None;
        self.back = None;
        self.sample = None;
        self.hits.clear();
        self.note.clear();
    }
    unsafe fn close(&mut self) {
        if self.mode == Mode::Select {
            self.end_capture(true);
            return;
        }
        let back = self.mode == Mode::Edit && self.from_history;
        if self.mode == Mode::Edit
            && self.editor.as_ref().is_some_and(|e| e.dirty())
            && !self.yes("Закрыть редактор без сохранения изменений?")
        {
            return;
        }
        self.hide();
        if back {
            self.show(Mode::History)
        }
    }
    unsafe fn exit(&mut self) {
        if (self.editor.as_ref().is_some_and(|e| e.dirty())
            || self.suspended.as_ref().is_some_and(|(e, _, _)| e.dirty()))
            && !self.yes("Выйти без сохранения изменений?")
        {
            return;
        }
        self.hide();
        self.tray(NIM_DELETE);
        self.lib.stop();
        PostQuitMessage(0);
    }
    unsafe fn show(&mut self, mode: Mode) {
        self.cancel_record();
        self.hits.clear();
        self.mouse = (-1, -1);
        self.note.clear();
        let old = self.mode;
        self.mode = mode;
        if old == Mode::Off || old == Mode::Select {
            let mut p = zeroed();
            GetCursorPos(&mut p);
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as _;
            let mon = MonitorFromPoint(p, MONITOR_DEFAULTTONEAREST);
            GetMonitorInfoW(mon, &mut mi);
            let r = mi.rcWork;
            let mut dpi = 96;
            let mut dy = 96;
            GetDpiForMonitor(mon, MDT_EFFECTIVE_DPI, &mut dpi, &mut dy);
            let scale = (dpi as f64 / 96.)
                .min((r.right - r.left - 16) as f64 / 840.)
                .min((r.bottom - r.top - 16) as f64 / 580.);
            let (w, h) = ((840. * scale) as i32, (580. * scale) as i32);
            self.size = (w, h);
            SetWindowPos(
                self.win,
                HWND_NOTOPMOST,
                (r.right + r.left - w) / 2,
                (r.bottom + r.top - h) / 2,
                w,
                h,
                SWP_SHOWWINDOW,
            );
        }
        SetForegroundWindow(self.win);
        self.repaint()
    }
    unsafe fn suspend_editor(&mut self) {
        self.end_input(true);
        if let Some(mut editor) = self.editor.take() {
            editor.finish_object(true);
            editor.pan = None;
            editor.finish();
            let mut r = zeroed();
            GetWindowRect(self.win, &mut r);
            self.suspended = Some((editor, r, GetForegroundWindow() == self.win));
        }
    }
    unsafe fn end_capture(&mut self, activate: bool) {
        if self.mode == Mode::Select {
            self.hide();
        }
        if let Some((editor, r, focused)) = self.suspended.take() {
            self.editor = Some(editor);
            self.mode = Mode::Edit;
            self.mouse = (-1, -1);
            self.size = (r.right - r.left, r.bottom - r.top);
            let focus = focused && activate;
            let order = if focus { HWND_NOTOPMOST } else { HWND_BOTTOM };
            SetWindowPos(
                self.win,
                order,
                r.left,
                r.top,
                self.size.0,
                self.size.1,
                SWP_SHOWWINDOW | SWP_NOACTIVATE,
            );
            if focus {
                SetForegroundWindow(self.win);
            }
            self.repaint();
        }
    }
    unsafe fn capture(&mut self, kind: usize) {
        if self.mode == Mode::Select {
            return;
        }
        if self.mode == Mode::Edit {
            self.suspend_editor();
        }
        if self.mode != Mode::Off {
            self.hide();
            DwmFlush();
        }
        #[cfg(not(test))]
        let frame = grab();
        #[cfg(test)]
        let frame = Some(Surface::new(240, 160));
        let Some(mut b) = frame else {
            self.end_capture(true);
            self.alert("Не удалось получить изображение рабочего стола.");
            return;
        };
        if kind == 0 {
            self.end_capture(true);
            self.commit(b.image());
            return;
        }
        #[cfg(not(test))]
        let (x, y, w, h) = desktop();
        #[cfg(test)]
        let (x, y, w, h) = (0, 0, b.w, b.h);
        if (w, h) != (b.w, b.h) {
            self.end_capture(true);
            return;
        }
        let mut p = zeroed();
        GetCursorPos(&mut p);
        self.sel = Some(Selection::new(b, (p.x - x, p.y - y), self.frame, kind == 4));
        self.mode = Mode::Select;
        self.back = Some(Surface::new(w, h));
        self.size = (w, h);
        SetWindowPos(self.win, HWND_TOPMOST, x, y, w, h, SWP_SHOWWINDOW);
        SetForegroundWindow(self.win);
        SetFocus(self.win);
        SetCursor(LoadCursorW(null_mut(), IDC_CROSS));
        self.repaint();
    }
    unsafe fn commit(&mut self, p: Picture) {
        let ok = cfg!(test) || p.copy(self.win);
        self.lib.add(p);
        self.page = 0;
        if !ok {
            self.alert("Буфер обмена занят. Снимок доступен в истории.")
        }
    }
    unsafe fn ready(&mut self) {
        while let Ok(r) = self.lib.rx.try_recv() {
            match r {
                Reply::Saved(n, ok) => {
                    if let Some(e) = self.lib.items.iter_mut().find(|e| e.name == n) {
                        if ok {
                            e.pending = None
                        } else {
                            self.alert("PNG не записан. Проверьте место на диске. Снимок останется в памяти до выхода.");
                        }
                    }
                    if ok {
                        while self.lib.items.len() > 100 {
                            self.lib.remove(self.lib.items.len() - 1);
                        }
                    }
                }
                Reply::Thumb(n, t) => {
                    if let Some(e) = self.lib.items.iter_mut().find(|e| e.name == n) {
                        e.thumb = t.map(|p| p.surface())
                    }
                }
                Reply::Failed => self.alert("Не удалось удалить PNG. Проверьте папку истории."),
            }
        }
        if self.mode == Mode::History {
            self.repaint()
        }
    }
    unsafe fn edit(&mut self, i: usize) {
        let Some(p) = self.lib.items.get(i).and_then(Entry::read) else {
            self.show(Mode::History);
            self.message("Снимок недоступен");
            return;
        };
        self.from_history = self.mode == Mode::History;
        self.editor = Some(Editor::new(p.surface()));
        self.show(Mode::Edit);
    }
    unsafe fn save_keys(&mut self, k: [u32; 5]) {
        let s = k
            .iter()
            .map(|n| n.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        if fs::write(root().join("keys.txt"), s).is_err() {
            self.message("Не удалось сохранить настройки");
            return;
        }
        self.keys = k;
        keys::set(k);
        self.message("Сочетания сохранены")
    }
    unsafe fn hot(&mut self, id: usize, k: u32) {
        if id == 5 {
            if let Some(i) = self.record {
                self.cancel_record();
                if k & 255 == 27 {
                    self.message("Изменение отменено")
                } else if !keys::valid(k) {
                    self.message("Используйте Ctrl, Alt или Win с буквой, F1–F12 или Print Screen")
                } else if self.keys.iter().enumerate().any(|(j, &n)| i != j && n == k) {
                    self.message("Сочетание уже назначено другому действию")
                } else {
                    let mut v = self.keys;
                    v[i] = k;
                    self.save_keys(v)
                }
            }
            return;
        }
        if self.mode == Mode::Select || (self.mode == Mode::Edit && !matches!(id, 0 | 1 | 4)) {
            return;
        }
        match id {
            0 | 1 | 4 => self.capture(id),
            2 => {
                if self.lib.items.is_empty() {
                    self.show(Mode::History)
                } else {
                    self.edit(0)
                }
            }
            3 => {
                if self.mode == Mode::History {
                    self.hide()
                } else {
                    self.show(Mode::History)
                }
            }
            _ => {}
        }
    }
    unsafe fn export(&mut self) {
        let mut buf = [0u16; 1024];
        let name = wide(&format!("Snaply_{}.png", stamp()));
        buf[..name.len()].copy_from_slice(&name);
        let filter = wide("PNG (*.png)\0*.png\0");
        let ext = wide("png");
        let mut of: OPENFILENAMEW = zeroed();
        of.lStructSize = size_of::<OPENFILENAMEW>() as _;
        of.hwndOwner = self.win;
        of.lpstrFilter = filter.as_ptr();
        of.lpstrDefExt = ext.as_ptr();
        of.lpstrFile = buf.as_mut_ptr();
        of.nMaxFile = 1024;
        of.Flags = OFN_OVERWRITEPROMPT | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
        if GetSaveFileNameW(&mut of) != 0 {
            let file = PathBuf::from(String::from_utf16_lossy(
                &buf[..buf.iter().position(|&n| n == 0).unwrap_or(1024)],
            ));
            if self
                .editor
                .as_mut()
                .unwrap()
                .canvas
                .image()
                .save(&file)
                .is_err()
            {
                self.alert("Не удалось записать файл.")
            } else {
                self.hide()
            }
        }
    }
    unsafe fn act(&mut self, a: Act) {
        use Act::*;
        self.cancel_record();
        if matches!(a, Done | Export) {
            if let Some(editor) = self.editor.as_mut() {
                if editor.drag.is_some() {
                    editor.finish_object(true);
                }
                editor.finish();
                editor.pan = None;
                ReleaseCapture();
            }
        }
        if self.input.is_some() && !matches!(a, Thickness(_) | Color(_) | Zoom(_) | Close) {
            self.end_input(true);
        }
        match a {
            Accept => {}
            Close => self.close(),
            History => self.show(Mode::History),
            Settings => self.show(Mode::Settings),
            Region => self.capture(1),
            Lasso => self.capture(4),
            Key(i) => {
                self.record = Some(i);
                keys::record(true);
                self.note.clear()
            }
            Reset => self.save_keys(keys::DEFAULT),
            Frame(mut value) => {
                if value > 0xffffff {
                    let mut palette = [0xffffffu32; 16];
                    palette[0] = rgb(self.frame);
                    let mut picker: CHOOSECOLORW = zeroed();
                    picker.lStructSize = size_of::<CHOOSECOLORW>() as _;
                    picker.hwndOwner = self.win;
                    picker.rgbResult = rgb(self.frame);
                    picker.lpCustColors = palette.as_mut_ptr();
                    picker.Flags = CC_FULLOPEN | CC_RGBINIT;
                    if ChooseColorW(&mut picker) == 0 {
                        self.repaint();
                        return;
                    }
                    value = rgb(picker.rgbResult);
                }
                if fs::write(root().join("frame.txt"), format!("{value:06X}")).is_ok() {
                    self.frame = value;
                } else {
                    self.message("Не удалось сохранить цвет")
                }
            }
            Run => {
                let want = !self.run;
                self.run = startup(Some(want));
                if want != self.run {
                    self.message("Не удалось изменить автозапуск")
                }
            }
            Folder => {
                ShellExecuteW(
                    self.win,
                    wide("open").as_ptr(),
                    wide(&folder().to_string_lossy()).as_ptr(),
                    null(),
                    null(),
                    SW_SHOWNORMAL,
                );
            }
            Copy(i) => {
                if let Some(p) = self.lib.items.get(i).and_then(Entry::read) {
                    if p.copy(self.win) {
                        self.hide()
                    } else {
                        self.message("Буфер обмена занят")
                    }
                } else {
                    self.message("Снимок недоступен")
                }
            }
            Edit(i) => self.edit(i),
            Delete(i) => {
                if i < self.lib.items.len() && self.yes("Удалить снимок из истории и с диска?")
                {
                    self.lib.remove(i);
                    self.page = self.page.min(self.lib.items.len().saturating_sub(1) / 6);
                    self.hits.clear()
                }
            }
            Prev => {
                self.page = self.page.saturating_sub(1);
                self.hits.clear()
            }
            Next => {
                if (self.page + 1) * 6 < self.lib.items.len() {
                    self.page += 1;
                    self.hits.clear()
                }
            }
            Tool(i) => {
                let e = self.editor.as_mut().unwrap();
                e.selected = None;
                e.tool = i;
                self.last_click = None;
            }
            Color(i) => {
                let e = self.editor.as_mut().unwrap();
                e.color = i;
                e.style();
            }
            Zoom(n) => {
                let e = self.editor.as_mut().unwrap();
                e.zoom_at(e.center(), n as f64)
            }
            Fullscreen => self.fullscreen(),
            Thickness(n) => {
                let e = self.editor.as_mut().unwrap();
                if e.tool == TEXT && n != 0 {
                    e.change_width(n);
                    e.style();
                } else if e.tool < 3 && n != 0 {
                    e.change_width(n);
                    e.style();
                    let [a, b, p] = e.widths;
                    if fs::write(root().join("widths.txt"), format!("{a} {b} {p}")).is_err() {
                        self.alert("Не удалось сохранить толщину между запусками.")
                    }
                }
            }
            Undo => self.editor.as_mut().unwrap().undo(),
            Redo => self.editor.as_mut().unwrap().redo(),
            Done => {
                let p = self.editor.as_mut().unwrap().canvas.image();
                self.hide();
                self.commit(p)
            }
            Export => self.export(),
        }
        if let Some(input) = &self.input {
            SetFocus(input.window);
        }
        self.repaint();
    }
}

impl App {
    unsafe fn paint(&mut self) {
        let mut ps = zeroed();
        let d = BeginPaint(self.win, &mut ps);
        if let Some(s) = &self.sel {
            let r = ps.rcPaint;
            let b = self.back.as_ref().unwrap();
            let id = SaveDC(b.dc);
            IntersectClipRect(b.dc, r.left, r.top, r.right, r.bottom);
            s.draw(b.dc, r);
            RestoreDC(b.dc, id);
            BitBlt(
                d,
                r.left,
                r.top,
                r.right - r.left,
                r.bottom - r.top,
                b.dc,
                r.left,
                r.top,
                SRCCOPY,
            );
        } else if self.mode != Mode::Off {
            let (w, h) = self.size;
            let b = self
                .back
                .take()
                .filter(|s| s.w == w && s.h == h)
                .unwrap_or_else(|| Surface::new(w, h));
            self.render_panel(&b);
            BitBlt(d, 0, 0, w, h, b.dc, 0, 0, SRCCOPY);
            self.back = Some(b);
        }
        EndPaint(self.win, &ps);
    }
    fn layout(&self) -> Pt {
        if let Some(e) = &self.editor {
            (e.view.2 + 48, e.view.3 + 164)
        } else {
            (840, 580)
        }
    }
    fn logical(&self, (x, y): Pt) -> Pt {
        let (w, h) = self.layout();
        (x * w / self.size.0.max(1), y * h / self.size.1.max(1))
    }
    unsafe fn fullscreen(&mut self) {
        let Some(e) = self.editor.as_mut() else {
            return;
        };
        if e.draft.is_some() || e.pan.is_some() || e.drag.is_some() {
            return;
        }
        let target = if let Some(r) = e.restore.take() {
            e.resize(840, 580);
            r
        } else {
            let mut r = zeroed();
            if GetWindowRect(self.win, &mut r) == 0 {
                return;
            }
            let mon = MonitorFromWindow(self.win, MONITOR_DEFAULTTONEAREST);
            let mut mi: MONITORINFO = zeroed();
            mi.cbSize = size_of::<MONITORINFO>() as _;
            if GetMonitorInfoW(mon, &mut mi) == 0 {
                return;
            }
            let bounds = mi.rcMonitor;
            let (w, h) = (bounds.right - bounds.left, bounds.bottom - bounds.top);
            let scale = (GetDpiForWindow(self.win).max(96) as f64 / 96.)
                .min(w as f64 / 840.)
                .min(h as f64 / 580.);
            e.restore = Some(r);
            e.resize(
                (w as f64 / scale).round() as i32,
                (h as f64 / scale).round() as i32,
            );
            bounds
        };
        self.size = (target.right - target.left, target.bottom - target.top);
        self.hits.clear();
        self.mouse = (-1, -1);
        SetWindowPos(
            self.win,
            HWND_TOP,
            target.left,
            target.top,
            self.size.0,
            self.size.1,
            SWP_SHOWWINDOW | SWP_NOCOPYBITS,
        );
        self.repaint();
    }
    unsafe fn render_panel(&mut self, b: &Surface) {
        let id = SaveDC(b.dc);
        SetMapMode(b.dc, MM_ANISOTROPIC);
        let (w, h) = self.layout();
        SetWindowExtEx(b.dc, w, h, null_mut());
        SetViewportExtEx(b.dc, b.w, b.h, null_mut());
        self.draw(b.dc);
        RestoreDC(b.dc, id);
    }
    unsafe fn pointer(&mut self, msg: u32, l: LPARAM) {
        let raw = (l as i16 as i32, (l >> 16) as i16 as i32);
        if let Some(s) = self.sel.as_mut() {
            match msg {
                WM_LBUTTONDOWN => {
                    s.start = Some(raw);
                    s.path.clear();
                    if s.lasso {
                        s.path.push(raw);
                    }
                    s.end = raw;
                    SetCapture(self.win);
                }
                WM_MOUSEMOVE => {
                    let old = s.end;
                    let anchor = s.start;
                    s.update(raw, GetAsyncKeyState(32) < 0);
                    for (end, a) in [(old, anchor), (s.end, s.start)] {
                        let (x, y) = end;
                        if let Some(start) = a {
                            let R(l, t, w, h) = R::between(start, end);
                            InvalidateRect(self.win, &R(l - 3, t - 3, w + 6, h + 6).rect(), 0);
                        }
                        InvalidateRect(self.win, &R(x - 290, y - 195, 580, 390).rect(), 0);
                    }
                    return;
                }
                WM_LBUTTONUP => {
                    if s.start.is_some() {
                        s.update(raw, GetAsyncKeyState(32) < 0);
                        if let Some(pic) = s.selected() {
                            self.end_capture(true);
                            self.commit(pic);
                            return;
                        }
                        s.start = None;
                        ReleaseCapture();
                    }
                }
                _ => {}
            }
            self.repaint();
            return;
        }
        if self.mode == Mode::Off {
            return;
        }
        let p = self.logical(raw);
        let hit = |pos| {
            self.hits
                .iter()
                .find(|(r, _)| r.contains(pos))
                .map(|(_, a)| *a)
        };
        let a = hit(p);
        let moved = hit(self.mouse) != a;
        self.mouse = p;
        if msg == WM_LBUTTONDOWN
            && self.input.is_some()
            && self.editor.as_ref().is_some_and(|e| e.view.contains(p))
        {
            self.end_input(true);
            return;
        }
        if let Some(e) = self.editor.as_mut() {
            if e.drag.is_some() {
                e.drag_to(p);
                if msg == WM_LBUTTONUP {
                    e.finish_object(true);
                    ReleaseCapture();
                }
                self.repaint();
                return;
            }
            if let Some((_, up)) = e.pan {
                e.pan_to(p);
                if msg == up {
                    e.pan = None;
                    ReleaseCapture();
                }
                self.repaint();
                return;
            }
            if e.draft.is_none()
                && e.inside(p)
                && (msg == WM_MBUTTONDOWN || (msg == WM_LBUTTONDOWN && GetKeyState(32) < 0))
            {
                e.pan = Some((
                    p,
                    if msg == WM_MBUTTONDOWN {
                        WM_MBUTTONUP
                    } else {
                        WM_LBUTTONUP
                    },
                ));
                SetCapture(self.win);
                SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                return;
            }
            if msg == WM_LBUTTONDOWN && e.inside(p) {
                if e.tool != 3 && GetKeyState(17) >= 0 {
                    if let Some(i) = e.object_at(p) {
                        let double = self.last_click.take().is_some_and(|(idx, q, time)| {
                            idx == i
                                && (p.0 - q.0).abs() < 5
                                && (p.1 - q.1).abs() < 5
                                && time.elapsed().as_millis() <= GetDoubleClickTime() as u128
                        });
                        e.select(i);
                        if double && e.tool == TEXT {
                            e.edit_text(i);
                            self.begin_input();
                            return;
                        }
                        self.last_click = Some((i, p, std::time::Instant::now()));
                        e.begin_drag(i, p);
                        SetCapture(self.win);
                        SetCursor(LoadCursorW(null_mut(), IDC_SIZEALL));
                        self.repaint();
                        return;
                    }
                }
                self.last_click = None;
                if e.tool == TEXT {
                    e.new_text(p);
                    self.begin_input();
                    return;
                }
                e.start(p);
                SetCapture(self.win);
                return;
            }
            if e.draft.is_some() {
                e.update(p);
                if msg == WM_LBUTTONUP {
                    e.finish();
                    ReleaseCapture();
                }
                self.repaint();
                return;
            }
        }
        if msg == WM_LBUTTONDOWN {
            if let Some(a) = a {
                self.act(a)
            } else if p.1 < 70 && !self.editor.as_ref().is_some_and(|e| e.restore.is_some()) {
                self.cancel_record();
                PostMessageW(self.win, WM_NCLBUTTONDOWN, HTCAPTION as _, 0);
            }
        } else if moved {
            self.repaint()
        }
    }
    unsafe fn dispatch(&mut self, m: u32, w: WPARAM, l: LPARAM) -> Option<isize> {
        if m == self.restart && m != 0 {
            self.tray(NIM_ADD);
            return Some(0);
        }
        match m {
            WM_COMMAND if (w >> 16) == EN_CHANGE as usize && self.input.is_some() => {
                self.read_input();
                self.repaint();
            }
            WM_CTLCOLOREDIT => {
                let d = w as HDC;
                SetTextColor(d, rgb(FG));
                SetBkColor(d, rgb(PANEL));
                SetDCBrushColor(d, rgb(PANEL));
                return Some(GetStockObject(DC_BRUSH) as isize);
            }
            WM_CLOSE => self.close(),
            WM_QUERYENDSESSION => return Some(1),
            WM_ENDSESSION if w != 0 => self.exit(),
            WM_ERASEBKGND => return Some(1),
            WM_PAINT => self.paint(),
            WM_TIMER if w == 1 => {
                KillTimer(self.win, 1);
                self.note.clear();
                self.repaint()
            }
            WM_TIMER if w == 2 => {
                if self.tray(NIM_ADD) {
                    KillTimer(self.win, 2);
                }
            }
            TRAY => match l as u32 {
                WM_LBUTTONUP => {
                    if self.mode == Mode::Off {
                        self.show(Mode::History)
                    } else {
                        SetForegroundWindow(self.win);
                    }
                }
                WM_RBUTTONUP => self.menu(),
                _ => {}
            },
            HOT => self.hot(w, l as u32),
            READY => self.ready(),
            OPEN => {
                if self.mode == Mode::Off {
                    self.show(Mode::Settings)
                } else {
                    SetForegroundWindow(self.win);
                }
            }
            WM_SETCURSOR if l & 65535 == HTCLIENT as isize => {
                let cur = if self.editor.as_ref().is_some_and(|e| {
                    e.pan.is_some()
                        || e.drag.is_some()
                        || e.inside(self.mouse) && GetKeyState(32) < 0
                        || e.tool != 3 && GetKeyState(17) >= 0 && e.object_at(self.mouse).is_some()
                }) {
                    IDC_SIZEALL
                } else if self
                    .editor
                    .as_ref()
                    .is_some_and(|e| e.tool == TEXT && e.inside(self.mouse))
                {
                    IDC_IBEAM
                } else if self.mode == Mode::Select
                    || self.editor.as_ref().is_some_and(|e| e.inside(self.mouse))
                {
                    IDC_CROSS
                } else if self.hits.iter().any(|(r, _)| r.contains(self.mouse)) {
                    IDC_HAND
                } else {
                    IDC_ARROW
                };
                SetCursor(LoadCursorW(null_mut(), cur));
                return Some(1);
            }
            WM_LBUTTONDOWN | WM_LBUTTONUP | WM_MOUSEMOVE => self.pointer(m, l),
            WM_MBUTTONDOWN | WM_MBUTTONUP if self.mode == Mode::Edit => self.pointer(m, l),
            WM_CAPTURECHANGED if self.mode == Mode::Edit => {
                if let Some(e) = self.editor.as_mut() {
                    if e.drag.is_some() {
                        e.finish_object(true)
                    }
                    e.pan = None;
                    e.finish();
                    self.repaint();
                }
            }
            WM_RBUTTONDOWN | WM_DISPLAYCHANGE if self.mode == Mode::Select => {
                self.end_capture(true)
            }
            WM_ACTIVATEAPP if w == 0 => {
                self.cancel_record();
                if self.mode == Mode::Select {
                    self.end_capture(false)
                } else {
                    self.repaint()
                }
            }
            WM_MOUSEWHEEL if self.mode == Mode::Edit => {
                let mut pos = POINT {
                    x: l as i16 as i32,
                    y: (l >> 16) as i16 as i32,
                };
                ScreenToClient(self.win, &mut pos);
                let p = self.logical((pos.x, pos.y));
                let delta = (w >> 16) as i16;
                if delta != 0
                    && self
                        .hits
                        .iter()
                        .any(|(r, a)| matches!(a, Act::Thickness(_)) && r.contains(p))
                {
                    self.act(Act::Thickness(delta.signum() as i32));
                } else if self.editor.as_ref().unwrap().view.contains(p) && delta != 0 {
                    self.editor
                        .as_mut()
                        .unwrap()
                        .zoom_at(p, delta as f64 / 120.);
                    self.repaint();
                }
            }
            WM_MOUSEWHEEL if self.mode == Mode::History => self.act(if ((w >> 16) as i16) > 0 {
                Act::Prev
            } else {
                Act::Next
            }),
            WM_KEYDOWN | WM_KEYUP if self.mode == Mode::Select && w == 17 => self.repaint(),
            WM_KEYDOWN if self.mode == Mode::Select && (37..=40).contains(&w) => {
                let mut pos = zeroed();
                GetCursorPos(&mut pos);
                SetCursorPos(
                    pos.x + (w == 39) as i32 - (w == 37) as i32,
                    pos.y + (w == 40) as i32 - (w == 38) as i32,
                );
            }
            WM_KEYDOWN
                if self.mode == Mode::Edit
                    && (w == 122 || w == 27 && self.editor.as_ref().unwrap().restore.is_some()) =>
            {
                if l & (1 << 30) == 0 {
                    self.fullscreen()
                }
            }
            WM_KEYDOWN if self.mode == Mode::Edit && w == 46 => {
                self.editor.as_mut().unwrap().remove_selected();
                self.repaint()
            }
            WM_KEYDOWN if self.mode == Mode::Edit && w == 13 => {
                let e = self.editor.as_mut().unwrap();
                if e.drag.is_none() {
                    if let Some(i) = e.selected_text() {
                        e.edit_text(i);
                        self.begin_input()
                    }
                }
            }
            WM_KEYDOWN if self.mode == Mode::Edit && w == 84 && GetKeyState(17) >= 0 => {
                self.act(Act::Tool(TEXT))
            }
            WM_KEYDOWN if self.mode == Mode::Edit && matches!(w, 219 | 221) => {
                self.act(Act::Thickness(if w == 219 { -1 } else { 1 }))
            }
            WM_KEYDOWN => {
                if w == 27 {
                    if l & (1 << 30) == 0 {
                        self.close()
                    }
                } else if self.mode == Mode::Edit && GetKeyState(17) < 0 {
                    match w {
                        90 => self.act(Act::Undo),
                        89 => self.act(Act::Redo),
                        67 => self.act(Act::Done),
                        83 => self.act(Act::Export),
                        48 | 96 => self.act(Act::Zoom(0)),
                        187 | 107 => self.act(Act::Zoom(1)),
                        189 | 109 => self.act(Act::Zoom(-1)),
                        _ => {}
                    }
                } else if self.mode == Mode::History {
                    match w {
                        37 => self.act(Act::Prev),
                        39 => self.act(Act::Next),
                        _ => {}
                    }
                }
            }
            _ => return None,
        }
        Some(0)
    }
}
thread_local! {static APP:RefCell<Option<App>>=const{RefCell::new(None)};}
unsafe extern "system" fn proc_win(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> isize {
    let result = APP.with(|cell| cell.try_borrow_mut().ok()?.as_mut()?.dispatch(m, w, l));
    result.unwrap_or_else(|| DefWindowProcW(h, m, w, l))
}
fn main() {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let class = wide(CLASS);
        let mutex = CreateMutexW(null(), 0, wide("Local\\SnaplyApp83C56A20").as_ptr());
        if !mutex.is_null() && GetLastError() == ERROR_ALREADY_EXISTS {
            let other = FindWindowW(class.as_ptr(), null());
            if !other.is_null() {
                PostMessageW(other, OPEN, 0, 0);
            }
            return;
        }
        let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc_win),
            lpszClassName: class.as_ptr(),
            hInstance: inst,
            hIcon: LoadIconW(inst, 1 as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            ..zeroed()
        };
        RegisterClassW(&wc);
        let win = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            class.as_ptr(),
            wide("Snaply").as_ptr(),
            WS_POPUP | WS_CLIPCHILDREN,
            0,
            0,
            840,
            580,
            null_mut(),
            null_mut(),
            inst,
            null(),
        );
        if win.is_null() {
            return;
        }
        let app = App::new(win);
        if !app.tray(NIM_ADD) {
            SetTimer(win, 2, 3000, None);
        }
        if !keys::listen(win) {
            app.alert("Горячие клавиши недоступны. Используйте меню в трее.")
        }
        APP.with(|a| *a.borrow_mut() = Some(app));
        if !std::env::args().any(|s| s == "--background") {
            PostMessageW(win, OPEN, 0, 0);
        }
        let mut msg = zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_KEYDOWN
                && msg.hwnd != win
                && APP.with(|a| {
                    a.borrow_mut()
                        .as_mut()
                        .is_some_and(|app| app.edit_keys(&msg))
                })
            {
                continue;
            }
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        DestroyWindow(win);
    }
}
#[cfg(test)]
mod tests;
