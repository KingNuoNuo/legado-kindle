export PATH=$HOME/.cargo/bin:$PATH
echo "== test mirror =="
curl -4 -s --max-time 10 -o /dev/null -w "rsproxy=%{http_code} %{time_total}s\n" https://rsproxy.cn/index/config.json || true
curl -4 -s --max-time 10 -o /dev/null -w "ustc=%{http_code} %{time_total}s\n" https://mirrors.ustc.edu.cn/crates.io-index/config.json || true
python3 - <<'PY'
import os, glob, signal
def anc():
    s=set(); p=os.getpid()
    while p>1:
        s.add(p)
        try: p=int(open(f'/proc/{p}/stat').read().split()[3])
        except Exception: break
    return s
prot=anc()
for f in glob.glob('/proc/[0-9]*/cmdline'):
    try:
        pid=int(f.split('/')[2])
        if pid in prot: continue
        args=[x.decode(errors='ignore') for x in open(f,'rb').read().split(b'\0') if x]
    except Exception: continue
    j=' '.join(args)
    if ('/cargo' in j or 'rustc' in j) and 'build' in j:
        try: os.kill(pid, signal.SIGTERM); print('killed', pid, j[:80])
        except Exception as e: print('err', e)
PY
sleep 1
cat > /home/jinyu/.cargo/config.toml <<'EOF'
[target.armv7-unknown-linux-gnueabihf]
linker = "arm-linux-gnueabihf-gcc"

[source.crates-io]
replace-with = "rsproxy-sparse"

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"
EOF
cd /home/jinyu/rusttest
cat > Cargo.toml <<'EOF'
[package]
name = "rusttest"
version = "0.1.0"
edition = "2021"

[dependencies]
serde = { version = "1", features = ["derive"] }
serde_json = "1"
regex = "1"
quick-xml = "0.36"
zip = { version = "0.6", default-features = false, features = ["deflate"] }
encoding_rs = "0.8"
percent-encoding = "2"
fontdue = "0.9"
libc = "0.2"
EOF
rm -rf target
timeout 240 cargo build --release --target armv7-unknown-linux-gnueabihf > /tmp/rusttest-build2.log 2>&1
rc=$?; echo "build_rc=$rc"; tail -12 /tmp/rusttest-build2.log
ls -lh target/armv7-unknown-linux-gnueabihf/release/rusttest 2>/dev/null; file target/armv7-unknown-linux-gnueabihf/release/rusttest 2>/dev/null