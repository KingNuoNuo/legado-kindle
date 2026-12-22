export PATH=$HOME/.cargo/bin:$PATH
if ! command -v cargo >/dev/null 2>&1; then
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs -o /tmp/rustup-init.sh 2>/tmp/rustup-curl.err && sh /tmp/rustup-init.sh -y --profile minimal --default-toolchain stable >/tmp/rustup.log 2>&1
  echo "rustup_rc=$?"; tail -5 /tmp/rustup.log
fi
export PATH=$HOME/.cargo/bin:$PATH
cargo --version; rustc --version
rustup target add armv7-unknown-linux-gnueabihf 2>&1 | tail -3
rustup target list --installed