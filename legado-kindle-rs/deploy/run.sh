#!/bin/sh
# legado-kindle 原生启动脚本：直接运行在越狱 Kindle 上，不依赖 KUAL 或浏览器。
# 默认与系统 GUI 共存（同 KOReader）：不停 framework/Xorg，禁用 pillow、暂停 WM、直接写 fb0。
# 如需旧模式（停用 framework/x），设置 LEGADO_STOP_GUI=1。
# 兼容性原则：只写 /tmp（tmpfs）与 /mnt/us 数据目录，不修改系统分区/系统服务配置；
# 运行期对原厂界面所做的暂停（awesome STOP、pillow disable、停 framework 等）只存在于内存，
# 正常退出/崩溃由 cleanup 恢复，run.sh 被强杀由看门狗恢复，设备重启后 init 自动恢复原厂界面。
SELF_DIR=$(cd "$(dirname "$0")" && pwd)
SELF_PATH=$SELF_DIR/$(basename "$0")
if [ -n "$LEGADO_BASE" ]; then
  APP_DIR=$LEGADO_BASE
  ROOT=${LEGADO_ROOT:-$LEGADO_BASE}
else
  APP_DIR=$SELF_DIR
  ROOT=$(cd "$SELF_DIR/.." && pwd)
fi
DATA=${LEGADO_DATA:-$ROOT/data}
CACHE=${LEGADO_CACHE:-$ROOT/cache}
LOG_DIR=${LEGADO_LOG_DIR:-$ROOT/logs}
BIN=$APP_DIR/legado-kindle
LOG=$LOG_DIR/legado.log
mkdir -p "$DATA" "$CACHE/books" "$LOG_DIR" 2>/dev/null || true

find_touch() {
  for d in /sys/class/input/event*; do
    [ -e "$d/device/name" ] || continue
    name=$(cat "$d/device/name" 2>/dev/null)
    case "$name" in
      *touch*|*Touch*|*TOUCH*|*pt_mt*|*fts_ts*|*fts*|*cyttsp*|*mtk-tpd*|*synaptics*|*elan*|*goodix*)
        echo "/dev/input/$(basename "$d")"; return 0;;
    esac
  done
  # 名称未命中：交给应用按 evdev 能力（ABS_MT/ABS_X+BTN_TOUCH）自动扫描，而不是猜 event1
  echo auto
}

TOUCH=${LEGADO_INPUT:-$(find_touch)}
STOP_GUI=${LEGADO_STOP_GUI:-0}
RESTORED=0
MARKER=/tmp/legado-kindle-active
MARKER_RUN_PID=/tmp/legado-kindle-run.pid
MARKER_APP_PID=/tmp/legado-kindle-app.pid
INSTANCE_LOCK=/tmp/legado-kindle.lock
RESTORE_LOCK=/tmp/legado-kindle-restore.lock
SYSFS=${LEGADO_SYSFS:-/sys}

# 原子文件锁（noclobber），所有锁与标记只放在 /tmp，设备重启自动清空。
acquire_lock_file() {
  lock=$1
  i=0
  while :; do
    if ( set -C; echo $$ > "$lock" ) 2>/dev/null; then return 0; fi
    owner=$(cat "$lock" 2>/dev/null)
    case "$owner" in
      ''|*[!0-9]*) ;;
      *) kill -0 "$owner" 2>/dev/null || rm -f "$lock" 2>/dev/null ;;
    esac
    i=$((i+1))
    [ "$i" -ge 20 ] && return 1
    usleep 100000 2>/dev/null || sleep 1
  done
}
release_lock_file() {
  [ "$(cat "$1" 2>/dev/null)" = "$$" ] && rm -f "$1" 2>/dev/null
  return 0
}
release_instance_lock_if_owner() {
  [ "$(cat "$INSTANCE_LOCK" 2>/dev/null)" = "$1" ] && rm -f "$INSTANCE_LOCK" 2>/dev/null
  return 0
}

lipc_call() {
  if command -v lipc-set-prop >/dev/null 2>&1; then
    if command -v timeout >/dev/null 2>&1; then
      timeout 3 lipc-set-prop "$@" >/dev/null 2>&1 || true
    else
      lipc-set-prop "$@" >/dev/null 2>&1 || true
    fi
  fi
}

