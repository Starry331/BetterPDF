#!/bin/bash
# Android 10+ arm64. Reuse the desktop's pinned source and the shared Rust mobile core.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT="$PWD"
NDK="${ANDROID_NDK_HOME:-$ROOT/work/android/ndk/android-ndk-r28c}"
case "$(uname)" in Darwin) host=darwin;; Linux) host=linux;; *) exit 2;; esac
BIN="$NDK/toolchains/llvm/prebuilt/$host-x86_64/bin"
CC="$BIN/aarch64-linux-android29-clang"
CXX="$CC++"
AR="$BIN/llvm-ar"
test -x "$CC"
export BPDF_MUPDF_ROOT="$(python3 - <<'PY'
import hashlib,json,subprocess
from pathlib import Path
s=json.load(open('scripts/native-sources.json'))[0]
f=Path('work/runtime-sources')/s['archive']
if hashlib.sha256(f.read_bytes()).hexdigest()!=s['sha256']:raise ValueError('Invalid MuPDF source')
out=Path('work/mobile-build')
out.mkdir(exist_ok=True,parents=True)
if not (out/s['directory']).is_dir():subprocess.run(['tar','-xzf',f,'-C',out],check=True)
print((out/s['directory']).resolve())
PY
)"
test -d "$BPDF_MUPDF_ROOT/include"
export BPDF_MUPDF_LIB="$BPDF_MUPDF_ROOT/build/android-arm64"
make -C "$BPDF_MUPDF_ROOT" -j6 OS=Linux build=release OUT=build/android-arm64 \
 CC="$CC" CXX="$CXX" AR="$AR" RANLIB="$BIN/llvm-ranlib" \
 HAVE_OBJCOPY=no HAVE_X11=no HAVE_GLUT=no HAVE_LIBCRYPTO=no USE_SYSTEM_LIBS=no \
 USE_TESSERACT=yes USE_LIBARCHIVE=no USE_CURL=no \
 XCFLAGS='-DFZ_ENABLE_JS=0 -fPIC -ffunction-sections -fdata-sections' libs
export CC_aarch64_linux_android="$CC" AR_aarch64_linux_android="$AR" CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER="$CC"
cargo build --locked --manifest-path mobile/Cargo.toml --target aarch64-linux-android --release
mkdir -p work/android/lib/arm64-v8a
"$CXX" -shared -static-libstdc++ -O2 -fPIC -Wl,-z,defs,-z,max-page-size=16384,--gc-sections,--exclude-libs,ALL -Wl,-soname,libbetterpdf.so \
 mobile/android/Bridge.cpp mobile/target/aarch64-linux-android/release/libbpdf_mobile.a \
 -lm -lz -llog -ldl -landroid -o work/android/lib/arm64-v8a/libbetterpdf.so
"$BIN/llvm-strip" --strip-unneeded work/android/lib/arm64-v8a/libbetterpdf.so
