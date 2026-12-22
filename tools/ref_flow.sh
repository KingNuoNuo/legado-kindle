#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== http_client.rs methods =="
grep -nE "^\s+pub (async )?fn |^pub (async )?fn |^impl |^pub struct" crawler/http_client.rs | head -60
echo "== fetcher.rs pub =="
grep -nE "^\s+pub (async )?fn |^pub (async )?fn |^impl |^pub struct|^pub enum" crawler/fetcher.rs | head -60
echo "== analyze_url sig =="
sed -n '1,70p' crawler/url_analyzer.rs
echo "== fetcher.rs 1-130 =="
sed -n '1,140p' crawler/fetcher.rs
echo "== search_book impl =="
sed -n '1981,2085p' service/book_service.rs
echo "== get_book_info impl =="
sed -n '2474,2525p' service/book_service.rs
echo "== get_content impl =="
sed -n '2970,3035p' service/book_service.rs
