#!/bin/bash
cd /home/jinyu
echo "== app/legado source =="
grep -rn "std::process\|Command::" legado-kindle-rs/src legado-core/src | head -20
echo "== deps registry =="
grep -rln "process::Command\|Command::new" ~/.cargo/registry/src/rsproxy.cn-*/reqwest-0.12*/src ~/.cargo/registry/src/rsproxy.cn-*/rquickjs*/src ~/.cargo/registry/src/rsproxy.cn-*/cookie_store*/src ~/.cargo/registry/src/rsproxy.cn-*/ring-*/src ~/.cargo/registry/src/rsproxy.cn-*/scraper*/src 2>/dev/null | head -20
