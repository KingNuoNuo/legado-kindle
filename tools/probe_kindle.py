import socket, sys
host = "10.0.0.147"
port = 2222
try:
    s = socket.create_connection((host, port), timeout=6)
    s.settimeout(3)
    try:
        banner = s.recv(256)
        print("BANNER:", banner.decode("utf-8", "replace").strip())
    except Exception as e:
        print("NO_BANNER:", e)
    s.close()
except Exception as e:
    print("CONNECT_FAIL:", repr(e))
    sys.exit(1)
try:
    import paramiko
except Exception as e:
    print("NO_PARAMIKO:", e)
    sys.exit(2)
c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
try:
    c.connect(host, port=port, username="root", timeout=8, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=True)
    print("AUTH_OK_KEY")
    stdin, stdout, stderr = c.exec_command("id; uname -a; cat /etc/kindle-version 2>/dev/null", timeout=10)
    print(stdout.read().decode("utf-8", "replace"))
    print(stderr.read().decode("utf-8", "replace"))
    c.close()
except Exception as e:
    print("AUTH_FAIL_KEY:", type(e).__name__, str(e)[:240])
