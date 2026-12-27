"""Build the Snaply executable and setup icon, using only Python for Windows."""
import ctypes as ct
from ctypes import wintypes as wt
from pathlib import Path
import struct
import sys
import math
import functools
pack=struct.pack
def pixel(x,y):
    # Rounded mint tile, four viewfinder corners and a center dot.
    x,y=abs(x-16),abs(y-16)
    if math.hypot(max(0,x-6.5),max(0,y-6.5))>9:
        return (0,0,0,0)
    if math.hypot(x,y)<2.6 or (6.6<=max(x,y)<=9.2 and min(x,y)>=2.8):
        return (32,41,13,255)
    return (193,239,131,255)
def dib(n):
    samples=4 if n<=64 else 2
    step=32/n
    data=bytearray()
    for y in range(n-1,-1,-1):
        for x in range(n):
            pixels=[pixel((x+(i+.5)/samples)*step,(y+(j+.5)/samples)*step) for i in range(samples) for j in range(samples)]
            opaque=[p for p in pixels if p[3]]
            data.extend(bytes([*(opaque[0][:3] if opaque else (0,0,0)),round(255*len(opaque)/len(pixels))]))
    return pack('<IiiHHIIIIII',40,n,2*n,1,32,0,len(data),0,0,0,0)+data+bytes(n*((n+31)//32)*4)
sizes=[16,24,32,48,64,128,256]
parts=[dib(n) for n in sizes]
header=pack('<HHH',0,1,len(parts))
entries=[pack('<BBBBHHI',n%256,n%256,0,0,1,32,len(p)) for n,p in zip(sizes,parts)]
ico=header+b''.join(e+pack('<I',6+16*len(parts)+sum(map(len,parts[:i]))) for i,e in enumerate(entries))+b''.join(parts)
Path('snaply.ico').write_bytes(ico)
kernel=ct.WinDLL('kernel32',use_last_error=True)
begin=kernel.BeginUpdateResourceW
begin.argtypes=[wt.LPCWSTR,wt.BOOL]
begin.restype=wt.HANDLE
update=kernel.UpdateResourceW
update.argtypes=[wt.HANDLE,ct.c_void_p,ct.c_void_p,wt.WORD,ct.c_char_p,wt.DWORD]
end=kernel.EndUpdateResourceW
end.argtypes=[wt.HANDLE,wt.BOOL]
h=begin(str(Path(sys.argv[1]).resolve()),False)
if not h: raise ct.WinError(ct.get_last_error())
def add(t,i,data):
    if not update(h,t,i,0,data,len(data)): raise ct.WinError(ct.get_last_error())
for i,p in enumerate(parts):add(3,i+1,p)
add(14,1,header+b''.join(e+pack('<H',i+1) for i,e in enumerate(entries)))
if not end(h,False): raise ct.WinError(ct.get_last_error())
