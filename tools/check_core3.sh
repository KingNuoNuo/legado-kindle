#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-core
cp -f /home/jinyu/reader-ref/src/util/speakable_text.rs src/util/
cp -f /home/jinyu/reader-ref/src/parser/java_compat.js src/parser/ 2>/dev/null || true
ls /home/jinyu/reader-ref/src/parser/*.js 2>/dev/null
python3 - <<'PY'
from pathlib import Path
p = Path("src/crawler/url_analyzer.rs")
s = p.read_text(encoding="utf-8").replace("use crate::error::error::AppError;", "use crate::error::AppError;")
p.write_text(s, encoding="utf-8")
c = Path("Cargo.toml")
s = c.read_text(encoding="utf-8")
if "tracing" not in s:
    s = s.replace('anyhow = "1"', 'anyhow = "1"\ntracing = "0.1"')
c.write_text(s, encoding="utf-8")
PY
cargo check --target armv7-unknown-linux-gnueabihf 2>&1 | grep -E "^(error|warning: unused)" -A6 | head -140
