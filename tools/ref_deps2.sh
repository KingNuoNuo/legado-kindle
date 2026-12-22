#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== model refs =="
grep -rho "crate::model::[a-zA-Z0-9_:]*" parser crawler model | sort -u
echo "== util mod =="
cat util/mod.rs
echo "== util refs =="
grep -rho "crate::util::[a-zA-Z0-9_:]*" parser crawler model | sort -u
echo "== model/book_source.rs refs =="
grep -n "crate::" model/book_source.rs model/book.rs model/search.rs model/book_chapter.rs | head -20
echo "== parser js refs to models =="
grep -n "crate::model" parser/js.rs | head -10
