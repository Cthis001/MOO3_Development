#!/bin/bash
# Drive an extra, independent copy of the original MOO3 and of the port for visual QA.
# Each game gets its own Wine prefix and its own invisible screen, so copies run side by
# side with each other and with the first copy (prefix ~/.wine-moo3 on the real screen :0),
# which this script never touches. See qa-copies.md.
#
#   [COPY=b] qa_copy.sh setup                     make this copy's prefixes from the first copy's
#   [COPY=b] qa_copy.sh start orig|port [args]    start the game (closing this copy's old run)
#   [COPY=b] qa_copy.sh shot  orig|port out.png   picture of the game, 800x600
#   [COPY=b] qa_copy.sh click orig|port x,y[,wait[,button]] ...
#   [COPY=b] qa_copy.sh move  orig|port x,y       hover
#   [COPY=b] qa_copy.sh key   orig|port KEY ...   xdotool key names: Escape, Return, a, ctrl+s
#   [COPY=b] qa_copy.sh menu  orig                skip the intro, stop on the main menu
#   [COPY=b] qa_copy.sh status | stop [orig|port]
#
# Coordinates are the original's 800x600 for both games. FULL=1 makes shot, click and move
# use the port's own window pixels (1280x800). Use it for movies: without it a picture of the
# port has only the window's middle 1066 pixels, so a movie loses both sides.
# PORT_EXE=/path/moo3-client.exe picks the port build for `start port`.
set -u
COPY=${COPY:-b}
[[ $COPY =~ ^[b-e]$ ]] || { echo "COPY must be b, c, d or e" >&2; exit 2; }
i=$(( $(printf %d "'$COPY") - 98 ))
cmd=${1:-help}; kind=${2:-}
GAME="drive_c/GOG Games/Master of Orion 3"
PO=$HOME/.wine-moo3-$COPY PP=$HOME/.wine-moo3-port64-$COPY
RUN=$HOME/moo3-qa-$COPY
PY=$HOME/qa-venv/bin/python
[ -x "$PY" ] || PY=python3
die() { echo "$*" >&2; exit 1; }

pick() {
  case $kind in
    orig) export DISPLAY=:$((101 + 2 * i)) WINEPREFIX=$PO; NAME='^Default - Wine desktop$' ;;
    port) export DISPLAY=:$((102 + 2 * i)) WINEPREFIX=$PP; NAME='Master of Orion 3 \(rewrite\)' ;;
    *) die "say orig or port" ;;
  esac
  export WINEDEBUG=-all
  # the invisible screen has no DRI3, which the graphics card's Vulkan driver needs: draw on the processor
  [ "$kind" = port ] && export VK_DRIVER_FILES=$(ls /usr/share/vulkan/icd.d/lvp_icd*.json | paste -sd:)
}
screen() {
  xdpyinfo >/dev/null 2>&1 && return
  mkdir -p "$RUN"
  setsid Xvfb "$DISPLAY" -screen 0 1600x900x24 -nolisten tcp >"$RUN/xvfb-$kind.log" 2>&1 </dev/null &
  echo $! >"$RUN/xvfb-$kind.pid"
  for _ in $(seq 40); do xdpyinfo >/dev/null 2>&1 && break; sleep .25; done
  xdpyinfo >/dev/null 2>&1 && { manager; return; }
  die "screen $DISPLAY did not start, see $RUN/xvfb-$kind.log"
}
manager() { # keys reach the games only through a window manager; its helpers stay private to this copy
  mkdir -p -m 700 "$RUN/run-$kind"
  XDG_RUNTIME_DIR=$RUN/run-$kind GIO_USE_VFS=local GVFS_DISABLE_FUSE=1 NO_AT_BRIDGE=1 \
    setsid dbus-run-session -- xfwm4 --compositor=off >"$RUN/wm-$kind.log" 2>&1 </dev/null &
  for _ in $(seq 40); do xprop -root _NET_SUPPORTING_WM_CHECK 2>/dev/null | grep -q '#' && return; sleep .25; done
  die "window manager did not start on $DISPLAY, see $RUN/wm-$kind.log"
}
win() {
  W=$(xdotool search --onlyvisible --name "$NAME" 2>/dev/null | head -1)
  [ -n "$W" ] || die "no $kind window on $DISPLAY (copy $COPY)"
  eval "$(xwininfo -id "$W" | awk '/Absolute upper-left X/{print "OX="$4} /Absolute upper-left Y/{print "OY="$4}')"
}
scr() { # x y -> screen X Y
  if [ "$kind" = port ] && [ -z "${FULL:-}" ]; then X=$((OX + 107 + $1 * 4 / 3)) Y=$((OY + $2 * 4 / 3))
  else X=$((OX + $1)) Y=$((OY + $2)); fi
}
click() { # x y wait button: the original ignores instant clicks, so move, rest, press, hold, release
  scr "$1" "$2"
  xdotool mousemove $((X - 5)) $((Y - 3)); sleep .2; xdotool mousemove $X $Y; sleep .4
  xdotool mousedown "${4:-1}"; sleep .15; xdotool mouseup "${4:-1}"; sleep "${3:-1.5}"
}
grab() { # out
  OX=$OX OY=$OY KIND=$kind FULL=${FULL:-} "$PY" - "$1" <<'P'
import os, sys
from PIL import Image, ImageGrab
x, y, port, full = int(os.environ["OX"]), int(os.environ["OY"]), os.environ["KIND"] == "port", os.environ["FULL"]
if not port: box = (x, y, x + 800, y + 600)
elif full: box = (x, y, x + 1280, y + 800)
else: box = (x + 107, y, x + 1173, y + 800)
im = ImageGrab.grab(bbox=box, xdisplay=os.environ["DISPLAY"])
if port and not full: im = im.resize((800, 600), Image.LANCZOS)
im.save(sys.argv[1])
P
}
on_menu() { # the small white v1.2.5 label at the bottom left, the same in two pictures (the intro moves)
  "$PY" -c "
from PIL import ImageGrab
import time
def g(): return ImageGrab.grab(bbox=($OX,$OY+585,$OX+60,$OY+600),xdisplay='$DISPLAY').convert('L').point(lambda v: 255*(v>180))
a=g(); time.sleep(.7); n=a.histogram()[255]
raise SystemExit(not (8<=n<=200 and a.tobytes()==g().tobytes()))"
}

