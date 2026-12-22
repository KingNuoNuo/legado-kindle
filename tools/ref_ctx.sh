#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== JsBookContext =="
sed -n '130,180p' parser/js.rs
echo "== js init usage =="
grep -rn "set_js_http_client\|set_js_storage_dir\|with_http_context\|with_book_context" --include=*.rs app service | head -30
echo "== create book context helper =="
grep -rn "fn js_book_context" service/book_service.rs
sed -n '5650,5750p' service/book_service.rs | head -120
