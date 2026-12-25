# ============================================================================
# [并行期警告] 本脚本硬编码了远端共享目录 /home/jinyu/legado-*。
# 多个会话同时使用会互相覆盖源码与产物, 破坏 L2 隔离 (见 AGENTS.md)。
# 并行期请改用: python tools/wt.py build <slug>
# ============================================================================
echo "!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!" >&2
echo "!! [并行期警告] build_main210.sh" >&2
echo "!! 本脚本使用远端共享目录 /home/jinyu/legado-*, 并发运行会互相覆盖。" >&2
echo "!! 并行期请改用: python tools/wt.py build <slug>" >&2
echo "!! 详见 AGENTS.md 与 docs/multi-session-workflow.md" >&2
echo "!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!" >&2
export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-kindle-rs
cargo build --release --target armv7-unknown-linux-gnueabihf 2>&1 | tail -80
ls -lh target/armv7-unknown-linux-gnueabihf/release/legado-kindle 2>/dev/null