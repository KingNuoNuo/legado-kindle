#!/bin/bash
export PATH=$HOME/.cargo/bin:$PATH
cd /home/jinyu/legado-parse && cargo test --release 2>&1 | tail -6
cd /home/jinyu/legado-kindle-rs
LEGADO_TEST_FONT=/tmp/test-font.ttf cargo test --release 2>&1 | tail -25
