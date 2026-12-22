import os, sys, time, paramiko
host = os.environ.get("KINDLE_HOST", "10.0.0.147")
port = int(os.environ.get("KINDLE_PORT", "2222"))
pw = os.environ.get("KINDLE_PASS", "")
arg = sys.argv[1] if len(sys.argv) > 1 else "-"
if arg == "-":
    cmd = sys.stdin.read()
elif os.path.isfile(arg):
    cmd = open(arg, "r", encoding="utf-8").read()
else:
    cmd = arg
c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
last_err = None
for attempt in range(14):
    try:
        c.connect(host, port=port, username="root", password=pw, timeout=5, banner_timeout=8, auth_timeout=8, allow_agent=False, look_for_keys=False)
        last_err = None
        break
    except Exception as e:
        last_err = e
        time.sleep(1)
if last_err is not None:
    raise last_err
stdin, stdout, stderr = c.exec_command(cmd, timeout=300)
out = stdout.read().decode("utf-8", "replace")
err = stderr.read().decode("utf-8", "replace")
code = stdout.channel.recv_exit_status()
sys.stdout.write(out)
if err:
    sys.stderr.write("\n--- STDERR ---\n" + err)
print("\n[exit=%d]" % code)
c.close()
