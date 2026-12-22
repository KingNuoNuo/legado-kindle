import paramiko
host = "10.0.0.147"; port = 2222
t = paramiko.Transport((host, port))
t.start_client(timeout=8)
for method in ["none", "password"]:
    try:
        if method == "none":
            t.auth_none("root")
        else:
            t.auth_password("root", "")
        print("AUTH_OK", method)
        ch = t.open_session(); ch.exec_command("id; uname -a; cat /etc/kindle-version 2>/dev/null"); ch.shutdown_write()
        data = b""
        while True:
            b = ch.recv(4096)
            if not b: break
            data += b
        print(data.decode("utf-8", "replace"))
        break
    except Exception as e:
        print("AUTH_FAIL", method, type(e).__name__, str(e)[:200])
        try:
            t.close()
        except Exception: pass
        t = paramiko.Transport((host, port))
        t.start_client(timeout=8)
try: t.close()
except Exception: pass
