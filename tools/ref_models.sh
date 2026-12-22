#!/bin/bash
cd /home/jinyu/legado-core/src
echo "== search.rs =="
cat model/search.rs
echo "== book.rs =="
cat model/book.rs
echo "== book_chapter.rs =="
cat model/book_chapter.rs
echo "== book_source fields =="
grep -nE "pub [a-z_]+:" model/book_source.rs | head -80
echo "== next_content_url sig =="
sed -n '900,935p' parser/rule_engine.rs
echo "== js contexts =="
grep -n "pub struct JsBookContext\|pub fn with_book_context\|struct JsChapter" parser/js.rs | head -20
