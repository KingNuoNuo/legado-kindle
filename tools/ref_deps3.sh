#!/bin/bash
cd /home/jinyu/reader-ref/src
grep -rn "http_tts\|replace_rule\|book_group\|bookmark\|rss\|user\|cache_manifest" parser crawler model/*.rs | grep -vE "^(model/(rss|book_group|bookmark|user|cache_manifest|http_tts|replace_rule)\.rs)" | grep "crate::model" | head -20
head -30 model/http_tts.rs
