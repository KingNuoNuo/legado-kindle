python3 - <<'PY'
import socket, concurrent.futures
host="10.0.0.238"
def check(p):
    s=socket.socket(); s.settimeout(0.4)
    try:
        if s.connect_ex((host,p))==0:
            try:
                s.settimeout(0.3)
                b=s.recv(64)
            except Exception:
                b=b''
            return (p,b)
    except Exception:
        pass
    finally:
        s.close()
    return None
openp=[]
with concurrent.futures.ThreadPoolExecutor(max_workers=400) as ex:
    for r in ex.map(check, range(1,65536), chunksize=128):
        if r:
            openp.append(r)
for p,b in sorted(openp):
    print(p, b[:50])
print("count", len(openp))
PY