case $cmd in
  setup)
    [ -e "$PO" ] || [ -e "$PP" ] && die "$PO or $PP exists already"
    # a prefix copied while its game runs can be half-written
    for s in $(pgrep -x wineserver) $(pgrep -f 'moo3\.exe|moo3-client\.exe'); do
      p=$(tr '\0' '\n' <"/proc/$s/environ" 2>/dev/null | sed -n 's/^WINEPREFIX=//p')
      [ "$p" = "$HOME/.wine-moo3" ] || [ "$p" = "$HOME/.wine-moo3-port64" ] && die "close the first copy's games first"
    done
    cp -a --reflink=auto "$HOME/.wine-moo3" "$PO" && cp -a --reflink=auto "$HOME/.wine-moo3-port64" "$PP" || die "copy failed"
    # Wine links Desktop, Documents, ... to the shared home folder: give the copy its own
    find "$PO/drive_c/users" "$PP/drive_c/users" -type l -lname "$HOME/*" | while read -r l; do rm "$l" && mkdir "$l"; done
    echo "copy $COPY ready: $PO $PP" ;;
  start)
    pick; shift 2; [ -d "$WINEPREFIX" ] || die "no $WINEPREFIX: run setup first"
    mkdir -p "$RUN"; screen; wineserver -k; wineserver -w
    if [ "$kind" = orig ]; then
      # its own name, so kill commands meant for the first copy's moo3.exe leave it alone
      cd "$PO/$GAME" && cp -u moo3.exe "moo3orig$COPY.exe" || exit 1
      setsid wine "./moo3orig$COPY.exe" "$@" >"$RUN/orig.log" 2>&1 </dev/null &
    else
      exe=${PORT_EXE:-$(ls -t "$HOME"/moo3-port-test/build-*/moo3-client.exe | head -1)}
      # its own name, so the first copy's `pkill -f moo3-client.exe` leaves it alone
      cp "$exe" "$RUN/moo3-port-$COPY.exe" || exit 1; echo "port build: $exe"
      cd "$RUN" || exit 1
      setsid wine "./moo3-port-$COPY.exe" --install "Z:${PO//\//\\}\\drive_c\\GOG Games\\Master of Orion 3" "$@" >"$RUN/port.log" 2>&1 </dev/null &
    fi
    for _ in $(seq 60); do xdotool search --onlyvisible --name "$NAME" >/dev/null 2>&1 && { win; echo "$kind of copy $COPY is up on $DISPLAY, window $W at $OX,$OY"; exit 0; }; sleep .5; done
    die "no window after 30 s, see $RUN/$kind.log" ;;
  menu)
    pick; [ "$kind" = orig ] || die "for the port use: start port --menu"
    for _ in $(seq 20); do win; on_menu && { sleep 2; exit 0; }; xdotool windowactivate "$W"; xdotool key Escape; sleep 2; done
    die "main menu not reached" ;;
  shot) pick; win; grab "${3:?out.png}" ;;
  click) pick; win; shift 2; xdotool windowactivate "$W"
    for s in "$@"; do IFS=, read -r x y w b <<<"$s"; click "$x" "$y" "${w:-1.5}" "${b:-1}"; done ;;
  move) pick; win; IFS=, read -r x y <<<"$3"; scr "$x" "$y"; xdotool mousemove $((X - 5)) $((Y - 3)); sleep .1; xdotool mousemove $X $Y ;;
  key) pick; win; shift 2; xdotool windowactivate "$W"; for k in "$@"; do xdotool key "$k"; sleep .5; done ;;
  status)
    for kind in orig port; do pick; w=$(xdotool search --onlyvisible --name "$NAME" 2>/dev/null | head -1); echo "$COPY $kind $DISPLAY ${w:+running, window $w}"; done ;;
  stop)
    for kind in ${2:-orig port}; do pick
      [ -d "$WINEPREFIX" ] && wineserver -k
      f=$RUN/xvfb-$kind.pid
      [ -f "$f" ] && p=$(cat "$f") && grep -qz "^$DISPLAY$" "/proc/$p/cmdline" 2>/dev/null && kill "$p"
      rm -f "$f"
    done; exit 0 ;;
  *) sed -n '2,23p' "$0" ;;
esac
