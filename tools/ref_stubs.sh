#!/bin/bash
cd /home/jinyu/reader-ref/src
echo "== js.rs 3620-3720 =="
sed -n '3620,3720p' parser/js.rs
echo "== source_session 55-95, 210-245 =="
sed -n '55,95p' crawler/source_session.rs
sed -n '210,245p' crawler/source_session.rs
echo "== app errors db uses =="
grep -rn "AppError::" parser crawler model util | head -20
