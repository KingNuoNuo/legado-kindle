ps -o pid,stat,comm,args 2>/dev/null | grep -E "awesome|pillowd|Xorg|legado-kindle" | grep -v grep | head -8
echo "---PILLOW_PROP---"; lipc-get-prop com.lab126.pillow disableEnablePillow 2>&1 | head -2
