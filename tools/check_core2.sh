#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
export LIBCLANG_PATH=/usr/lib/llvm-19/lib
cd /home/jinyu/legado-core
python3 - <<'PY'
from pathlib import Path
p = Path("Cargo.toml")
s = p.read_text()
if "flate2" not in s:
    s = s.replace('encoding_rs = "0.8"', 'encoding_rs = "0.8"\nflate2 = "1"')
s = s.replace('tokio = { version = "1", features = ["time"] }', 'tokio = { version = "1", features = ["full"] }')
p.write_text(s)
PY
cargo check --target armv7-unknown-linux-gnueabihf 2>&1 | grep -E "^(error|warning: unused)" -A5 | head -120
