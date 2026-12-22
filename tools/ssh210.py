import os, sys, paramiko

host = os.environ.get("TARGET_HOST", "10.0.0.210")
port = int(os.environ.get("TARGET_PORT", "22"))
user = os.environ.get("TARGET_USER", "jinyu")
password = os.environ["TARGET_PASS"]
arg = sys.argv[1] if len(sys.argv) > 1 else "-"
if arg == "-":
    cmd = sys.stdin.read()
elif os.path.isfile(arg):
    with open(arg, "r", encoding="utf-8") as f:
        cmd = f.read()
else:
    cmd = arg

client = paramiko.SSHClient()
client.set_missing_host_key_policy(paramiko.AutoAddPolicy())
client.connect(host, port=port, username=user, password=password, timeout=20, banner_timeout=20, auth_timeout=20)
stdin, stdout, stderr = client.exec_command(cmd, timeout=900, get_pty=False)
out = stdout.read().decode("utf-8", "replace")
err = stderr.read().decode("utf-8", "replace")
code = stdout.channel.recv_exit_status()
sys.stdout.write(out)
if err:
    sys.stderr.write("\n--- STDERR ---\n" + err)
print(f"\n[exit={code}]")
client.close()
