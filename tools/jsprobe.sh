#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
echo "== tools =="
which clang gcc-arm-linux-gnueabihf 2>&1
cd /tmp
rm -rf jsprobe
mkdir -p jsprobe/src
cd jsprobe
cat > Cargo.toml <<'EOF'
[package]
name = "jsprobe"
version = "0.1.0"
edition = "2021"

[dependencies]
rquickjs = "0.7"
EOF
cat > src/main.rs <<'EOF'
fn main() {
    let rt = rquickjs::Runtime::new().unwrap();
    let ctx = rquickjs::Context::full(&rt).unwrap();
    ctx.with(|c| {
        let v: String = c.eval("1 + 2; 'ok'").unwrap();
        println!("{}", v);
    });
}
EOF
cargo build --release --target armv7-unknown-linux-gnueabihf 2>&1 | tail -25
ls -lh target/armv7-unknown-linux-gnueabihf/release/jsprobe 2>/dev/null
