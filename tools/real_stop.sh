for p in $(pidof legado-kindle-run 2>/dev/null); do echo "kill app pid=$p"; kill "$p"; done
sleep 3
ps -o pid,stat,comm 2>/dev/null | grep -E "awesome|legado|run.sh|pillow|sh$" | head -12
echo "---LOG---"; tail -4 /mnt/us/legado-kindle/legado.log
