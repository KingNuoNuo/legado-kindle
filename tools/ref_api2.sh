#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== rule_engine methods =="
grep -nE "^\s+pub fn " parser/rule_engine.rs | head -80
echo "== js pub fns =="
grep -nE "^\s*pub fn |^pub fn " parser/js.rs | head -60
echo "== book_service pub fns =="
grep -nE "^\s+pub (async )?fn |^pub (async )?fn " service/book_service.rs | head -100
echo "== storage dirs =="
ls storage storage/db storage/fs storage/cache 2>/dev/null | head -60
