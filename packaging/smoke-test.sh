#!/usr/bin/env bash
# Запускает Tishora в виртуальном X-сервере (Xvfb), проверяет, что окно
# открылось и приложение создало настройки по XDG-пути, и сохраняет скриншот.
#
# Использование: packaging/smoke-test.sh <бинарник> <каталог-вывода> [имя]
# Нужны: xvfb-run (xorg-server-xvfb), xwininfo (xorg-xwininfo), import (imagemagick).
set -euo pipefail

BIN="${1:?укажите путь к бинарнику Tishora}"
OUTDIR="${2:?укажите каталог для скриншота и логов}"
NAME="${3:-tishora}"
BIN="$(realpath "$BIN")"
mkdir -p "$OUTDIR"
OUTDIR="$(realpath "$OUTDIR")"
WORK="$(mktemp -d)"
trap 'rm -rf "$WORK"' EXIT

mkdir -p /tmp/.X11-unix 2>/dev/null || true
chmod 1777 /tmp/.X11-unix 2>/dev/null || true

export SMOKE_BIN="$BIN"
export SMOKE_WORK="$WORK"
export SMOKE_OUT="$OUTDIR/$NAME.png"
export SMOKE_LOG="$OUTDIR/$NAME.log"
export SMOKE_TREE="$OUTDIR/$NAME.xwininfo.txt"

xvfb-run -a -s "-screen 0 1400x900x24 -nolisten tcp" bash -c '
  set -u
  export LIBGL_ALWAYS_SOFTWARE=1
  export MESA_LOADER_DRIVER_OVERRIDE=llvmpipe
  export HOME="$SMOKE_WORK/home"
  export XDG_CONFIG_HOME="$HOME/.config"
  export XDG_DATA_HOME="$HOME/.local/share"
  export XDG_CACHE_HOME="$HOME/.cache"
  export XDG_RUNTIME_DIR="$SMOKE_WORK/run"
  mkdir -p "$HOME" "$XDG_RUNTIME_DIR"
  chmod 700 "$XDG_RUNTIME_DIR"
  "$SMOKE_BIN" > "$SMOKE_LOG" 2>&1 &
  APP=$!
  ok=0
  for i in 1 2 3 4 5 6 7 8 9 10 11 12; do
    sleep 1
    if ! kill -0 "$APP" 2>/dev/null; then
      echo "Tishora завершилась раньше времени (через ${i} с)"
      wait "$APP" || true
      break
    fi
    if [ "$i" -ge 7 ] && xwininfo -root -tree 2>/dev/null | grep -q "Tishora"; then
      ok=1
      break
    fi
  done
  echo "--- xwininfo -root -tree ---"
  xwininfo -root -tree > "$SMOKE_TREE" 2>&1 || true
  head -n 25 "$SMOKE_TREE" || true
  if [ "$ok" -eq 1 ]; then
    # Заставка длится 3,4 с — даём ей завершиться и интерфейсу отрисоваться.
    sleep 3
    import -window root "$SMOKE_OUT" 2>/dev/null || true
    kill "$APP" 2>/dev/null || true
    sleep 1
    kill -9 "$APP" 2>/dev/null || true
  else
    kill -9 "$APP" 2>/dev/null || true
  fi
  echo "--- журнал Tishora ---"
  cat "$SMOKE_LOG" 2>/dev/null || true
  if [ "$ok" -ne 1 ]; then
    exit 1
  fi
  if [ ! -s "$SMOKE_OUT" ]; then
    echo "скриншот не создан: $SMOKE_OUT"
    exit 1
  fi
  if [ ! -d "$XDG_CONFIG_HOME/tishora" ]; then
    echo "каталог настроек не создан: $XDG_CONFIG_HOME/tishora"
    exit 1
  fi
  echo "OK: окно Tishora открылось, настройки: $XDG_CONFIG_HOME/tishora"
'
