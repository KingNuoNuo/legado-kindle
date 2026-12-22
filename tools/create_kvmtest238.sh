export PATH=/home/jinyu/.local/bin:/usr/local/bin:$PATH
cd /home/jinyu/eink-emulator
date
./eink create pw186 --model kindle-paperwhite-6 --profile production --firmware 5.18.6 2>&1 | tail -6
echo "CREATE_RC=$?"
./eink list 2>&1 | head -6
echo "== machine files =="
ls -lh machines/pw186/ build/images/ | head -12
echo "== dry run =="
./eink run pw186 --dry-run --headless -- -snapshot > /tmp/dry.txt 2>&1
head -c 500 /tmp/dry.txt; echo
python3 - <<'PY'
import shlex, subprocess
line=open('/tmp/dry.txt').read().strip()
cmd=shlex.split(line)
print("has_accel:", "-accel" in cmd, "accel_token:", cmd[cmd.index("-accel")+1] if "-accel" in cmd else None)
def test(label, extra, replace_accel):
    c=list(cmd)
    if replace_accel:
        i=c.index("-accel"); c[i+1]=replace_accel
    c = c[:1] + extra + c[1:]
    try:
        p=subprocess.run(c, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=5)
        out=p.stdout.decode('utf-8','replace')
        print(f"[{label}] exited rc={p.returncode} out={out[-1200:]!r}")
    except subprocess.TimeoutExpired as e:
        out=(e.stdout or b'').decode('utf-8','replace')
        print(f"[{label}] RUNNING_AFTER_5S out={out[-800:]!r}")
test("kvm", ["-accel","kvm"] if False else [], None) if False else None
# direct minimal tests: replace accel tcg with kvm
def run_modified(label, repl, add_cpu_host=False):
    c=list(cmd)
    if "-accel" in c:
        i=c.index("-accel"); c[i+1]=repl
    if add_cpu_host:
        c = c[:1] + ["-cpu","host"] + c[1:]
    try:
        p=subprocess.run(c, stdin=subprocess.DEVNULL, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, timeout=6)
        out=p.stdout.decode('utf-8','replace')
        print(f"[{label}] exited rc={p.returncode} out={out[-1500:]!r}")
    except subprocess.TimeoutExpired as e:
        out=(e.stdout or b'').decode('utf-8','replace')
        print(f"[{label}] RUNNING_AFTER_6S out={out[-1000:]!r}")
run_modified("kvm", "kvm")
run_modified("kvm+cpu_host", "kvm", add_cpu_host=True)
PY