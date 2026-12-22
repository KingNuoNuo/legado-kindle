import socket, concurrent.futures
def chk(ip):
    for port in (2222, 22):
        s = socket.socket(); s.settimeout(0.35)
        try:
            s.connect((ip, port)); s.close(); return (ip, port)
        except Exception:
            pass
        finally:
            s.close()
    return None
ips = ["10.0.0.%d" % i for i in range(1, 255)]
found = []
with concurrent.futures.ThreadPoolExecutor(max_workers=128) as ex:
    for r in ex.map(chk, ips):
        if r: print("OPEN", r); found.append(r)
print("done", found)
