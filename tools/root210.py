import os, sys, time, base64, textwrap, re, paramiko

host = os.environ.get("TARGET_HOST", "10.0.0.210")
user = os.environ.get("TARGET_USER", "jinyu")
pw = os.environ["TARGET_PASS"]
rootpw = os.environ["ROOT_PASS"]
script_path = sys.argv[1]
timeout = int(sys.argv[2]) if len(sys.argv) > 2 else 900
with open(script_path, "r", encoding="utf-8") as f:
    b64 = base64.b64encode(f.read().encode("utf-8")).decode()

c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, username=user, password=pw, timeout=20, banner_timeout=20, auth_timeout=20)
ch = c.invoke_shell(width=240, height=60)
buf = ""
def fill():
    global buf
    while ch.recv_ready():
        buf += ch.recv(65536).decode("utf-8", "replace")
def read_until(token, max_wait):
    global buf
    start = time.time()
    while time.time() - start < max_wait:
        if token in buf:
            idx = buf.index(token)
            out, buf = buf[:idx], buf[idx+len(token):]
            return out, True
        if ch.recv_ready():
            fill()
        elif ch.exit_status_ready():
            return buf, False
        else:
            time.sleep(0.05)
    return buf, False

read_until("$", 10)
ch.send("export LANG=C LC_ALL=C; PS1=''; su -\n")
out, ok = read_until("Password:", 15)
if not ok:
    print("NO_PASSWORD_PROMPT"); print((out+buf)[-2000:]); sys.exit(2)
buf = ""
ch.send(rootpw + "\n")
time.sleep(0.5)
fill()
ch.send("export LANG=C LC_ALL=C; PS1=''; stty -echo 2>/dev/null; echo __ROOT_READY__\n")
out, ok = read_until("__ROOT_READY__", 15)
if not ok:
    print("ROOT_LOGIN_FAILED"); print((out+buf)[-2000:]); sys.exit(3)
buf = ""
wrapped = "\n".join(textwrap.wrap(b64, 4000))
ch.send("echo '" + wrapped + "' | base64 -d > /tmp/.rootcmd.sh && bash /tmp/.rootcmd.sh; echo __DONE__$?; rm -f /tmp/.rootcmd.sh\n")
start = time.time()
marker = None
while time.time() - start < timeout:
    fill()
    m = re.search(r"__DONE__(\d+)", buf)
    if m:
        marker = m.group(0)
        break
    if ch.exit_status_ready():
        break
    time.sleep(0.1)
if marker:
    idx = buf.index(marker)
    out = buf[:idx]
    buf = buf[idx+len(marker):]
    sys.stdout.write(out.replace("\r\n", "\n"))
    print("\n[remote_rc=" + marker.replace("__DONE__", "") + "]")
    c.close()
    sys.exit(0)
else:
    print("TIMEOUT_OR_NO_SENTINEL")
    print(buf[-6000:].replace("\r\n", "\n"))
    c.close()
    sys.exit(4)
