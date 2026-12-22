python3 - <<'PY'
import socket
addr="fe80::fceb:7bff:fe4d:6a13%ens33"
for fam in (socket.AF_INET6,):
    s=socket.socket(fam, socket.SOCK_STREAM); s.settimeout(3)
    try:
        s.connect((addr,22)); print("ipv6 link-local 22 OPEN")
        s.settimeout(1)
        try: print("banner", s.recv(64))
        except Exception as e: print("no banner", e)
    except Exception as e:
        print("ipv6 22 ERR", repr(e))
    finally: s.close()
PY