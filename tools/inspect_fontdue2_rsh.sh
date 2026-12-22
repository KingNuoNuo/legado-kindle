#!/bin/bash
D=/home/jinyu/.cargo/registry/src/rsproxy.cn-e3de039b2554c837/fontdue-0.9.5
echo ===LIB===
sed -n '1,120p' "$D/src/lib.rs"
echo ===FONT_STRUCT===
grep -n "pub struct Font" -A 40 "$D/src/font.rs"
echo ===RASTERIZE===
grep -n "pub fn rasterize\|pub fn metrics\|pub fn lookup_glyph_index\|pub fn horizontal_line_metrics" -A 35 "$D/src/font.rs" | head -220
echo ===GLYPH_STRUCT===
grep -n "pub struct Glyph" -A 30 "$D/src/font.rs"
