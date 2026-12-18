#!/usr/bin/env bash
# Install the GOG Master of Orion 3 under Wine and open the LAN port.
# Run on the Linux PC:   bash moo3-wine-setup.sh  [folder-with-installer]
# Safe to run again. Uses its own Wine prefix (~/.wine-moo3).
set -u

SRC="${1:-}"
PREFIX="$HOME/.wine-moo3"
GAME_DIR="$PREFIX/drive_c/GOG Games/Master of Orion 3"
PORT=25711

say() { printf '\n== %s\n' "$*"; }

# ---- 1. Find the installer ------------------------------------------------
if [ -z "$SRC" ]; then
  for d in "$HOME/Downloads" "$HOME/downloads" "$HOME/Download"; do
    ls "$d"/setup_master_of_orion*.exe >/dev/null 2>&1 && { SRC="$d"; break; }
  done
fi
if [ -z "$SRC" ]; then
  echo "Could not find setup_master_of_orion*.exe in ~/Downloads."
  echo "Run again with the folder that holds it:  bash $0 /path/to/folder"
  exit 1
fi
cd "$SRC" || exit 1
EXE=$(ls -1 setup_master_of_orion*.exe | head -n1)
BASE="${EXE%.exe}"
say "Installer: $SRC/$EXE"
echo "Files next to it:"; ls -l setup_master_of_orion* 2>/dev/null

BIN="$BASE-1.bin"
if [ ! -f "$BIN" ]; then
  CAND=$(ls -1 setup_master_of_orion*.bin 2>/dev/null | head -n1)
  if [ -n "$CAND" ]; then
    echo "The .bin is named '$CAND' but the installer looks for '$BIN'."
    echo "Renaming it so the names match."
    mv -n "$CAND" "$BIN"
  else
    echo "No .bin file found next to the .exe. Download the '-1.bin' part"
    echo "from GOG again into $SRC, then rerun this script."
    exit 1
  fi
fi
case "$(file -b "$BIN" 2>/dev/null)" in *HTML*|*text*) echo "WARNING: $BIN looks like a web page, not game data. Re-download it.";; esac

# ---- 2. Packages ------------------------------------------------------------
say "Installing helper packages (needs sudo)"
if command -v apt-get >/dev/null; then
  sudo dpkg --add-architecture i386 2>/dev/null
  sudo apt-get update -qq
  sudo apt-get install -y innoextract tcpdump winbind cabextract || true
elif command -v dnf >/dev/null; then
  sudo dnf install -y innoextract tcpdump samba-winbind-clients cabextract || true
elif command -v pacman >/dev/null; then
  sudo pacman -S --needed --noconfirm innoextract tcpdump samba cabextract || true
fi
command -v wine >/dev/null || { echo "Wine is not on PATH. Install wine first."; exit 1; }
wine --version

# ---- 3. Wine prefix (32-bit) ----------------------------------------------
export WINEPREFIX="$PREFIX" WINEARCH=win32 WINEDEBUG=-all
if [ ! -d "$PREFIX" ]; then
  say "Creating 32-bit Wine prefix at $PREFIX"
  wineboot -i >/dev/null 2>&1 || { echo "32-bit prefix failed (new Wine is WoW64-only); using default arch."; unset WINEARCH; rm -rf "$PREFIX"; wineboot -i >/dev/null 2>&1; }
fi

# ---- 4. Install the game ----------------------------------------------------
if [ -f "$GAME_DIR/moo3.exe" ]; then
  say "Game already installed at $GAME_DIR"
else
  say "Extracting the game with innoextract (no installer window)"
  if command -v innoextract >/dev/null && innoextract --gog -e -d "$GAME_DIR" "$EXE"; then
    # innoextract puts files in app/ (older GOG) or directly; flatten app/
    if [ -d "$GAME_DIR/app" ]; then cp -a "$GAME_DIR/app/." "$GAME_DIR/" && rm -rf "$GAME_DIR/app"; fi
  fi
  if [ ! -f "$GAME_DIR/moo3.exe" ]; then
    say "innoextract did not work; running the GOG installer under Wine."
    echo "Install to the default folder (C:\\GOG Games\\Master of Orion 3)."
    wine "./$EXE"
  fi
fi
[ -f "$GAME_DIR/moo3.exe" ] || { echo "moo3.exe not found after install. Check the output above."; exit 1; }

# Registry key the game reads (the GOG installer writes it; innoextract does not)
WINPATH='C:\GOG Games\Master of Orion 3'
wine reg add 'HKLM\Software\Infogrames\Master of Orion III' /v 'Program Location' /t REG_SZ /d "$WINPATH\\" /f >/dev/null 2>&1
wine reg add 'HKLM\Software\Infogrames\Master of Orion III' /v 'Version' /t REG_SZ /d '1.25' /f >/dev/null 2>&1

# Launcher
cat > "$HOME/moo3.sh" <<EOS
#!/usr/bin/env bash
export WINEPREFIX="$PREFIX"
cd "$GAME_DIR" && exec wine moo3.exe "\$@"
EOS
chmod +x "$HOME/moo3.sh"

# ---- 5. Firewall for LAN play ----------------------------------------------
say "Opening TCP and UDP port $PORT"
if command -v ufw >/dev/null && sudo ufw status | grep -q active; then
  sudo ufw allow $PORT/tcp; sudo ufw allow $PORT/udp
elif command -v firewall-cmd >/dev/null && sudo firewall-cmd --state >/dev/null 2>&1; then
  sudo firewall-cmd --add-port=$PORT/tcp --add-port=$PORT/udp --permanent && sudo firewall-cmd --reload
else
  echo "No active ufw/firewalld found; nothing to open."
fi

# ---- 6. Summary -----------------------------------------------------------
say "Done"
echo "Start the game:      ~/moo3.sh"
echo "This PC's LAN IP:    $(hostname -I 2>/dev/null | awk '{print $1}')"
echo "Capture for 2.12:    sudo tcpdump -i any -w ~/moo3-lan.pcap port $PORT"
