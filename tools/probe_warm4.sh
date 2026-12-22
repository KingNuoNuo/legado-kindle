#!/bin/sh
echo ===POWERD_PROPS===
lipc-probe -v com.lab126.powerd 2>&1 | head -120
echo ===ALL_AMBER===
lipc-probe -a 2>/dev/null | grep -i -E 'amber|warm|color|temperature|frontlight|flIntensity|flMax' | head -80
