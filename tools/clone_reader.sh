#!/bin/bash
cd /home/jinyu
rm -rf reader-ref
git clone --depth 1 https://github.com/hadc188/reader.git reader-ref 2>&1 | tail -3
find reader-ref -name "*.rs" | head -80
echo "== Cargo files =="
find reader-ref -name Cargo.toml
echo "== deps =="
grep -nE "^(boa|rquickjs|quickjs|reqwest|ureq|scraper|jsonpath|xpath|regex|html5ever|jsdom|select)" reader-ref/*/Cargo.toml reader-ref/Cargo.toml 2>/dev/null | head -40