preflight_query() {
  if command -v timeout >/dev/null 2>&1; then
    timeout 3 "$@" 2>/dev/null || true
  else
    "$@" 2>/dev/null || true
  fi
}

preflight_fail() {
  msg=$1
  show=${2:-$1}
  echo "=== $(date) preflight failed: $msg ===" >> "$LOG" 2>&1
  release_lock_file "$INSTANCE_LOCK"
  if command -v eips >/dev/null 2>&1; then
    eips "legado-kindle: $show" >/dev/null 2>&1 || true
  fi
  exit 4
}

# 判断 USB 大容量存储是否真的在向主机导出。
# 只看 LUN file 非空会在部分机型拔线/弹出后因残留路径误判，需结合 connected / online / udc 状态。
usb_storage_exported() {
  lun=""
  for f in "$SYSFS"/devices/platform/*/gadget/gadget-lun*/file "$SYSFS"/devices/platform/*/gadget/lun*/file; do
    [ -f "$f" ] || continue
    if [ -s "$f" ]; then lun=$f; break; fi
  done
  [ -n "$lun" ] || return 1
  lun_dir=${lun%/file}
  gadget_dir=${lun_dir%/*}
  if [ -f "$gadget_dir/connected" ]; then
    case "$(cat "$gadget_dir/connected" 2>/dev/null)" in
      0) return 1 ;;
    esac
  fi
  if [ -f "$lun_dir/online" ]; then
    case "$(cat "$lun_dir/online" 2>/dev/null)" in
      0) return 1 ;;
    esac
  fi
  if [ -f "$gadget_dir/online" ]; then
    case "$(cat "$gadget_dir/online" 2>/dev/null)" in
      0) return 1 ;;
    esac
  fi
  for f in "$SYSFS"/class/udc/*/state; do
    [ -f "$f" ] || continue
    case "$(cat "$f" 2>/dev/null)" in
      "not attached"|"not-attached") return 1 ;;
    esac
  done
  return 0
}

# 启动前预检（参考 kindle-legado preflight）：避免在原厂 GUI 未就绪、设备休眠、
# USB 存储导出、启用设备密码或已有其他阅读器时抢占显示和输入。
preflight_check() {
  [ "$(id -u)" = "0" ] || preflight_fail "需要 root 权限运行"
  if command -v lipc-get-prop >/dev/null 2>&1; then
    ps=$(preflight_query lipc-get-prop com.lab126.powerd state)
    case "$ps" in
      ""|active) ;;
      *) preflight_fail "设备未处于唤醒状态 ($ps)" ;;
    esac
  fi
  if command -v initctl >/dev/null 2>&1; then
    gui=$(preflight_query initctl status lab126_gui)
    case "$gui" in
      "lab126_gui start/running"*|""|*"Unknown job"*) ;;
      *) preflight_fail "原厂 GUI 未运行 ($gui)" ;;
    esac
    setup=$(preflight_query initctl status framework_setup)
    case "$setup" in
      *"start/"*) preflight_fail "原厂界面仍在初始化" ;;
    esac
  fi
  if [ -e /var/local/system/userpasswdenabled ]; then
    preflight_fail "已启用设备密码，请先在原厂界面解锁并关闭密码"
  fi
  if pidof weread_ui >/dev/null 2>&1 || [ -e /mnt/us/weread/runs/active ] || [ -e /mnt/us/wrdev/runs/active ]; then
    preflight_fail "另一个阅读应用正在运行"
  fi
  if usb_storage_exported; then
    preflight_fail "USB 存储已导出，请先安全弹出" "USB storage active, eject/unplug first"
  fi
  if [ -r /proc/mounts ]; then
    if ! awk '$2=="/mnt/us" { n++; if ($4 ~ /(^|,)rw(,|$)/) rw=1 } END { exit !(n==1 && rw) }' /proc/mounts; then
      preflight_fail "/mnt/us 不可写（USB 导出或挂载异常）"
    fi
  fi
  if command -v pidof >/dev/null 2>&1 && ! pidof volumd >/dev/null 2>&1; then
    echo "=== $(date) preflight warning: volumd not running ===" >> "$LOG" 2>&1
  fi
}

