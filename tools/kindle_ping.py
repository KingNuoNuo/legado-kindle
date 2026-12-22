import socket, subprocess, sys
host="10.0.0.147"
try:
    r = subprocess.run(["ping","-n","2","-w","2000",host], capture_output=True, text=True, timeout=10)
    print(r.stdout[-400:])
except Exception as e:
    print("ping err", e)
for port in (2222, 22, 80):
    s = socket.socket(); s.settimeout(2)
    try:
        s.connect((host, port)); print("port", port, "open")
    except Exception as e:
        print("port", port, "closed/timeout", type(e).__name__)
    finally:
        s.close()
