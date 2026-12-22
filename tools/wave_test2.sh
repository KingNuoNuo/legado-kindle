#!/bin/sh
run_case() {
  name="$1"; wfm="$2"; wait="$3"
  rm -f /mnt/us/legado-kindle/legado.log
  LEGADO_WFM="$wfm" LEGADO_WAIT="$wait" LEGADO_EXTRA_ARGS="--script /tmp/kindle-timing.txt" sh /mnt/us/legado-kindle/run.sh
  echo "== $name =="
  grep -E "fb update|fb partial|timing|error|failed|exit rc" /mnt/us/legado-kindle/legado.log | head -30
}
run_case "GC16 wait" GC16 1
run_case "GL16 wait" GL16 1
run_case "DU async" DU 0