# 找出残留的阅读器/后台引擎进程（用于异常退出后的清理）
reader_pids() {
  grep -l -E '[l]egado-kindle-run|[l]egado-engine-run' /proc/[0-9]*/cmdline 2>/dev/null | sed 's|^/proc/||; s|/cmdline$||'
}
stop_reader_processes() {
  if [ -f "$MARKER_APP_PID" ]; then
    apid=$(cat "$MARKER_APP_PID" 2>/dev/null)
    case "$apid" in
      ''|*[!0-9]*) ;;
      *) kill -TERM "$apid" 2>/dev/null || true ;;
    esac
  fi
  for pid in $(reader_pids); do kill -TERM "$pid" 2>/dev/null || true; done
  usleep 300000 2>/dev/null || sleep 1
  for pid in $(reader_pids); do kill -KILL "$pid" 2>/dev/null || true; done
}

# ---------- 共存模式（默认，同 KOReader） ----------
prepare_coexist() {
  # 如果 KOReader 在后台运行，它会独占触摸设备；先结束它以释放 /dev/input/event1
  if pidof reader.lua >/dev/null 2>&1; then
    killall -TERM reader.lua >/dev/null 2>&1 || true
    usleep 500000 2>/dev/null || sleep 1
    killall -KILL reader.lua >/dev/null 2>&1 || true
    sleep 1
  fi
  # 并行准备：禁用状态栏/时钟刷新、暂停窗口管理器；开屏图由应用首帧直接绘制
  (lipc_call com.lab126.pillow disableEnablePillow disable) &
  PILLOW_PID=$!
  killall -STOP awesome >/dev/null 2>&1 &
  AWESOME_PID=$!
  wait "$PILLOW_PID" 2>/dev/null || true
  wait "$AWESOME_PID" 2>/dev/null || true
}

# 恢复共存模式下的原厂界面（调用方需持有 RESTORE_LOCK；重复调用幂等）
restore_coexist() {
  killall -CONT awesome >/dev/null 2>&1 || true
  # 开屏图由应用首帧绘制，不再恢复帧缓冲转储；清理旧版本可能残留的备份文件
  rm -f /tmp/legado-fb.dump /tmp/legado-fb.dump.off /tmp/legado-fb.dump.tmp /tmp/legado-fb.dump.tmp.off 2>/dev/null || true
  lipc_call com.lab126.pillow disableEnablePillow enable
  lipc_call com.lab126.appmgrd start app://com.lab126.booklet.home
  rm -f "$MARKER" "$MARKER_RUN_PID" "$MARKER_APP_PID" 2>/dev/null || true
}

# ---------- 停用 GUI 模式（LEGADO_STOP_GUI=1） ----------
restore_gui() {
  initctl start x >/dev/null 2>&1 || true
  i=0
  while [ $i -lt 20 ]; do
    initctl status x 2>/dev/null | grep -q "start/running" && break
    usleep 200000 2>/dev/null || sleep 1
    i=$((i+1))
  done
  initctl start framework >/dev/null 2>&1 || true
  /etc/init.d/framework start >/dev/null 2>&1 || true
  lipc_call com.lab126.pillow disableEnablePillow enable
  rm -f "$MARKER" "$MARKER_RUN_PID" "$MARKER_APP_PID" 2>/dev/null || true
}

stop_gui() {
  lipc_call com.lab126.pillow disableEnablePillow disable
  [ -x /etc/init.d/framework ] && /etc/init.d/framework stop >/dev/null 2>&1 || true
  initctl stop framework >/dev/null 2>&1 || true
  initctl stop x >/dev/null 2>&1 || true
  i=0
  while [ $i -lt 30 ]; do
    pidof Xorg >/dev/null 2>&1 || break
    usleep 200000 2>/dev/null || sleep 1
    i=$((i+1))
  done
}

