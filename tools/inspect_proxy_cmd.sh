#!/bin/bash
sed -n '380,540p' /home/jinyu/legado-core/src/crawler/http_client.rs
echo "== rquickjs usage =="
grep -n -B3 -A6 "Command" /home/jinyu/.cargo/registry/src/rsproxy.cn-*/rquickjs-core-0.7.0/src/js_lifetime.rs | head -40
