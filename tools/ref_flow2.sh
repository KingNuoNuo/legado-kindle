#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== http_client.rs 1-150 =="
sed -n '1,150p' crawler/http_client.rs
echo "== book_service new/source_scope =="
sed -n '1120,1260p' service/book_service.rs
echo "== analyze_request/fetch helpers =="
grep -n "fn analyze_request\|fn fetch_with_rate\|fn check_source_response\|fn fetch_source_url" service/book_service.rs | head -20
