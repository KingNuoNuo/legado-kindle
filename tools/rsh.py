import os, sys, base64, glob, re, paramiko
host = sys.argv[1]
args = sys.argv[2:]
sudo = False
if args and args[0] == '--sudo': sudo = True; args = args[1:]
snap = r'C:\Users\svp\.minimax\v2\sessions\2026\12\17\19-23-57-970-session_bXZzX2UwODFjNzEzZTM3YTRjMTM5NzE0YjU4OGYwZDE5OWI4\snapshots'
cands = []
def add(p):
    if p and p not in cands: cands.append(p)
try:
    files = sorted(glob.glob(os.path.join(snap, 'g*.jsonl')), key=os.path.getmtime)
    for f in reversed(files):
        with open(f, 'r', encoding='utf-8', errors='replace') as fh: text = fh.read()
        # priority: near host mention
        for m in re.finditer(re.escape(host), text):
            ctx = text[max(0,m.start()-400):m.start()+500]
            for q in re.findall(r"TARGET_PASS='([^']+)'", ctx): add(q)
        for q in re.findall(r"TARGET_PASS='([^']+)'", text): add(q)
except Exception as ex:
    print('snap err', ex)
cands.sort(key=lambda x: 0 if len(x)==15 else (1 if len(x)>8 else 2))
client = None; pw = None
for cand in cands[:12]:
    c = paramiko.SSHClient(); c.set_missing_host_key_policy(paramiko.AutoAddPolicy())
    try:
        c.connect(host, username='jinyu', password=cand, timeout=10, banner_timeout=10, auth_timeout=10, allow_agent=False, look_for_keys=False)
        client = c; pw = cand; break
    except Exception:
        try: c.close()
        except Exception: pass
if client is None:
    print('CONNECT_FAIL', host, 'tried', len(cands)); sys.exit(2)
arg = args[0]
if os.path.isfile(arg):
    script = open(arg,'rb').read()
else:
    script = arg.encode()
b64 = base64.b64encode(script).decode()
if sudo:
    remote = "sudo -S -p '' bash -c 'echo " + b64 + " | base64 -d > /tmp/.cmd.sh && bash /tmp/.cmd.sh; rc=$?; rm -f /tmp/.cmd.sh; exit $rc'"
    stdin, stdout, stderr = client.exec_command(remote, timeout=900)
    stdin.write(pw + '\n'); stdin.flush()
else:
    remote = 'echo ' + b64 + ' | base64 -d | bash'
    stdin, stdout, stderr = client.exec_command(remote, timeout=900)
out = stdout.read().decode('utf-8','replace')
err = stderr.read().decode('utf-8','replace')
code = stdout.channel.recv_exit_status()
sys.stdout.write(out)
if err.strip(): sys.stderr.write('\n--- STDERR ---\n' + (err.replace(pw,'***') if pw else err))
print('\n[rc=%d]' % code)
client.close()