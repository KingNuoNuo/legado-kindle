LEGADO_DATA=/mnt/us/legado-verify/data LEGADO_EXTRA_ARGS="--script /mnt/us/legado-verify/script.txt" sh /mnt/us/kmc/kpm/packages/legado-kindle/app/run.sh
echo "run_rc=$?"
echo "---LOG_TAIL---"
tail -30 /mnt/us/legado-verify/data/legado.log
echo "---FILES---"
ls -l /mnt/us/legado-verify/shots 2>/dev/null | tail -15
ls -l /mnt/us/legado-verify/data 2>/dev/null
