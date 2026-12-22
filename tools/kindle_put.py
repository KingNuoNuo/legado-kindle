import os, sys, paramiko, stat
host = os.environ.get("KINDLE_HOST", "10.0.0.147")
port = int(os.environ.get("KINDLE_PORT", "2222"))
pw = os.environ.get("KINDLE_PASS", "")
local, remote = sys.argv[1], sys.argv[2]
def ensure_dir(sftp, path):
    parts = [p for p in path.split("/") if p]
    cur = ""
    for p in parts:
        cur += "/" + p
        try: sftp.stat(cur)
        except IOError:
            try: sftp.mkdir(cur)
            except IOError: pass
c = paramiko.SSHClient()
c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, port=port, username="root", password=pw, timeout=15, banner_timeout=15, auth_timeout=15, allow_agent=False, look_for_keys=False)
sftp = c.open_sftp()
if os.path.isdir(local):
    count = 0
    for base, dirs, files in os.walk(local):
        rel = os.path.relpath(base, local).replace("\\", "/")
        rdir = remote if rel == "." else remote.rstrip("/") + "/" + rel
        ensure_dir(sftp, rdir)
        for fn in files:
            sftp.put(os.path.join(base, fn), rdir.rstrip("/") + "/" + fn)
            count += 1
    print("uploaded", count, "files to", remote)
else:
    ensure_dir(sftp, os.path.dirname(remote.rstrip("/")) or "/")
    sftp.put(local, remote)
    print("uploaded", remote, os.path.getsize(local))
sftp.close(); c.close()
