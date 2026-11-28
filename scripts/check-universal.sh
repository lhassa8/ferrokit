#!/bin/sh
# A universal app's Intel half starts. Packages the `media` example (it
# links AVFoundation, and so Swift's CoreMedia library) for both
# architectures, checks each half was built for macOS 15 and loads no Swift
# library by @rpath, then starts the Intel half (natively on an Intel Mac,
# through Rosetta on Apple silicon) and sees it still running after three
# seconds. Built for Rust's Intel default, macOS 10.12, the linker loaded
# Swift's libraries by @rpath and the Intel half stopped at launch: Rowboat
# 1.0 and 1.1 in the App Store did.
set -u
cd "$(dirname "$0")/.."
if ! rustup target list --installed 2>/dev/null | grep -qx x86_64-apple-darwin; then
  echo "[check] universal-intel SKIP the Rust target x86_64-apple-darwin isn't installed"
  exit 0
fi
out=$(mktemp -d)
scripts/package-app.sh -p ferrokit --example media --name "Media Universal" --id dev.ferrokit.media-universal --universal --out "$out" >"$out/package.log" 2>&1 || {
  tail -20 "$out/package.log"
  echo "[check] universal-intel FAIL packaging failed"
  exit 1
}
bin="$out/Media Universal.app/Contents/MacOS/media"
failed=0
for a in x86_64 arm64; do
  minos=$(otool -arch $a -l "$bin" | awk '/LC_BUILD_VERSION/{b=1} b&&/minos/{print $2; exit}')
  rpath=$(otool -arch $a -L "$bin" | grep -c '@rpath/libswift')
  # (Without AVFoundation, it would test nothing.)
  av=$(otool -arch $a -L "$bin" | grep -c 'AVFoundation.framework')
  if [ "$minos" = 15.0 ] && [ "$rpath" = 0 ] && [ "$av" -gt 0 ]; then
    echo "[check] universal-$a PASS built for macOS $minos, links AVFoundation, no Swift library by @rpath"
  else
    echo "[check] universal-$a FAIL built for macOS $minos, links AVFoundation $av, $rpath Swift libraries by @rpath"
    failed=$((failed + 1))
  fi
done
run=
if [ "$(uname -m)" = x86_64 ]; then
  run=
elif [ -e /Library/Apple/usr/libexec/oah/libRosettaRuntime ]; then
  run="arch -x86_64"
else
  echo "[check] universal-intel-starts SKIP no Rosetta to start the Intel half"
  rm -rf "$out"
  exit $((failed > 0))
fi
$run "$bin" >"$out/run.log" 2>&1 &
pid=$!
sleep 3
if kill -0 $pid 2>/dev/null; then
  kill $pid
  wait $pid 2>/dev/null
  echo "[check] universal-intel-starts PASS the Intel half was still running after 3 s"
else
  wait $pid
  echo "[check] universal-intel-starts FAIL the Intel half stopped (exit $?): $(head -2 "$out/run.log" | tr '\n' ' ')"
  failed=$((failed + 1))
fi
rm -rf "$out"
exit $((failed > 0))
