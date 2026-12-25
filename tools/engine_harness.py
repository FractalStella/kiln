import subprocess, sys, time, struct, zlib, os, select, json, traceback
BIN=os.environ.get("KILN_GODOT") or sys.exit("set KILN_GODOT to the engine binary (tools/build_engine_linux.sh builds it)"); S=os.environ.get("KILN_HARNESS_DIR") or os.path.dirname(os.path.abspath(__file__)); HOST_GD=os.path.abspath(os.environ.get("KILN_HOST_GD", "godot/host/kiln_host.gd"))
p = subprocess.Popen([BIN,"--path",S+"/project","--script",HOST_GD,"--display-driver","kiln","--rendering-driver","vulkan","--kiln-shm",S+"/shm.bin"],stdin=subprocess.PIPE,stdout=subprocess.PIPE,stderr=subprocess.STDOUT)
os.set_blocking(p.stdout.fileno(), False)
buf=b""; log=[]; replies=[]; checked=0; failed=[]
def pump(t, want=None):
    global buf
    end=time.time()+t
    while time.time()<end:
        r,_,_=select.select([p.stdout],[],[],0.05)
        if r:
            d=os.read(p.stdout.fileno(),1<<20)
            if not d: return
            buf+=d
        while True:
            i=buf.find(b"\n")
            if i<0: break
            if buf.startswith(b"\x01KILN R "):
                n=int(buf[8:i].split()[0]); 
                if len(buf)-i-1<n: break
                replies.append(buf[i+1:i+1+n].decode()); buf=buf[i+1+n:]
                if want is not None and len(replies)>=want: return
            else:
                log.append(buf[:i].decode(errors="replace")); buf=buf[i+1:]
def call(m, args=None):
    pl=(m+"\n"+(json.dumps(args) if args is not None else "")).encode(); n0=len(replies)
    p.stdin.write(b"api %d\n"%len(pl)+pl); p.stdin.flush(); pump(10, n0+1)
    r=replies[-1] if len(replies)>n0 else "NO REPLY"
    try: return json.loads(r)
    except Exception: return r
def check(name, good):
    # A failed check makes the harness, and so the script, end with an error.
    global checked; checked+=1; print("CHECK", name, "PASS" if good else "FAIL")
    if not good: failed.append(name)
def png(path):
    f=open(S+"/shm.bin","rb"); h=f.read(16); mg,w,hh,seq=struct.unpack("<IIII",h); px=f.read(w*hh*4)
    rows=b"".join(b"\x00"+px[y*w*4:(y+1)*w*4] for y in range(hh))
    def ch(t,d): c=struct.pack(">I",len(d))+t+d; return c+struct.pack(">I",zlib.crc32(t+d)&0xffffffff)
    open(path,"wb").write(b"\x89PNG\r\n\x1a\n"+ch(b"IHDR",struct.pack(">IIBBBBB",w,hh,8,6,0,0,0))+ch(b"IDAT",zlib.compress(rows))+ch(b"IEND",b"")); return w,hh
pump(20, None)
try: exec(open(sys.argv[1]).read())
except Exception:
    # On LOG lines, which the scripts' filters let through.
    for l in traceback.format_exc().splitlines(): print("LOG:", l)
    failed.append("stopped early")
for l in log:
    if "ERROR" in l or "SCRIPT" in l or "Parse" in l: print("LOG:", l[:200])
try: p.stdin.write(b"quit\n"); p.stdin.flush()
except Exception: pass
time.sleep(1); p.kill()
if checked or failed: print("RESULT", "FAILED: " + ", ".join(failed) if failed else "OK")
sys.exit(1 if failed else 0)
