python3 - <<'PY'
import socket
for port in (22, 5900):
    s=socket.socket(); s.settimeout(3)
    try:
        s.connect(("10.0.0.238", port)); print("from210", port, "OPEN")
        if port==22:
            s.settimeout(2)
            try: print("banner", s.recv(64))
            except Exception as e: print("banner_err", e)
    except Exception as e:
        print("from210", port, "ERR", repr(e))
    finally:
        s.close()
PY
ip -4 addr show | grep 'inet ' | head -5