# 如果上次会话被 SIGKILL/断电打断，先恢复原厂界面状态再继续。
# expect 非空时仅恢复指定 run.sh PID 的会话，避免旧看门狗误伤新会话。
recover_stale_session() {
  expect=${1:-}
  if [ -f "$MARKER" ]; then
    locked=0
    acquire_lock_file "$RESTORE_LOCK" && locked=1
    if [ -f "$MARKER" ] && { [ -z "$expect" ] || [ "$(cat "$MARKER_RUN_PID" 2>/dev/null)" = "$expect" ]; }; then
      mode=$(head -n 1 "$MARKER" 2>/dev/null || echo coexist)
      echo "=== $(date) recover stale session mode=$mode ===" >> "$LOG" 2>&1
      if [ "$mode" = "stopgui" ]; then restore_gui; else restore_coexist; fi
    fi
    [ "$locked" = "1" ] && release_lock_file "$RESTORE_LOCK"
    return 0
  fi
  # 没有会话标记（例如 /tmp 被清理）但窗口管理器仍被暂停：恢复原厂界面
  fixed=0
  for p in $(pidof awesome 2>/dev/null); do
    st=$(awk '{print $3}' "/proc/$p/stat" 2>/dev/null)
    case "$st" in
      T|t) kill -CONT "$p" 2>/dev/null && fixed=1 ;;
    esac
  done
  if [ "$fixed" = "1" ]; then
    echo "=== $(date) recover stale state: resume awesome ===" >> "$LOG" 2>&1
    lipc_call com.lab126.pillow disableEnablePillow enable
    lipc_call com.lab126.appmgrd start app://com.lab126.booklet.home
  fi
  rm -f /tmp/legado-fb.dump /tmp/legado-fb.dump.off /tmp/legado-fb.dump.tmp /tmp/legado-fb.dump.tmp.off 2>/dev/null || true
}

# 正常退出/信号退出：终止残留进程并恢复原厂界面
cleanup() {
  [ "$RESTORED" = "1" ] && return 0
  RESTORED=1
  stop_reader_processes
  locked=0
  acquire_lock_file "$RESTORE_LOCK" && locked=1
  if [ "$STOP_GUI" = "1" ]; then restore_gui; else restore_coexist; fi
  [ "$locked" = "1" ] && release_lock_file "$RESTORE_LOCK"
  release_lock_file "$INSTANCE_LOCK"
}

# 看门狗：run.sh 被 SIGKILL/OOM 等异常结束时，终止残留阅读器并恢复原厂界面。
watchdog_loop() {
  while :; do
    [ -f "$MARKER" ] || exit 0
    if ! kill -0 "$WATCHDOG_RUN_PID" 2>/dev/null; then
      sleep 1
      [ -f "$MARKER" ] || exit 0
      if [ "$(cat "$MARKER_RUN_PID" 2>/dev/null)" != "$WATCHDOG_RUN_PID" ]; then exit 0; fi
      if acquire_lock_file "$RESTORE_LOCK"; then
        if [ -f "$MARKER" ] && [ "$(cat "$MARKER_RUN_PID" 2>/dev/null)" = "$WATCHDOG_RUN_PID" ]; then
          echo "=== $(date) watchdog: run.sh $WATCHDOG_RUN_PID gone, restoring ===" >> "$LOG" 2>&1
          stop_reader_processes
          mode=$(head -n 1 "$MARKER" 2>/dev/null || echo coexist)
          if [ "$mode" = "stopgui" ]; then restore_gui; else restore_coexist; fi
        fi
        release_lock_file "$RESTORE_LOCK"
      fi
      release_instance_lock_if_owner "$WATCHDOG_RUN_PID"
      exit 0
    fi
    sleep 1
  done
}

start_watchdog() {
  if command -v setsid >/dev/null 2>&1; then
    setsid sh "$SELF_PATH" --watchdog "$$" >> "$LOG" 2>&1 &
  else
    ( sh "$SELF_PATH" --watchdog "$$" >> "$LOG" 2>&1 & ) &
  fi
}

if [ "$1" = "--watchdog" ]; then
  WATCHDOG_RUN_PID=$2
  watchdog_loop
  exit 0
fi

# 单实例：已有实例运行时直接退出，避免重复启动互相暂停/恢复原厂界面
if [ -f "$INSTANCE_LOCK" ]; then
  owner=$(cat "$INSTANCE_LOCK" 2>/dev/null)
  if [ -n "$owner" ] && [ "$owner" != "$$" ] && kill -0 "$owner" 2>/dev/null; then
    echo "=== $(date) already running pid=$owner ===" >> "$LOG" 2>&1
    exit 5
  fi
  rm -f "$INSTANCE_LOCK" 2>/dev/null || true
fi
if ! acquire_lock_file "$INSTANCE_LOCK"; then
  echo "=== $(date) cannot acquire instance lock ===" >> "$LOG" 2>&1
  exit 5
