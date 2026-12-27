use super::*;
#[test]
fn shortcuts() {
    assert_eq!(keys::name(keys::DEFAULT[1]), "Win + Shift + S");
    assert_eq!(keys::name(keys::DEFAULT[0]), "Print Screen");
    assert!(!keys::valid(65));
    assert!(!keys::valid(0x441));
    assert!(keys::DEFAULT.into_iter().all(keys::valid));
    assert!(own(&stamp()));
    assert!(!own("photo.png"));
}
#[test]
fn rectangle_and_editor() {
    unsafe {
        let b = Surface::new(500, 400);
        fill(b.dc, R(0, 0, 500, 400), 0x2468ab);
        let mut s = Selection::new(b, (0, 0), MINT, false);
        s.start = Some((220, 230));
        s.update((20, 30), false);
        s.update((30, 40), true);
        let r = R::between(s.start.unwrap(), s.end);
        assert_eq!(r, R(30, 40, 200, 200));
        let mut e = Editor::new(s.base.crop(r));
        let a = e.area();
        e.tool = 4;
        e.start((a.0, a.1));
        e.update((a.0 + a.2 / 2, a.1 + a.3 / 2));
        e.finish();
        assert_eq!(e.canvas.w, 100);
        e.undo();
        assert_eq!(e.canvas.w, 200);
        e.redo();
        assert_eq!(e.canvas.h, 100);
        assert_eq!(&e.canvas.bytes()[0..3], &[171, 104, 36]);
    }
}
#[test]
fn previews_and_persistence() {
    unsafe {
        let mut app = App::new(null_mut());
        app.run = true;
        let mut b = Surface::new(840, 580);
        app.mode = Mode::Settings;
        let mut hi = Surface::new(1680, 1160);
        app.render_panel(&hi);
        hi.image().save(Path::new("target/hidpi.png")).unwrap();
        app.draw(b.dc);
        let settings = b.image();
        settings.save(Path::new("target/settings.png")).unwrap();
        app.lib.add(settings);
        app.lib.request(0);
        let n = app.lib.items[0].name.clone();
        app.lib.stop();
        app.ready();
        assert!(app.lib.items[0].pending.is_none());
        assert!(app.lib.items[0].thumb.is_some());
        let restored = Picture::read(&path(&n)).unwrap();
        assert_eq!(restored.w, 840);
        assert_eq!(&restored.pixels[..3], &[25, 22, 20]);
        app.editor = Some(Editor::new(restored.surface()));
        app.mode = Mode::Edit;
        let e = app.editor.as_mut().unwrap();
        assert_eq!(e.tool, 2);
        e.color = 1;
        e.start((650, 246));
        for n in 0..=140 {
            let a = n as f64 / 140. * 6.48;
            e.update((624 + (a.cos() * 26.) as i32, 246 + (a.sin() * 23.) as i32));
        }
        e.finish();
        e.tool = 0;
        e.start((474, 340));
        e.update((568, 285));
        e.finish();
        e.new_text((380, 342));
        e.entry.as_mut().unwrap().text = "Цвет рамки".into();
        e.font_size = 24;
        e.style();
        e.finish_object(true);
        e.selected = None;
        app.draw(b.dc);
        b.image().save(Path::new("target/editor.png")).unwrap();
        app.editor.as_mut().unwrap().resize(1600, 1000);
        let mut full = Surface::new(1600, 1000);
        app.render_panel(&full);
        full.image().save(Path::new("target/full.png")).unwrap();
        app.editor = None;
        app.mode = Mode::History;
        app.draw(b.dc);
        b.image().save(Path::new("target/history.png")).unwrap();
        fs::remove_file(path(&n)).unwrap();
    }
}
#[test]
#[ignore = "measure local capture without retaining any pixels"]
fn measure() {
    unsafe {
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        for _ in 0..4 {
            let t = std::time::Instant::now();
            let mut b = grab().unwrap();
            GdiFlush();
            let cap = t.elapsed();
            let p = b.image();
            let img = t.elapsed();
            drop(p);
            let s = Selection::new(b, (0, 0), MINT, false);
            let dim = t.elapsed() - img;
            println!(
                "{}x{} capture {:?}, copy to RAM {:?}, dim {:?}",
                s.base.w,
                s.base.h,
                cap,
                img - cap,
                dim
            );
        }
    }
}
#[test]
fn masked_png_and_edits() {
    unsafe {
        let b = Surface::new(120, 90);
        fill(b.dc, R(0, 0, 120, 90), 0x2266bb);
        let mut s = Selection::new(b, (0, 0), 0xff0000, true);
        s.start = Some((10, 10));
        for v in [(10, 10), (110, 10), (110, 30), (40, 30), (40, 80), (10, 80)] {
            s.update(v, false);
        }
        let pic = s.selected().unwrap();
        assert!(pic.alpha);
        assert_eq!((pic.w, pic.h), (100, 70));
        let idx = (50 * 100 + 80) * 4;
        assert_eq!(&pic.pixels[idx..idx + 4], &[0, 0, 0, 0]);
        assert_eq!(&pic.pixels[500..504], &[187, 102, 34, 255]);
        let file = Path::new("target/masked.png");
        pic.save(file).unwrap();
        let restored = Picture::read(file).unwrap();
        assert!(restored.pixels == pic.pixels);
        let mut e = Editor::new(restored.surface());
        e.tool = 3;
        e.start((200, 110));
        e.update((660, 470));
        e.finish();
        assert_eq!(&e.canvas.image().pixels[idx..idx + 4], &[0, 0, 0, 0]);
        e.undo();
        assert!(e.canvas.image().pixels == pic.pixels);
        let mut crop = e.canvas.crop(R(50, 15, 40, 40));
        assert_eq!(&crop.image().pixels[4000..4004], &[0, 0, 0, 0]);
    }
}
#[test]
fn zoom_draw_pan_crop() {
    unsafe {
        let b = Surface::new(1584, 832);
        fill(b.dc, R(0, 0, b.w, b.h), 0x224466);
        let mut e = Editor::new(b);
        let p = (248, 170);
        let original = e.point(p);
        e.zoom_at(p, 6.);
        assert_eq!(e.zoom, 4.);
        assert_eq!(e.point(p), original);
        e.pan = Some((p, WM_LBUTTONUP));
        e.pan_to((p.0 - 60, p.1 - 20));
        e.pan = None;
        assert_eq!(e.point(p), (original.0 + 30, original.1 + 10));
        e.tool = 3;
        e.start(p);
        e.update((p.0 + 60, p.1 + 30));
        e.finish();
        let i = ((original.1 + 11) * 1584 + original.0 + 31) as usize * 4;
        assert_eq!(&e.canvas.bytes()[i..i + 3], &[16, 16, 16]);
        e.undo();
        assert_eq!(e.zoom, 4.);
        assert_eq!(&e.canvas.bytes()[i..i + 3], &[102, 68, 34]);
        e.redo();
        e.tool = 4;
        e.start(p);
        e.update((p.0 + 60, p.1 + 30));
        e.finish();
        assert_eq!((e.canvas.w, e.canvas.h), (30, 15));
        assert_eq!(e.zoom, 1.);
        e.undo();
        e.zoom_at(CENTER, 100.);
        assert_eq!(e.zoom, 16.);
        e.zoom_at(CENTER, 0.);
        assert_eq!(e.area(), VIEW);
    }
}
#[test]
fn captures_keep_draft() {
    unsafe {
        let hwnd = CreateWindowExW(
            0,
            wide("STATIC").as_ptr(),
            null(),
            0,
            0,
            0,
            840,
            580,
            HWND_MESSAGE,
            null_mut(),
            GetModuleHandleW(null()),
            null(),
        );
        assert!(!hwnd.is_null());
        let mut app = App::new(hwnd);
        app.act(Act::Frame(0x4499dd));
        assert_eq!(read_frame(), 0x4499dd);
        let mut e = Editor::new(Surface::new(544, 288));
        e.zoom_at(CENTER, 3.);
        e.start((120, 100));
        e.update((230, 260));
        e.finish();
        let original = e.canvas.image();
        app.editor = Some(e);
        app.mode = Mode::Edit;
        for (id, save) in [(0, true), (1, true), (4, true), (1, false), (4, false)] {
            let n = app.lib.items.len();
            app.hot(id, 0);
            if id != 0 {
                assert!(app.mode == Mode::Select);
                if save {
                    app.pointer(WM_LBUTTONDOWN, 10 | (10 << 16));
                    app.pointer(WM_MOUSEMOVE, 120 | (10 << 16));
                    app.pointer(WM_MOUSEMOVE, 120 | (100 << 16));
                    app.pointer(WM_LBUTTONUP, 40 | (100 << 16));
                } else {
                    app.close();
                }
            }
            assert_eq!(app.lib.items.len(), n + save as usize);
            assert!(app.mode == Mode::Edit);
            let e = app.editor.as_mut().unwrap();
            assert_eq!(e.zoom, 2.);
            assert!(e.dirty());
            assert!(e.canvas.image().pixels == original.pixels);
        }
        app.editor.as_mut().unwrap().undo();
        assert!(!app.editor.as_ref().unwrap().dirty());
        app.lib.stop();
        DestroyWindow(hwnd);
        assert_eq!(fs::read_dir(folder()).unwrap().count(), 3);
    }
}
#[test]
fn width_and_resize_are_independent_of_zoom() {
    unsafe {
        let b = Surface::new(792, 416);
        fill(b.dc, R(0, 0, 792, 416), 0xffffff);
        let mut e = Editor::new(b);
        assert_eq!(e.tool, 2);
        e.change_width(-10);
        e.zoom_at(CENTER, 6.);
        assert_eq!(e.widths, [3, 3, 1]);
        let center = e.point(CENTER);
        e.resize(1600, 1000);
        assert_eq!(e.point(e.center()), center);
        let c = e.center();
        e.start((c.0 - 100, c.1));
        e.update((c.0 + 100, c.1));
        e.finish();
        let count = |e: &mut Editor| {
            e.canvas
                .bytes()
                .chunks_exact(792 * 4)
                .filter(|r| r[396 * 4] != 255)
                .count()
        };
        assert_eq!(count(&mut e), 1);
        e.tool = 0;
        e.change_width(4);
        e.tool = 2;
        e.change_width(7);
        e.undo();
        assert_eq!(count(&mut e), 0);
        e.redo();
        assert_eq!(count(&mut e), 1);
        e.resize(840, 580);
        assert_eq!(e.point(CENTER), center);
        e.zoom_at(CENTER, 0.);
        e.start((320, 286));
        e.update((520, 286));
        e.finish();
        assert_eq!(count(&mut e), 8);
        assert_eq!(e.widths, [7, 3, 8]);
        e.change_width(100);
        assert_eq!(e.widths[2], 32);
    }
}
#[test]
fn edit_move_text_and_arrow_with_undo() {
    unsafe {
        let b = Surface::new(792, 416);
        fill(b.dc, R(0, 0, 792, 416), 0x212324);
        let mut e = Editor::new(b);
        e.tool = 0;
        e.start((200, 160));
        e.update((350, 160));
        e.finish();
        let original = e.canvas.image();
        let a = e.object_at((250, 160)).unwrap();
        assert_eq!(e.object_at((250, 220)), None);
        e.begin_drag(a, (250, 160));
        e.drag_to((250, 200));
        e.finish_object(true);
        assert!(e.object_at((250, 160)).is_none());
        assert_eq!(e.object_at((250, 200)), Some(a));
        e.undo();
        assert!(e.canvas.image().pixels == original.pixels);
        e.redo();
        e.new_text((210, 250));
        e.entry.as_mut().unwrap().text = "Проверка № 1".into();
        e.font_size = 28;
        e.color = 3;
        e.style();
        e.finish_object(true);
        let i = e.object_at((215, 255)).unwrap();
        let first = e.canvas.image();
        e.edit_text(i);
        e.entry.as_mut().unwrap().text = "Исправлено".into();
        e.finish_object(false);
        assert!(first.pixels == e.canvas.image().pixels);
        e.edit_text(i);
        e.entry.as_mut().unwrap().text = "Новый текст".into();
        e.finish_object(true);
        e.change_width(3);
        e.color = 1;
        e.style();
        let styled = e.canvas.image();
        assert!(first.pixels != styled.pixels);
        assert!(styled
            .pixels
            .chunks_exact(4)
            .any(|p| p[..3] == [0x57, 0xcf, 0xff]));
        e.begin_drag(i, (215, 255));
        e.drag_to((350, 340));
        e.finish_object(true);
        assert_eq!(e.object_at((350, 340)), Some(i));
        assert_eq!(e.object_at((215, 255)), None);
        e.remove_selected();
        assert!(e.object_at((350, 340)).is_none());
        e.undo();
        e.undo();
        assert!(styled.pixels == e.canvas.image().pixels);
        e.redo();
        e.redo();
        assert!(e.object_at((350, 340)).is_none());
        e.undo();
        e.tool = 4;
        e.start((124, 128));
        e.update((720, 440));
        e.finish();
        e.zoom_at(e.center(), 3.);
        let r = e.area();
        let project = |x: i32, y: i32| (r.0 + x * r.2 / e.canvas.w, r.1 + y * r.3 / e.canvas.h);
        let before = project(350 - 124, 340 - 128);
        let after = project(410 - 124, 294 - 128);
        assert_eq!(e.object_at(before), Some(i));
        e.begin_drag(i, before);
        e.drag_to(after);
        e.finish_object(true);
        assert_eq!(e.object_at(after), Some(i));
        e.undo();
        assert_eq!(e.object_at(before), Some(i));
        e.undo();
        assert_eq!(e.canvas.w, 792);
        assert_eq!(e.object_at((350, 340)), Some(i));
    }
}
