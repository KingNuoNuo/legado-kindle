import os, sys, base64, paramiko

host = os.environ.get("TARGET_HOST", "10.0.0.238")
user = os.environ.get("TARGET_USER", "jinyu")
pw = os.environ["TARGET_PASS"]
script_path = sys.argv[1]
timeout = int(sys.argv[2]) if len(sys.argv) > 2 else 900
with open(script_path, "rb") as f:
    b64 = base64.b64encode(f.read()).decode()

c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, username=user, password=pw, timeout=20, banner_timeout=20, auth_timeout=20)
remote = "sudo -S -p '' bash -c 'echo " + b64 + " | base64 -d > /tmp/.sudo_cmd.sh && bash /tmp/.sudo_cmd.sh; rc=$?; rm -f /tmp/.sudo_cmd.sh; exit $rc'"
try:
    stdin, stdout, stderr = c.exec_command(remote, timeout=timeout)
    stdin.write(pw + "\n"); stdin.flush()
    out = stdout.read().decode("utf-8", "replace")
    err = stderr.read().decode("utf-8", "replace")
    code = stdout.channel.recv_exit_status()
    sys.stdout.write(out)
    if err.strip():
        sys.stderr.write("\n--- STDERR ---\n" + err)
    print(f"\n[sudo_rc={code}]")
finally:
    c.close()
