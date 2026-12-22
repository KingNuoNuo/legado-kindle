#!/bin/sh
# 阅读EINK 独立 SSH 开关（Dropbear，端口 2222，root 空密码登录，不依赖 KOReader）
BASE=/mnt/us/legado-kindle/ssh
PIDFILE=/tmp/legado-dropbear.pid
LOG=/mnt/us/legado-kindle/logs/ssh.log

is_running() {
  [ -f "$PIDFILE" ] || return 1
  pid=$(cat "$PIDFILE" 2>/dev/null)
  [ -n "$pid" ] && kill -0 "$pid" 2>/dev/null
}

start_ssh() {
  # 若 KOReader 自带的 dropbear 占着 2222，只结束它的监听进程（已建立的连接子进程不受影响）
  if [ -f /tmp/dropbear_koreader.pid ]; then
    kill "$(cat /tmp/dropbear_koreader.pid 2>/dev/null)" 2>/dev/null || true
    rm -f /tmp/dropbear_koreader.pid
  fi
  usleep 300000 2>/dev/null || sleep 1
  cd "$BASE" || exit 1
  LD_LIBRARY_PATH="$BASE/libs" nohup ./dropbear -E -R -p2222 -P "$PIDFILE" -n >>"$LOG" 2>&1 </dev/null &
  i=0
  while [ $i -lt 12 ]; do
    if is_running; then
      echo "$(date) SSH 已开启 port=2222" >> "$LOG"
      echo "on"
      return 0
    fi
    usleep 200000 2>/dev/null || sleep 1
    i=$((i+1))
  done
  echo "$(date) SSH 启动失败" >> "$LOG"
  echo "fail"
  return 1
}

stop_ssh() {
  if is_running; then
    kill "$(cat "$PIDFILE" 2>/dev/null)" 2>/dev/null || true
  fi
  rm -f "$PIDFILE"
  echo "$(date) SSH 已关闭" >> "$LOG"
  echo "off"
}

notify() {
  if [ -x "$BASE/fbink" ]; then
    if is_running; then msg="SSH: ON  (port 2222)"; else msg="SSH: OFF"; fi
    "$BASE/fbink" -q -m -p -y -3 -W DU "$msg" >/dev/null 2>&1 || true
  fi
}

case "$1" in
  notify) notify ;;
  on) start_ssh ;;
  off) stop_ssh ;;
  toggle) if is_running; then stop_ssh; else start_ssh; fi ;;
  status) if is_running; then echo on; else echo off; fi ;;
  *) if is_running; then echo "SSH 运行中 (端口 2222)"; else echo "SSH 已关闭"; fi ;;
esac
