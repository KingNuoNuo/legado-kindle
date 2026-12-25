#!/bin/bash
# ============================================================================
# [并行期警告] 本脚本硬编码了远端共享目录 /home/jinyu/legado-*。
# 多个会话同时使用会互相覆盖源码与产物, 破坏 L2 隔离 (见 AGENTS.md)。
# 并行期请改用: python tools/wt.py test <slug>
# ============================================================================
echo "!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!" >&2
echo "!! [并行期警告] test_unit210.sh" >&2
echo "!! 本脚本使用远端共享目录 /home/jinyu/legado-*, 并发运行会互相覆盖。" >&2
echo "!! 并行期请改用: python tools/wt.py test <slug>" >&2
echo "!! 详见 AGENTS.md 与 docs/multi-session-workflow.md" >&2
echo "!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!!" >&2
export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-parse && cargo test --release 2>&1 | tail -6
cd /home/jinyu/legado-kindle-rs
LEGADO_TEST_FONT=/tmp/test-font.ttf cargo test --release 2>&1 | tail -25
