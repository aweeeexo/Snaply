use super::*;
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Act {
    Close,
    Accept,
    Settings,
    History,

    Key(usize),
    Reset,
    Run,
    Folder,
    Copy(usize),
    Edit(usize),
    Delete(usize),
    Prev,
    Next,
    Tool(usize),
    Color(usize),
    Zoom(i32),
    Fullscreen,
    Thickness(i32),
    Frame(u32),
    Undo,
    Redo,
    Done,
    Export,
    Region,
    Lasso,
}
use Act::*;
impl App {
    unsafe fn hit(&mut self, r: R, id: Act) -> bool {
        self.hits.push((r, id));
        r.contains(self.mouse)
    }
    unsafe fn button(&mut self, d: HDC, r: R, id: Act, s: &str, accent: bool) {
        let hover = self.hit(r, id);
        card(
            d,
            r,
            match (accent, hover) {
                (true, true) => 0xabf9d7,
                (true, false) => MINT,
                (false, true) => HOVER,
                _ => PANEL,
            },
            9,
        );
        label(d, r, s, 15, if accent { INK } else { FG }, true, true);
    }
    unsafe fn link(&mut self, d: HDC, r: R, id: Act, s: &str) {
        let hover = self.hit(r, id);
        if hover {
            card(d, r, HOVER, 7)
        }
        label(d, r, s, 14, if hover { MINT } else { MUTED }, true, true);
    }
    pub unsafe fn draw(&mut self, d: HDC) {
        self.hits.clear();
        let (w, h) = self.layout();
        fill(d, R(0, 0, w, h), BG);
        card(d, R(26, 21, 30, 30), MINT, 9);
        for (x, y, s, t) in [
            (33, 28, 1, 1),
            (48, 28, -1, 1),
            (33, 43, 1, -1),
            (48, 43, -1, -1),
        ] {
            line(d, &[(x + s * 5, y), (x, y), (x, y + t * 5)], INK, 2)
        }
        card(d, R(39, 34, 4, 4), INK, 2);
        label(d, R(66, 13, 100, 44), "Snaply", 22, FG, true, false);
        let close = R(w - 54, 18, 36, 36);
        if self.hit(close, Close) {
            card(d, close, HOVER, 8)
        }
        for a in [-1, 1] {
            line(d, &[(w - 36 + a * 6, 30), (w - 36 - a * 6, 42)], FG, 2)
        }
        fill(d, R(0, 71, w, 1), EDGE);
        if self.mode == Mode::Edit {
            self.draw_editor(d);
            return;
        }
        for (r, id, s, active) in [
            (
                R(176, 17, 100, 38),
                History,
                "История",
                self.mode == Mode::History,
            ),
            (
                R(282, 17, 118, 38),
                Settings,
                "Настройки",
                self.mode == Mode::Settings,
            ),
        ] {
            let h = self.hit(r, id);
            if active {
                fill(d, R(r.0 + 15, 69, r.2 - 30, 3), MINT);
            }
            label(
                d,
                r,
                s,
                16,
                if active {
                    MINT
                } else if h {
                    FG
                } else {
                    MUTED
                },
                true,
                true,
            );
        }
        self.button(d, R(529, 17, 100, 38), Lasso, "Лассо", false);
        self.button(d, R(641, 17, 132, 38), Region, "+  Фрагмент", true);
        if self.mode == Mode::Settings {
            self.settings(d)
        } else {
            self.history(d)
        }
    }
    unsafe fn settings(&mut self, d: HDC) {
        label(
            d,
            R(30, 94, 320, 36),
            "Горячие клавиши",
            22,
            FG,
            true,
            false,
        );
        self.link(d, R(386, 95, 100, 34), Reset, "Сбросить");
        label(
            d,
            R(30, 133, 458, 22),
            if self.record.is_some() {
                "Введите сочетание или нажмите Esc для отмены"
            } else {
                "Нажмите на клавиши справа, чтобы изменить их"
            },
            14,
            MUTED,
            false,
            false,
        );
        for (row, i) in [0, 1, 4, 2, 3].into_iter().enumerate() {
            let y = 167 + row as i32 * 54;
            if row != 0 {
                fill(d, R(30, y, 452, 1), EDGE);
            }
            icon(d, 42, y + 27, row, MUTED);
            label(d, R(66, y, 194, 54), keys::ACTIONS[i], 16, FG, true, false);
            let name = keys::name(self.keys[i]);
            let rec = self.record == Some(i);
            let parts: Vec<_> = name.split(" + ").collect();
            let width = |s: &str| match s {
                "Print Screen" => 105,
                "Shift" => 52,
                "Win" | "Ctrl" => 46,
                "Alt" => 39,
                _ => 36,
            };
            let total = parts.iter().map(|s| width(s) + 6).sum::<i32>() - 6;
            let single = rec || total > 224;
            let mut x = 482 - if single { 224 } else { total };
            let hover = self.hit(R(x - 4, y + 6, 486 - x, 42), Key(i));
            if single {
                let r = R(x, y + 11, 224, 32);
                card(
                    d,
                    r,
                    if rec {
                        MINT
                    } else if hover {
                        HOVER
                    } else {
                        PANEL
                    },
                    7,
                );
                label(
                    d,
                    r,
                    if rec {
                        "Нажмите клавиши…"
                    } else {
                        &name
                    },
                    14,
                    if rec { INK } else { FG },
                    true,
                    true,
                );
            } else {
                for part in parts {
                    let w = width(part);
                    let r = R(x, y + 11, w, 32);
                    card(d, R(x, y + 12, w, 33), if hover { MINT } else { EDGE }, 7);
                    card(d, r, if hover { HOVER } else { PANEL }, 7);
                    label(d, r, part, 14, if hover { MINT } else { FG }, true, true);
                    x += w + 6;
                }
            }
        }
        fill(d, R(510, 103, 1, 327), EDGE);
        label(
            d,
            R(538, 94, 280, 36),
            "Цвет выделения",
            22,
            FG,
            true,
            false,
        );
        label(
            d,
            R(538, 133, 278, 22),
            "Для прямоугольника и лассо",
            14,
            MUTED,
            false,
            false,
        );
        let sample = self.sample.get_or_insert_with(|| landscape());
        sample.draw(d, R(538, 175, 272, 144));
        outline(d, R(591, 200, 166, 94), self.frame);
        for (i, c) in [MINT, 0x68baff, 0xb998ff, 0xff7482, 0xffc457, 0xffffff]
            .into_iter()
            .enumerate()
        {
            let x = 556 + i as i32 * 47;
            let hover = self.hit(R(x - 19, 337, 38, 38), Frame(c));
            swatch(d, x, 356, c, self.frame == c, hover);
        }
        let custom = R(538, 390, 272, 40);
        let hover = self.hit(custom, Frame(u32::MAX));
        card(d, custom, if hover { HOVER } else { PANEL }, 9);
        card(d, R(553, 403, 14, 14), self.frame, 4);
        label(d, R(579, 390, 123, 40), "Свой цвет…", 15, FG, true, false);
        label(
            d,
            R(709, 390, 96, 40),
            &format!("#{:06X}", self.frame),
            14,
            MUTED,
            false,
            true,
        );
        fill(d, R(30, 455, 780, 1), EDGE);
        let hover = self.hit(R(30, 467, 780, 48), Run);
        label(
            d,
            R(30, 467, 600, 48),
            "Запускать при входе в Windows",
            16,
            if hover { MINT } else { FG },
            true,
            false,
        );
        card(
            d,
            R(762, 478, 48, 26),
            if self.run { MINT } else { 0x535961 },
            13,
        );
        card(
            d,
            R(if self.run { 787 } else { 765 }, 481, 20, 20),
            if self.run { INK } else { FG },
            10,
        );
        label(
            d,
            R(30, 522, 618, 34),
            if self.note.is_empty() {
                "Последние 100 снимков сохраняются на этом компьютере"
            } else {
                &self.note
            },
            14,
            if self.note.is_empty() { MUTED } else { MINT },
            false,
            false,
        );
        self.link(d, R(670, 522, 148, 34), Folder, "Открыть папку  ↗");
    }
    unsafe fn history(&mut self, d: HDC) {
        if self.lib.items.is_empty() {
            label(
                d,
                R(0, 218, 840, 54),
                "Здесь появятся снимки",
                28,
                FG,
                true,
                true,
            );
            label(
                d,
                R(0, 278, 840, 32),
                &format!(
                    "{}  —  весь экран      ·      {}  —  область",
                    keys::name(self.keys[0]),
                    keys::name(self.keys[1])
                ),
                17,
                MUTED,
                false,
                true,
            );
            label(
                d,
                R(0, 324, 840, 28),
                &format!("{}  —  лассо", keys::name(self.keys[4])),
                16,
                MUTED,
                false,
                true,
            );
        } else {
            for page_i in 0..6 {
                let i = self.page * 6 + page_i;
                if i >= self.lib.items.len() {
                    break;
                }
                let x = 24 + (page_i % 3) as i32 * 268;
                let y = 90 + (page_i / 3) as i32 * 216;
                card(d, R(x, y, 256, 204), PANEL, 12);
                let preview = R(x + 8, y + 8, 240, 143);
                let hover = self.hit(preview, Copy(i));
                fill(d, preview, 0x101215);
                self.lib.request(i);
                let item = &self.lib.items[i];
                let n = &item.name;
                if let Some(b) = &item.thumb {
                    b.draw(d, preview.fit(b.w, b.h))
                } else {
                    label(
                        d,
                        preview,
                        if item.requested { "···" } else { "PNG" },
                        20,
                        MUTED,
                        false,
                        true,
                    )
                }
                if hover {
                    border(d, preview, MINT, 2);
                    let r = R(x + 61, y + 62, 134, 34);
                    card(d, r, BG, 10);
                    label(d, r, "Копировать", 15, MINT, true, true)
                }
                label(
                    d,
                    R(x + 14, y + 157, 108, 38),
                    &format!("{}.{}   {}:{}", &n[8..10], &n[5..7], &n[11..13], &n[14..16]),
                    14,
                    FG,
                    true,
                    false,
                );
                self.link(d, R(x + 118, y + 159, 92, 34), Edit(i), "Изменить");
                self.link(d, R(x + 214, y + 159, 34, 34), Delete(i), "×");
            }
            let pages = self.lib.items.len().div_ceil(6);
            if self.page > 0 {
                self.button(d, R(620, 530, 43, 32), Prev, "←", false)
            }
            label(
                d,
                R(663, 530, 110, 32),
                &format!("{}  /  {}", self.page + 1, pages),
                15,
                MUTED,
                true,
                true,
            );
            if self.page + 1 < pages {
                self.button(d, R(773, 530, 43, 32), Next, "→", false)
            }
        }
        label(
            d,
            R(26, 526, 450, 40),
            if self.note.is_empty() {
                "Клик по снимку копирует его в буфер"
            } else {
                &self.note
            },
            15,
            if self.note.is_empty() { MUTED } else { MINT },
            false,
            false,
        );
        self.link(d, R(466, 529, 135, 34), Folder, "Папка  ↗");
    }
    unsafe fn draw_editor(&mut self, d: HDC) {
        let (w, h) = self.layout();
        let e = self.editor.as_ref().unwrap();
        let (zoom, full, tool, color) = (e.zoom, e.restore.is_some(), e.tool, e.color);
        let width = if tool == TEXT {
            Some(e.font_size)
        } else {
            e.widths.get(tool).copied()
        };
        let expanded = w >= 1000;
        self.link(d, R(145, 18, 72, 36), Undo, "Отмена");
        self.link(d, R(218, 18, 72, 36), Redo, "Повтор");
        let mid = if expanded { w / 2 - 30 } else { 372 };
        self.button(d, R(mid - 69, 18, 34, 36), Zoom(-1), "−", false);
        self.link(
            d,
            R(mid - 34, 18, 68, 36),
            Zoom(0),
            &if zoom == 1. {
                "Вписать".into()
            } else {
                format!("{:.1}×", zoom)
            },
        );
        self.button(d, R(mid + 35, 18, 34, 36), Zoom(1), "+", false);
        self.button(d, R(w - 384, 17, 116, 38), Export, "Сохранить…", false);
        self.button(d, R(w - 259, 17, 151, 38), Done, "Копировать", true);
        let expand = R(w - 96, 18, 36, 36);
        let hover = self.hit(expand, Fullscreen);
        if hover {
            card(d, expand, HOVER, 8);
        }
        let c = if hover { MINT } else { FG };
        for i in [-1, 1] {
            for j in [-1, 1] {
                let (a, b) = if full { (3, 8) } else { (8, 3) };
                let (x, y) = (w - 78, 36);
                line(
                    d,
                    &[
                        (x + i * a, y + j * b),
                        (x + i * a, y + j * a),
                        (x + i * b, y + j * a),
                    ],
                    c,
                    2,
                );
            }
        }
        fill(d, R(0, 72, w, h - 150), 0x0b0c0e);
        self.editor.as_ref().unwrap().draw(d);
        let y = h - 40;
        let mut x = 6;
        if self.input.is_some() {
            card(d, R(14, y - 20, 334, 40), PANEL, 8);
            fill(d, R(22, y + 17, 317, 2), MINT);
            self.button(d, R(359, y - 19, 99, 38), Accept, "Готово", true);
            x = 470;
        } else {
            for i in [2, 0, TEXT, 1, 3, 4] {
                let item = [88, 75, 68, 88, 98, 76][i] + if expanded { 17 } else { 0 };
                let r = R(x, y - 19, item, 39);
                let hover = self.hit(r, Tool(i));
                let fg = if i == tool {
                    MINT
                } else if hover {
                    FG
                } else {
                    0xc3cad1
                };
                if i == tool || hover {
                    card(d, r, if i == tool { 0x203b34 } else { HOVER }, 9);
                }
                let pad = if expanded { 6 } else { 0 };
                icon(d, x + 14 + pad, y, 5 + i, fg);
                label(
                    d,
                    R(x + 27 + pad, y - 19, item - 27 - pad, 39),
                    TOOLS[i],
                    if expanded { 15 } else { 14 },
                    fg,
                    true,
                    false,
                );
                x += item + 2;
            }
        }
        let spacing = if expanded { 50 } else { 35 };
        let first = w - 23 - 4 * spacing;
        let center = (first - 25 + x) / 2;
        if let Some(t) = width {
            let show_name = first - x > 340;
            let cx = center + if show_name { 35 } else { 0 };
            if show_name {
                label(
                    d,
                    R(cx - 160, y - 18, 90, 36),
                    if tool == TEXT {
                        "Шрифт"
                    } else {
                        "Толщина"
                    },
                    15,
                    MUTED,
                    true,
                    true,
                );
            }
            for (off, n, s) in [(-66, -1, "−"), (32, 1, "+")] {
                let r = R(cx + off, y - 17, 34, 34);
                if n < 0 && t == (if tool == TEXT { 8 } else { 1 })
                    || n > 0 && t == (if tool == TEXT { 192 } else { 32 })
                {
                    label(d, r, s, 16, MUTED, false, true);
                } else {
                    self.button(d, r, Thickness(n), s, false);
                }
            }
            label(
                d,
                R(cx - 32, y - 17, 64, 34),
                &format!("{t} px"),
                15,
                FG,
                true,
                true,
            );
            self.hits.push((R(cx - 66, y - 17, 132, 34), Thickness(0)));
        }
        fill(d, R(first - 25, y - 14, 1, 29), EDGE);
        for (i, &c) in COLORS.iter().enumerate() {
            let x = first + i as i32 * spacing;
            let hover = self.hit(R(x - 17, y - 19, 35, 38), Color(i));
            swatch(d, x, y, c, color == i, hover);
        }
    }
}
unsafe fn swatch(d: HDC, x: i32, y: i32, c: u32, chosen: bool, hover: bool) {
    if chosen || hover {
        card(
            d,
            R(x - 17, y - 17, 34, 34),
            if chosen { FG } else { MUTED },
            17,
        );
        card(d, R(x - 15, y - 15, 30, 30), BG, 15);
    }
    card(d, R(x - 12, y - 12, 24, 24), c, 12);
    if chosen {
        line(
            d,
            &[(x - 5, y), (x - 1, y + 4), (x + 6, y - 4)],
            contrast(c),
            2,
        );
    }
}
unsafe fn icon(d: HDC, x: i32, y: i32, id: usize, c: u32) {
    let stroke = |pts: &[Pt]| {
        line(
            d,
            &pts.iter().map(|&(a, b)| (x + a, y + b)).collect::<Vec<_>>(),
            c,
            2,
        )
    };
    match id {
        0 => {
            border(d, R(x - 9, y - 7, 18, 13), c, 2);
            stroke(&[(-5, 9), (5, 9)]);
        }
        1 => {
            for i in [-1, 1] {
                for j in [-1, 1] {
                    stroke(&[(i * 3, j * 7), (i * 8, j * 7), (i * 8, j * 2)]);
                }
            }
        }
        2 => {
            let mut p = vec![];
            for i in 0..=32 {
                let a = i as f64 * std::f64::consts::TAU / 32.;
                p.push((
                    (a.cos() * 9.).round() as i32,
                    (a.sin() * 6.).round() as i32 - 2,
                ));
            }
            stroke(&p);
            stroke(&[(-5, 3), (-7, 6), (-4, 8), (2, 8)]);
        }
        3 | 7 => {
            stroke(&[(-8, 8), (-7, 3), (4, -8), (8, -4), (-3, 7), (-8, 8)]);
            stroke(&[(1, -5), (5, -1)]);
        }
        4 => {
            card(d, R(x - 9, y - 9, 18, 18), c, 9);
            card(d, R(x - 7, y - 7, 14, 14), BG, 7);
            stroke(&[(0, -4), (0, 0), (4, 2)]);
        }
        5 => {
            stroke(&[(-7, 7), (7, -7)]);
            stroke(&[(-1, -7), (7, -7), (7, 1)]);
        }
        10 => {
            stroke(&[(-6, -4), (-6, -7), (6, -7), (6, -4)]);
            stroke(&[(0, -7), (0, 7)]);
            stroke(&[(-3, 7), (3, 7)]);
        }
        6 => border(d, R(x - 8, y - 6, 17, 13), c, 2),
        8 => {
            for i in 0..3 {
                for j in 0..3 {
                    if (i + j) % 2 == 0 {
                        fill(d, R(x - 7 + i * 5, y - 7 + j * 5, 5, 5), c)
                    }
                }
            }
            border(d, R(x - 8, y - 8, 17, 17), c, 1);
        }
        _ => {
            stroke(&[(-5, -9), (-5, 5), (9, 5)]);
            stroke(&[(-9, -5), (5, -5), (5, 9)]);
        }
    }
}
// The preview uses a small procedural scene instead of the user's screen.
unsafe fn landscape() -> Surface {
    let mut b = Surface::new(544, 288);
    for (i, p) in b.bytes().chunks_exact_mut(4).enumerate() {
        let x = (i % 544) as f64 / 2.;
        let y = (i / 544) as f64 / 2.;
        let t = (y / 108.).min(1.);
        let mut c = [
            (50. + 201. * t) as u8,
            (55. + 104. * t) as u8,
            (116. + 34. * t) as u8,
        ];
        if (x - 167.).powi(2) + (y - 58.).powi(2) < 19. * 19. {
            c = [255, 225, 172];
        }
        let ridge = |u: f64| (u * 0.055).sin() * 7. + (u * 0.15).sin() * 2. + (u * 0.8).cos() * 0.5;
        if y > 76. + ridge(x) - 15. * (x * 0.026).sin() {
            c = [119, 104, 161]
        }
        if y > 83. + ridge(x + 23.) + 18. * (x * 0.031 - 3.).sin() {
            c = [74, 73, 125]
        }
        if y > 89. + ridge(x + 54.) + 21. * (x * 0.023 - 1.6).sin() {
            c = [43, 48, 91]
        }
        if y > 112. + ridge(x + 155.) + 15. * (x * 0.027 + 0.4).sin() {
            c = [22, 29, 60]
        }
        if !(53.0..219.).contains(&x) || !(25.0..119.).contains(&y) {
            for k in &mut c {
                *k = (*k as u16 * 3 / 5) as u8;
            }
        }
        p.copy_from_slice(&[c[2], c[1], c[0], 255]);
    }
    b
}
