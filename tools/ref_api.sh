#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== external crates used =="
grep -rhoE "use [a-zA-Z0-9_]+::" model parser crawler error util | sed 's/use //' | grep -vE "^(crate|self|super|std|core|serde|serde_json)" | sort -u | head -80
echo "== parser mod =="
cat parser/mod.rs
echo "== rule_engine pub fns =="
grep -nE "^pub (fn|struct|enum)" parser/rule_engine.rs | head -80
echo "== crawler pub fns =="
grep -nE "^pub (fn|struct|enum)" crawler/*.rs | head -80
echo "== model files =="
ls model
echo "== model/rule.rs =="
sed -n '1,160p' model/rule.rs
