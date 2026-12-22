#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== rule_engine signatures =="
sed -n '260,360p' parser/rule_engine.rs
sed -n '490,560p' parser/rule_engine.rs
echo "== get_book_info =="
sed -n '2474,2620p' service/book_service.rs
echo "== get_content_with_stage start =="
sed -n '2970,3145p' service/book_service.rs | head -175
