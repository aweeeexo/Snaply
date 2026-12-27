"""Exercise the compiled tray app with a temporary history and synthetic window messages."""
import os,ctypes as ct,subprocess,tempfile,time,shutil
from ctypes import wintypes as wt
from pathlib import Path
u=ct.WinDLL("user32",use_last_error=True)
u.SetProcessDPIAware()
u.FindWindowW.restype=wt.HWND
u.FindWindowW.argtypes=[wt.LPCWSTR,wt.LPCWSTR]
u.GetWindowThreadProcessId.argtypes=[wt.HWND,ct.POINTER(wt.DWORD)]
u.PostMessageW.argtypes=[wt.HWND,wt.UINT,wt.WPARAM,wt.LPARAM]
u.IsWindowVisible.argtypes=[wt.HWND]
u.GetClientRect.argtypes=[wt.HWND,ct.POINTER(wt.RECT)]
name="Snaply.Window.83C56A20"
assert not u.FindWindowW(name,None),"Close Snaply before running the smoke test"
with tempfile.TemporaryDirectory(dir="target") as tmp:
    data=Path(tmp).resolve()
    history=data/'Snaply'/'History'
    history.mkdir(parents=True)
    shutil.copy('target/settings.png',history/'2026-01-02_04-05-06-999.png')
    p=subprocess.Popen([str(Path('dist/Snaply.exe').resolve()),'--background'],env=dict(os.environ,LOCALAPPDATA=str(data)))
    try:
        for i in range(50):
            win=u.FindWindowW(name,None)
            if win:break
            time.sleep(.1)
        pid=wt.DWORD()
        assert win and u.GetWindowThreadProcessId(win,ct.byref(pid)) and pid.value==p.pid
        def post(m,w=0,l=0):
            assert u.PostMessageW(win,m,w,l)
            time.sleep(.18)
        assert not u.IsWindowVisible(win)
        post(0x800d)
        assert u.IsWindowVisible(win)
        r=wt.RECT()
        assert u.GetClientRect(win,ct.byref(r))
        print('settings',r.right,r.bottom)
        post(0x201,1, (412*r.right//840) | ((193*r.bottom//580)<<16))
        post(0x800a,5,0x678)
        config=data/'Snaply'/'keys.txt'
        assert config.read_text().split()[0]==str(0x678)
        post(0x201,1,(605*r.right//840) | ((355*r.bottom//580)<<16))
        assert (data/'Snaply'/'frame.txt').read_text()=='68BAFF'
        post(0x10)
        assert not u.IsWindowVisible(win)
        post(0x800a,3)
        assert u.IsWindowVisible(win)
        post(0x800a,2)
        post(0x201,1,(435*r.right//840)|((36*r.bottom//580)<<16))
        def click(x,y):
            post(0x201,1,(x*r.right//840)|((y*r.bottom//580)<<16))
        def dimensions():
            rect=wt.RECT()
            assert u.GetClientRect(win,ct.byref(rect))
            return rect.right,rect.bottom
        def widths():
            return (data/'Snaply'/'widths.txt').read_text().split()
        click(530,540)
        assert widths()==['3','3','1'],widths()
        click(120,540)
        post(0x100,221)
        assert widths()==['4','3','1'],widths()
        u.FindWindowExW.argtypes=[wt.HWND,wt.HWND,wt.LPCWSTR,wt.LPCWSTR]
        u.FindWindowExW.restype=wt.HWND
        def edit_child():
            return u.FindWindowExW(win,None,"EDIT",None)
        def release(x,y):
            post(0x202,0,(x*r.right//840)|((y*r.bottom//580)<<16))
        click(202,540)
        click(302,230)
        edit=edit_child()
        assert edit,"text field missing"
        for c in "Текст":
            assert u.PostMessageW(edit,0x102,ord(c),0)
        time.sleep(.20)
        click(609,540)
        click(782,540)
        assert u.PostMessageW(edit,0x100,13,0)
        time.sleep(.24)
        assert not edit_child()
        click(308,236)
        release(361,296)
        post(0x100,13)
        assert edit_child(),"could not reopen moved text"
        assert u.PostMessageW(edit_child(),0x100,27,0)
        time.sleep(.18)
        assert not edit_child()
        post(0x100,46)
        click(125,540)
        click(310,220)
        release(425,260)
        click(368,240)
        release(368,295)
        post(0x100,46)
        click(762,36)
        big=dimensions()
        assert big[0]>r.right and big[1]>r.bottom,big
        post(0x100,27)
        assert dimensions()==(r.right,r.bottom)
        post(0x100,122)
        assert dimensions()==big
        post(0x100,122)
        assert dimensions()==(r.right,r.bottom)
        for mode in [1,4]:
            post(0x800a,mode)
            time.sleep(.28)
            rect=wt.RECT()
            assert u.GetClientRect(win,ct.byref(rect))
            assert rect.right>r.right and rect.bottom>r.bottom,(rect.right,rect.bottom)
            post(0x100,27)
            assert u.IsWindowVisible(win)
            assert u.GetClientRect(win,ct.byref(rect))
            assert (rect.right,rect.bottom)==(r.right,r.bottom)
        assert u.IsWindowVisible(win)
        post(0x100,27)
        assert u.IsWindowVisible(win)
        post(0x100,27)
        assert not u.IsWindowVisible(win)
        post(0x16,1)
        assert p.wait(3)==0
        print('PASS: text entry, move, edit, delete, background, settings, rebind, frame, history, brush widths, fullscreen button, F11, Esc, zoom, rectangle and lasso cancel, editor, back, hide, exit')
    finally:
        if p.poll() is None:
            p.terminate()
            p.wait()
