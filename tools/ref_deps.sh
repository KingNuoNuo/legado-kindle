#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== cross module refs =="
grep -rn "crate::\(app\|service\|storage\|api\|mcp\|server\|export\)" model parser crawler error util | head -30
echo "== rule_engine head =="
sed -n '1,60p' parser/rule_engine.rs
echo "== js.rs tauri? =="
grep -n "tauri\|crate::app\|crate::service" parser/js.rs | head
echo "== error.rs =="
cat error/error.rs | head -80
echo "== util files =="
ls util
echo "== util/text.rs head =="
head -30 util/text.rs
echo "== model/mod.rs =="
cat model/mod.rs
echo "== crawler/mod.rs =="
cat crawler/mod.rs