fi
recover_stale_session

[ -f "$BIN" ] || { echo "找不到 $BIN"; release_lock_file "$INSTANCE_LOCK"; exit 1; }
# 直接从 /mnt/us 上的主程序显示开屏图（fuse.fsp 可执行，无需等复制完成），其余启动步骤都放在开屏图之后
if "$BIN" --data "$ROOT" --splash-show >/dev/null 2>&1; then
  export LEGADO_SPLASH_SHOWN=1
fi
# 从 /mnt/us（vfat/fuse）复制到 /tmp 运行，避免升级时文件被占用；此时开屏图已占屏
if cp "$BIN" /tmp/legado-kindle-run 2>/dev/null; then
  chmod +x /tmp/legado-kindle-run 2>/dev/null
  RUNBIN=/tmp/legado-kindle-run
else
  chmod +x "$BIN" 2>/dev/null
  RUNBIN=$BIN
fi
if [ "$LEGADO_SPLASH_SHOWN" != "1" ]; then
  "$RUNBIN" --data "$ROOT" --splash-show >/dev/null 2>&1 || true
  export LEGADO_SPLASH_SHOWN=1
fi
# 机型白名单：低于 KPW3 或未知机型直接退出，不打断原厂界面
if "$RUNBIN" --device-info > /tmp/legado-device-info.txt 2>/dev/null; then
  if grep -q "^supported: false" /tmp/legado-device-info.txt; then
    reason=$(grep "^supported: false" /tmp/legado-device-info.txt | sed 's/^supported: false *//')
    [ -n "$reason" ] || reason="当前机型不受支持"
    echo "=== $(date) unsupported device: $reason ===" >> "$LOG" 2>&1
    release_lock_file "$INSTANCE_LOCK"
    if command -v eips >/dev/null 2>&1; then
      eips "legado-kindle: $reason" >/dev/null 2>&1 || true
    fi
    exit 3
  fi
fi
# 独立后台引擎（legado-engine，兼容旧名 legado-titan）：启动时不再复制到 /tmp，
# 只把安装目录路径交给主程序；首次真正请求引擎时由主程序按需复制到 /tmp/legado-engine-run 再执行。
WORKER_BIN=${LEGADO_WORKER:-$APP_DIR/legado-engine}
[ -f "$WORKER_BIN" ] || WORKER_BIN=$APP_DIR/legado-titan
if [ -f "$WORKER_BIN" ]; then
  export LEGADO_WORKER="$WORKER_BIN"
fi

# 第二套界面字体（普惠体子集）：随包放在 assets 目录，缺失时程序自动回退正文字体
UI_FONT=${LEGADO_UI_FONT:-$ROOT/assets/ui-font.ttf}
[ -f "$UI_FONT" ] || UI_FONT=$APP_DIR/ui-font.ttf
if [ -f "$UI_FONT" ]; then
  export LEGADO_UI_FONT="$UI_FONT"
fi

preflight_check

MODE=coexist
[ "$STOP_GUI" = "1" ] && MODE=stopgui
# 先写会话标记并拉起看门狗，再修改原厂界面状态；中途被强杀也能被看门狗或下次启动恢复
echo "$MODE" > "$MARKER" 2>/dev/null || true
echo "$$" > "$MARKER_RUN_PID" 2>/dev/null || true
rm -f "$MARKER_APP_PID" 2>/dev/null || true
start_watchdog
trap 'cleanup' EXIT
trap 'cleanup; exit 143' INT TERM HUP
if [ "$STOP_GUI" = "1" ]; then
  stop_gui
else
  prepare_coexist
fi
echo "=== $(date) start touch=$TOUCH app=$APP_DIR data=$DATA mode=$MODE user=$(id) ===" >> "$LOG" 2>&1
# LEGADO_EXTRA_ARGS 可附加 --script /tmp/xxx 等参数（用于自动化测试）
"$RUNBIN" --data "$ROOT" --input "$TOUCH" $LEGADO_EXTRA_ARGS >> "$LOG" 2>&1 &
APP_PID=$!
echo "$APP_PID" > "$MARKER_APP_PID" 2>/dev/null || true
wait "$APP_PID"
RC=$?
cleanup
echo "=== $(date) exit rc=$RC ===" >> "$LOG" 2>&1
exit $RC
