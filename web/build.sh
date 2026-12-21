#!/usr/bin/env bash
# Builds the browser version of HALLWAYS (WebAssembly + WebGL2).
# usage: web/build.sh VERSION [lowend]
#   → dist/hallways-VERSION-web.zip         (index.html at the top: upload it as a web game)
#   → dist/hallways-VERSION-web-lowend.zip  (with "lowend": smaller textures, low-end tweaks)
# Needs: rustup target add wasm32-unknown-unknown; cargo install wasm-bindgen-cli
#        (the same version as wasm-bindgen in Cargo.lock); wasm-opt (binaryen) is used if found.
set -euo pipefail
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
VERSION="${1:?usage: web/build.sh VERSION [lowend]}"
EDITION="${2:-}"
TARGET_DIR="${CARGO_TARGET_DIR:-$ROOT/target}"
PY="$(command -v python3 || command -v python)"
cd "$ROOT"

cargo build --profile web --target wasm32-unknown-unknown --bin hallways
STAGE="$(mktemp -d)"
OUT="$ROOT/dist"; mkdir -p "$OUT"
wasm-bindgen --target web --no-typescript --out-name hallways --out-dir "$STAGE" "$TARGET_DIR/wasm32-unknown-unknown/web/hallways.wasm"
"$PY" web/strip_names.py "$STAGE/hallways_bg.wasm"
# wasm-opt shrinks it a little more. Only binaryen 123 or newer: older ones (Ubuntu's 108, for one)
# break wasm-bindgen's reference table and the game stops at startup.
OPT="${WASM_OPT:-wasm-opt}"
OPTV="$("$OPT" --version 2>/dev/null | grep -oE 'version [0-9]+' | grep -oE '[0-9]+' || echo 0)"
if [ "${OPTV:-0}" -lt 123 ]; then
  echo "skipping wasm-opt (need binaryen 123 or newer, found: ${OPTV:-none})"
else
  "$OPT" -O2 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext --enable-mutable-globals \
    --enable-reference-types --enable-multivalue \
    "$STAGE/hallways_bg.wasm" -o "$STAGE/hallways_bg.opt.wasm" && mv "$STAGE/hallways_bg.opt.wasm" "$STAGE/hallways_bg.wasm" \
    || echo "wasm-opt couldn't shrink it (an older binaryen?): keeping wasm-bindgen's file"
fi
cp web/index.html "$STAGE/index.html"
cp packaging/linux/hallways.png "$STAGE/icon.png"
cp -rL assets "$STAGE/assets"
# folders kept only for people adding their own songs on a computer
find "$STAGE/assets/music" -name 'PUT_YOUR_SONG_HERE.txt' -delete

# Browsers keep a copy of every texture in the game's memory (4 GB at most, much less on phones):
# 512 px textures in the browser version (computers keep 1024), 256 px in the low-end one.
NAME="hallways-${VERSION}-web"
"$PY" -m pip install --quiet pillow
if [ "$EDITION" = lowend ]; then
  "$PY" packaging/lowend/shrink.py "$STAGE/assets" 256
  # the page turns the low-end tweaks on (the browser version can't see the LOWEND file)
  sed -i 's|<html lang="en">|<html lang="en" data-lowend>|' "$STAGE/index.html"
  NAME="${NAME}-lowend"
else
  "$PY" packaging/lowend/shrink.py "$STAGE/assets" 512
fi
rm -f "$STAGE/assets/LOWEND"
rm -f "$OUT/$NAME.zip"
# Stored (not compressed) and without extra fields: a website can then serve each file straight
# out of the .zip (YusufzaiTube does). The web server compresses it on the way anyway.
(cd "$STAGE" && zip -qr -0 -X "$OUT/$NAME.zip" index.html icon.png hallways.js hallways_bg.wasm assets)
rm -rf "$STAGE"
ls -l "$OUT/$NAME.zip"
