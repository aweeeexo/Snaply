use super::*;

// Standard Windows EDIT supplies clipboard, caret, selection, IME and keyboard layout support.
pub struct Input {
    pub window: HWND,
    font: HFONT,
}
impl Drop for Input {
    fn drop(&mut self) {
        unsafe {
            DestroyWindow(self.window);
            DeleteObject(self.font);
        }
    }
}
impl App {
    pub unsafe fn begin_input(&mut self) {
        let Some(s) = self.editor.as_ref().and_then(|e| e.entry.as_ref()) else {
            return;
        };
        let (w, h) = self.layout();
        let sx = |n: i32| n * self.size.0 / w;
        let sy = |n: i32| n * self.size.1 / h;
        let child = CreateWindowExW(
            0,
            wide("EDIT").as_ptr(),
            wide(&s.text).as_ptr(),
            WS_CHILD | WS_VISIBLE | ES_AUTOHSCROLL as u32,
            sx(27),
            sy(h - 53),
            sx(308),
            sy(28),
            self.win,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        if child.is_null() {
            self.editor.as_mut().unwrap().finish_object(false);
            self.alert("Не удалось открыть поле ввода.");
            return;
        }
        let font = CreateFontW(
            -sy(18),
            0,
            0,
            0,
            400,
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
        SendMessageW(child, WM_SETFONT, font as usize, 1);
        SendMessageW(child, 0xc5, 512, 0); // EM_SETLIMITTEXT
        SendMessageW(child, 0xb1, 0, -1); // EM_SETSEL
        self.input = Some(Input {
            window: child,
            font,
        });
        SetFocus(child);
        self.hits.clear();
        self.repaint();
    }
    pub unsafe fn read_input(&mut self) {
        if let Some(input) = &self.input {
            let mut buf = [0u16; 513];
            let n = GetWindowTextW(input.window, buf.as_mut_ptr(), 513);
            let e = self.editor.as_mut().unwrap();
            if let Some(s) = &mut e.entry {
                s.text = String::from_utf16_lossy(&buf[..n.max(0) as usize]);
                e.style();
            }
        }
    }
    pub unsafe fn end_input(&mut self, commit: bool) {
        if self.input.is_none() {
            return;
        }
        if commit {
            self.read_input()
        }
        self.input = None;
        self.editor.as_mut().unwrap().finish_object(commit);
        self.hits.clear();
        SetFocus(self.win);
        self.repaint();
    }
    pub unsafe fn edit_keys(&mut self, msg: &MSG) -> bool {
        if msg.message != WM_KEYDOWN || !self.input.as_ref().is_some_and(|i| i.window == msg.hwnd) {
            return false;
        }
        match msg.wParam {
            13 | 27 => self.end_input(msg.wParam == 13),
            65 if GetKeyState(17) < 0 => {
                SendMessageW(msg.hwnd, 0xb1, 0, -1);
            }
            83 if GetKeyState(17) < 0 => self.act(Act::Export),
            122 => self.act(Act::Fullscreen),
            _ => return false,
        }
        true
    }
}
