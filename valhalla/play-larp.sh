#!/bin/bash
# Play with larp, the second runtime: a VIctory fork in larp/ (built by valhalla/build.sh larp).
#   valhalla/play-larp.sh                              the settings of larp's own menu (F10), else larp's defaults
#   XOUT=2560x1440 valhalla/play-larp.sh               output size: 3840x2160, 2560x1440, 1920x1080, 1664x936, 1280x720
#   UPSCALER=fsr MODE=quality valhalla/play-larp.sh    AMD FSR 4 (MODE: quality, balanced, performance, ultra or 0.33-1)
#   UPSCALER=fsr FG=2x valhalla/play-larp.sh           plus AMD frame generation (FG=off turns it off)
#   LARP_PERF_OVERLAY=1 valhalla/play-larp.sh          the performance panel from the start (F9 shows and hides it)
#   CONSOLE=series-s valhalla/play-larp.sh             Series S profile
# Ray tracing is always on in larp: it builds the card's own ray-tracing structures.
# Unattended runs: SECS=<seconds> (time limit), SAVES=<folder> (another save folder), LOG=<file>.
# Any other LARP_* variable can be put in front as well. Quit by closing the window; the script then stops the wineserver.
#
# Everything lives in VALHALLA_HOME (default: valhalla-xmem-home beside this repository), never in the source tree
# (docs/asset-policy.md): larp/ (bin, prefix, saves, caches), dlls/, drivers/vkd3d, logs/larp.log, game-dir.txt.
# The first start copies Valhalla-xmem's saves (data/saves) to larp/saves; larp plays that copy from then on.
set -u
REPO="$(cd "$(dirname "$(readlink -f "$0")")/.." && pwd)"
H="${VALHALLA_HOME:-$(dirname "$REPO")/valhalla-xmem-home}"
case "$(readlink -f "$H")/" in "$REPO"/*) echo "VALHALLA_HOME must be outside the source tree"; exit 1;; esac
mkdir -p "$H"
H="$(cd "$H" && pwd)"
L="$H/larp"
[ -z "${GAME:-}" ] && [ -s "$H/game-dir.txt" ] && GAME="$(head -1 "$H/game-dir.txt")"
if [ -z "${GAME:-}" ] || [ ! -f "$GAME/${GAME_EXE:-game.exe}" ]; then
  echo "Title not found: put the path of its folder in $H/game-dir.txt (or GAME=...)"; exit 1
fi
WINE_BIN="${WINE_BIN:-/usr/bin/wine}" WINESERVER_BIN="${WINESERVER_BIN:-/usr/bin/wineserver}"
for t in "$WINE_BIN" "$WINESERVER_BIN"; do [ -x "$t" ] || { echo "$t is missing: install Wine (tested: 11.23)"; exit 1; }; done
[ -f "$H/drivers/vkd3d/d3d12core.dll" ] || { echo "No vkd3d-proton yet: valhalla/build.sh drivers"; exit 1; }
EXE="${EXE:-$L/bin/larp.exe}"
[ -f "$EXE" ] || { echo "larp is not built yet: valhalla/build.sh larp"; exit 1; }
for f in dxgi.dll d3dcompiler_47.dll dxil.dll; do
  [ -f "$H/dlls/$f" ] || { echo "$H/dlls/$f is missing (README: Third-party DLLs)"; exit 1; }
done
win() { printf 'Z:%s' "${1//\//\\}"; }
if pgrep -f '[l]arp\.exe run|[v]ictory\.exe run' >/dev/null; then echo "The game is running already."; exit 1; fi

# Wine with a prefix of larp's own. The system's RADV (larp needs no patched driver; tested: Mesa 26.3.1).
export WINESERVER="$WINESERVER_BIN"
export WINEPREFIX="${PREFIX:-$L/prefix}" WINEDEBUG="${WINEDEBUG:--all}" WINEFSYNC=1 GLIBC_TUNABLES=glibc.pthread.rseq=0
export WINEDLLOVERRIDES='mmdevapi=b;d3d12,d3d12core,dxgi=n;d3dcompiler_47,dxil=n,b;winemenubuilder.exe=d'
mkdir -p "$L/cache" "$L/mesa-cache" "$L/vkd3d-cache" "$H/logs"
export MESA_SHADER_CACHE_DIR="$L/mesa-cache" MESA_SHADER_CACHE_MAX_SIZE="${MESA_SHADER_CACHE_MAX_SIZE:-16G}"
export VKD3D_SHADER_CACHE_PATH="$L/vkd3d-cache" DISABLE_LSFGVK=1
if [ ! -f "$WINEPREFIX/system.reg" ]; then
  echo "Making a Wine prefix for larp (once, about a minute) ..."
  mkdir -p "$WINEPREFIX"
  WINEDLLOVERRIDES='mscoree,mshtml=d;winemenubuilder.exe=d' "$WINE_BIN" wineboot -u >/dev/null 2>&1
  "$WINE_BIN" reg add 'HKLM\System\CurrentControlSet\Services\winebus' /v DisableHidraw /t REG_DWORD /d 1 /f >/dev/null 2>&1
  "$WINESERVER_BIN" -w
fi
# vkd3d-proton and DXVK's dxgi in the prefix, Microsoft's shader compiler beside the program.
S="$WINEPREFIX/drive_c/windows/system32"
for f in d3d12.dll d3d12core.dll; do cmp -s "$H/drivers/vkd3d/$f" "$S/$f" || cp "$H/drivers/vkd3d/$f" "$S/$f"; done
cmp -s "$H/dlls/dxgi.dll" "$S/dxgi.dll" || cp "$H/dlls/dxgi.dll" "$S/dxgi.dll"
for f in d3dcompiler_47.dll dxil.dll; do cmp -s "$H/dlls/$f" "$L/bin/$f" || cp "$H/dlls/$f" "$L/bin/$f"; done
# FSR 4: AMD's driver part and Proton's bridge to it in the prefix, as in play.sh; without them FSR 3.1 runs.
if [ -f "$H/dlls/fsr4/amdxc64.dll" ] && [ -f "$H/dlls/fsr4/amdxcffx64.dll" ]; then
  for f in amdxc64.dll amdxcffx64.dll; do cmp -s "$H/dlls/fsr4/$f" "$S/$f" || cp "$H/dlls/fsr4/$f" "$S/$f"; done
  export FSR4_UPGRADE=1
fi
if [ "${UPSCALER:-}" = fsr ] && [ ! -f "$H/dlls/fidelityfx/amd_fidelityfx_loader_dx12.dll" ]; then
  echo "FSR in larp needs $H/dlls/fidelityfx/amd_fidelityfx_loader_dx12.dll (README: Third-party DLLs)"; exit 1
fi

# Saves: larp's copy of Valhalla-xmem's (the original stays untouched).
SAVES="${SAVES:-$L/saves}"
if [ ! -d "$SAVES" ] && [ "$SAVES" = "$L/saves" ] && [ -d "$H/data/saves" ]; then
  cp -a "$H/data/saves" "$L/saves.new" && mv "$L/saves.new" "$SAVES" && echo "Copied $H/data/saves to $SAVES for larp."
fi
mkdir -p "$SAVES"

# larp: paths, picture, input. Only what is set here overrides larp's menu (F10, settings.ini in the save folder).
export LARP_CACHE_DIR="$(win "$L/cache")" LARP_DATA_DIR="$(win "$SAVES")"
export LARP_FSR_PATH="$(win "$H/dlls/fidelityfx")" LARP_DXIL="$(win "$H/dlls/dxil.dll")" LARP_SDL_PATH="$(win "$H/dlls")"
[ -f "$H/dlls/SDL3.dll" ] || echo "No $H/dlls/SDL3.dll: controllers will not be seen (README: Third-party DLLs)"
# Replacement shaders: none come with this repository (larp's are made from the title's shaders). A folder of them
# in $L/shader-replace is used; otherwise larp runs the translation of every program.
if [ -z "${LARP_SHADER_REPLACE:-}" ]; then
  if [ -d "$L/shader-replace" ]; then R="$L/shader-replace"; else R="$L/no-shader-replace"; mkdir -p "$R"; fi
  export LARP_SHADER_REPLACE="$(win "$R")"
fi
# The view heap of the size larp's replacement shaders were made for (1,000,000 views); with the larger heap the
# device offers on AMD under vkd3d-proton they read the wrong descriptors and the lighting goes black.
export LARP_PORTABLE_VIEWS="${LARP_PORTABLE_VIEWS:-1}"
export LARP_FRAME_RATE="${LARP_FRAME_RATE:-60}"
[ -n "${XOUT:-}" ] && export LARP_RESOLUTION="$XOUT"
[ -n "${UPSCALER:-}" ] && export LARP_UPSCALER="$UPSCALER"
# LARP_UPSCALER_SCALE takes a number (0.33 to 1): the steps of larp's menu.
case "${MODE:-}" in
  "") ;; quality) export LARP_UPSCALER_SCALE=0.6667;; balanced) export LARP_UPSCALER_SCALE=0.58;;
  performance) export LARP_UPSCALER_SCALE=0.5;; ultra) export LARP_UPSCALER_SCALE=0.3333;; *) export LARP_UPSCALER_SCALE="$MODE";;
esac
[ -n "${FG:-}" ] && export LARP_FRAME_GENERATION="$FG"
[ -n "${FG:-}" ] && [ "$FG" != off ] && export LARP_FRAME_GENERATOR=fsr
# Mouse and keyboard as on a PC: a click into the window captures the mouse, Esc/P frees it (LARP_KBM_PC=0: larp's own).
export LARP_KBM_PC="${LARP_KBM_PC:-1}"

run=("$WINE_BIN" "$EXE" run "$(win "$GAME/${GAME_EXE:-game.exe}")" --execute --console "${CONSOLE:-series-x}" -- -skipToIIS)
[ -n "${SECS:-}" ] && run=(timeout "$SECS" "${run[@]}")
LOG="${LOG:-$H/logs/larp.log}"
cd "$(dirname "$EXE")"
"${run[@]}" 2>&1 | sed -u 's/\x1b\[[0-9;]*m//g' > "$LOG"
rc=${PIPESTATUS[0]}
# Nothing of the game is left running.
sleep 2; pkill -f '[l]arp\.exe run' 2>/dev/null; "$WINESERVER_BIN" -k 2>/dev/null; sleep 2; pkill -9 -f '[l]arp\.exe run' 2>/dev/null
echo "exit $rc" >> "$LOG"
exit $rc
