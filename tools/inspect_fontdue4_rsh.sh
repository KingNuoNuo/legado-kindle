#!/bin/bash
D=/home/jinyu/.cargo/registry/src/rsproxy.cn-e3de039b2554c837/fontdue-0.9.5
echo ===HEAD===
sed -n '1,60p' "$D/src/font.rs"
echo ===GLYPH_REFS===
grep -n "glyphs" "$D/src/font.rs"
echo ===OTHER_FILES===
grep -rn "glyphs\|\.data" "$D/src/raster.rs" "$D/src/layout.rs" | head -40
wc -l "$D/src/font.rs" "$D/src/raster.rs"
