use super::*;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::Arc;
pub fn root() -> PathBuf {
    #[cfg(test)]
    return std::env::current_dir()
        .unwrap()
        .join("target")
        .join(format!(
            "test-session-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
    #[cfg(not(test))]
    PathBuf::from(std::env::var_os("LOCALAPPDATA").unwrap()).join("Snaply")
}
pub fn folder() -> PathBuf {
    root().join("History")
}
pub fn read_widths() -> [i32; 3] {
    // Arrow, rectangle and pen in source pixels.
    let mut widths = [3, 3, 2];
    if let Ok(s) = fs::read_to_string(root().join("widths.txt")) {
        for (v, t) in widths.iter_mut().zip(s.split_whitespace()) {
            if let Ok(n) = t.parse::<i32>() {
                *v = n.clamp(1, 32)
            }
        }
    }
    widths
}
pub fn read_frame() -> u32 {
    fs::read_to_string(root().join("frame.txt"))
        .ok()
        .and_then(|s| u32::from_str_radix(s.trim(), 16).ok())
        .filter(|v| *v <= 0xffffff)
        .unwrap_or(MINT)
}
pub fn read_keys() -> [u32; 5] {
    let Ok(s) = fs::read_to_string(root().join("keys.txt")) else {
        return keys::DEFAULT;
    };
    let mut v = keys::DEFAULT;
    for (i, n) in s.split_whitespace().take(5).enumerate() {
        if let Ok(k) = n.parse() {
            if keys::valid(k) {
                v[i] = k
            }
        }
    }
    if v[..4].contains(&v[4]) {
        v[4] = [0x42c, 0x22c, 0x12c, 0x62c, 0x72c]
            .into_iter()
            .find(|k| !v[..4].contains(k))
            .unwrap();
    }
    if (0..5).any(|i| v[..i].contains(&v[i])) {
        keys::DEFAULT
    } else {
        v
    }
}
pub unsafe fn startup(change: Option<bool>) -> bool {
    let path = wide(r"Software\Microsoft\Windows\CurrentVersion\Run");
    let name = wide("Snaply");
    let mut key = null_mut();
    if RegOpenKeyExW(
        HKEY_CURRENT_USER,
        path.as_ptr(),
        0,
        KEY_QUERY_VALUE | if change.is_some() { KEY_SET_VALUE } else { 0 },
        &mut key,
    ) != 0
    {
        return false;
    }
    match change {
        Some(true) => {
            let value = wide(&format!(
                "\"{}\" --background",
                std::env::current_exe().unwrap().display()
            ));
            RegSetValueExW(
                key,
                name.as_ptr(),
                0,
                REG_SZ,
                value.as_ptr().cast(),
                (value.len() * 2) as _,
            );
        }
        Some(false) => {
            RegDeleteValueW(key, name.as_ptr());
        }
        None => {}
    }
    let on = RegQueryValueExW(
        key,
        name.as_ptr(),
        null_mut(),
        null_mut(),
        null_mut(),
        null_mut(),
    ) == 0;
    RegCloseKey(key);
    on
}
pub fn stamp() -> String {
    unsafe {
        let mut t = zeroed();
        GetLocalTime(&mut t);
        format!(
            "{:04}-{:02}-{:02}_{:02}-{:02}-{:02}-{:03}",
            t.wYear, t.wMonth, t.wDay, t.wHour, t.wMinute, t.wSecond, t.wMilliseconds
        )
    }
}
pub fn own(n: &str) -> bool {
    n.len() == 23
        && n.bytes().enumerate().all(|(i, b)| match i {
            4 | 7 | 13 | 16 | 19 => b == b'-',
            10 => b == b'_',
            _ => b.is_ascii_digit(),
        })
}
pub fn path(n: &str) -> PathBuf {
    folder().join(format!("{n}.png"))
}
enum Job {
    Save(String, Arc<Picture>),
    Thumb(String),
    Remove(String),
    End,
}
pub enum Reply {
    Saved(String, bool),
    Thumb(String, Option<Picture>),
    Failed,
}
pub struct Entry {
    pub name: String,
    pub thumb: Option<Surface>,
    pub pending: Option<Arc<Picture>>,
    pub requested: bool,
}
impl Entry {
    pub fn read(&self) -> Option<Arc<Picture>> {
        self.pending
            .clone()
            .or_else(|| Picture::read(&path(&self.name)).map(Arc::new))
    }
}
pub struct Library {
    pub items: Vec<Entry>,
    tx: Sender<Job>,
    pub rx: Receiver<Reply>,
    worker: Option<std::thread::JoinHandle<()>>,
}
impl Library {
    pub fn open(hwnd: HWND) -> Self {
        let _ = fs::create_dir_all(folder());
        let mut items = vec![];
        if let Ok(dir) = fs::read_dir(folder()) {
            for p in dir.flatten() {
                let p = p.path();
                if p.extension().is_some_and(|s| s == "png") {
                    if let Some(n) = p.file_stem().and_then(|s| s.to_str()).filter(|n| own(n)) {
                        items.push(Entry {
                            name: n.into(),
                            thumb: None,
                            pending: None,
                            requested: false,
                        })
                    }
                }
            }
        }
        items.sort_by(|a, b| b.name.cmp(&a.name));
        let (tx, jobs) = channel();
        let (reply, rx) = channel();
        let handle = hwnd as usize;
        let directory = folder();
        let worker = std::thread::spawn(move || {
            let path = |n: &str| directory.join(format!("{n}.png"));
            while let Ok(job) = jobs.recv() {
                let r = match job {
                    Job::Save(n, p) => {
                        let tmp = path(&n).with_extension("partial");
                        let ok = p
                            .save(&tmp)
                            .and_then(|_| fs::rename(&tmp, path(&n)))
                            .is_ok();
                        if !ok {
                            let _ = fs::remove_file(tmp);
                        }
                        Reply::Saved(n, ok)
                    }
                    Job::Thumb(n) => {
                        let t = Picture::read(&path(&n)).map(|p| unsafe {
                            let r = R(0, 0, 320, 170).fit(p.w, p.h);
                            let mut b = Surface::new(r.2, r.3);
                            p.surface().draw(b.dc, R(0, 0, r.2, r.3));
                            b.image()
                        });
                        Reply::Thumb(n, t)
                    }
                    Job::Remove(n) => {
                        if fs::remove_file(path(&n)).is_ok() || !path(&n).exists() {
                            continue;
                        }
                        Reply::Failed
                    }
                    Job::End => break,
                };
                let _ = reply.send(r);
                unsafe {
                    PostMessageW(handle as HWND, READY, 0, 0);
                }
            }
        });
        Self {
            items,
            tx,
            rx,
            worker: Some(worker),
        }
    }
    pub fn request(&mut self, i: usize) {
        let e = &mut self.items[i];
        if !e.requested {
            e.requested = true;
            let _ = self.tx.send(Job::Thumb(e.name.clone()));
        }
    }
    pub fn add(&mut self, p: Picture) {
        let mut n = stamp();
        while self.items.iter().any(|e| e.name == n) || path(&n).exists() {
            std::thread::sleep(std::time::Duration::from_millis(1));
            n = stamp();
        }
        let p = Arc::new(p);
        self.items.insert(
            0,
            Entry {
                name: n.clone(),
                pending: Some(p.clone()),
                thumb: None,
                requested: false,
            },
        );
        let _ = self.tx.send(Job::Save(n, p));
    }
    pub fn remove(&mut self, i: usize) {
        let _ = self.tx.send(Job::Remove(self.items.remove(i).name));
    }
    pub fn stop(&mut self) {
        let _ = self.tx.send(Job::End);
        if let Some(t) = self.worker.take() {
            let _ = t.join();
        }
    }
}
