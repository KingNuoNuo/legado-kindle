#!/bin/bash
D=/home/jinyu/.cargo/registry/src/rsproxy.cn-e3de039b2554c837/fontdue-0.9.5
echo ===STRUCTS===
grep -n "struct Glyph\|struct Metrics\|struct LineMetrics\|pub struct GlyphRasterConfig" -A 40 "$D/src/font.rs" | head -160
echo ===FROM_BYTES_TAIL===
sed -n '300,375p' "$D/src/font.rs"
echo ===LOOKUP===
grep -n "pub fn lookup_glyph_index" -A 20 "$D/src/font.rs"
echo ===RASTER_DRAW===
grep -n "pub fn draw" -A 25 "$D/src/raster.rs" | head -50
echo ===CARGO===
cat "$D/Cargo.toml"
