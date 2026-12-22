import os, sys, stat, paramiko

def ensure_dir(sftp, path):
    parts = path.split('/')
    cur = ''
    for p in parts:
        if not p: cur += '/'; continue
        cur = cur + p if cur.endswith('/') or cur == '' else cur + '/' + p
        if cur in ('', '/'): continue
        try: sftp.stat(cur)
        except IOError:
            sftp.mkdir(cur)

host = os.environ.get("TARGET_HOST", "10.0.0.210")
user = os.environ.get("TARGET_USER", "jinyu")
pw = os.environ["TARGET_PASS"]
local_root, remote_root = sys.argv[1], sys.argv[2]
skip_dirs = {".git", "target", "node_modules"}
c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
c.connect(host, username=user, password=pw, timeout=20)
sftp = c.open_sftp()
ensure_dir(sftp, remote_root)
count = 0
for base, dirs, files in os.walk(local_root):
    dirs[:] = [d for d in dirs if d not in skip_dirs]
    rel = os.path.relpath(base, local_root).replace('\\', '/')
    rdir = remote_root if rel == '.' else remote_root.rstrip('/') + '/' + rel
    ensure_dir(sftp, rdir)
    for fn in files:
        lp = os.path.join(base, fn)
        rp = rdir.rstrip('/') + '/' + fn
        sftp.put(lp, rp)
        count += 1
sftp.close(); c.close()
print("uploaded", count, "files to", remote_root)
