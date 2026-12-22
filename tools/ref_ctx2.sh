#!/bin/bash
cd /home/jinyu/reader-ref/src
sed -n '2824,2965p' service/book_service.rs
echo "== bootstrap =="
sed -n '35,65p' app/bootstrap.rs
