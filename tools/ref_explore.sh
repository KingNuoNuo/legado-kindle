#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== ExploreKind struct =="
grep -n -B2 -A35 "struct ExploreKind" model/book_source.rs
echo "== book_service explore_kinds =="
sed -n '2164,2260p' service/book_service.rs
echo "== explore helper names =="
grep -nE "fn .*explore" service/book_service.rs | head -30
echo "== eval_explore_kinds js =="
sed -n '680,750p' parser/js.rs
