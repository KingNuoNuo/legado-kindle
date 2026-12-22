#!/bin/bash
cd /home/jinyu/reader-ref
for f in src/parser/rule_engine.rs src/parser/html.rs src/parser/js.rs src/parser/jsonpath.rs src/parser/rule_analyzer.rs src/crawler/http_client.rs src/crawler/url_analyzer.rs src/crawler/fetcher.rs src/model/book_source.rs; do
  echo "== $f =="
  grep -nE "^(use|pub use) " "$f" | head -35
done
