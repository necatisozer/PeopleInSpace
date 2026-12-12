#!/usr/bin/env bash
# Builds the native library from `common` for every non-Rust platform and generates the
# bindings each one uses. Replaces the Gradle tasks of the KMP build (embedSwiftExportForXcode,
# the Android/JVM compilations of `common`, and packNuget for Windows).
#
#   ffi/build.sh                 everything this machine can build
#   ffi/build.sh android|apple|jvm|windows
#
# Runs on macOS, Linux and Windows (Git Bash). Apple outputs need macOS. Other OSes than the host
# are cross-compiled with cargo-zigbuild + zig; C# bindings need uniffi-bindgen-cs. Steps whose
# tool or host is missing are skipped with a message, never silently.
set -euo pipefail
cd "$(dirname "$0")/.."
[[ -f "$HOME/.cargo/env" ]] && . "$HOME/.cargo/env"

LIB=peopleinspace
what="${1:-all}"
want() { [[ "$what" == all || "$what" == "$1" ]]; }
have() { command -v "$1" >/dev/null 2>&1; }
skipped=()

case "$(uname -s)" in
  Darwin) host=macos; HOST_LIB="target/release/lib$LIB.dylib" ;;
  Linux) host=linux; HOST_LIB="target/release/lib$LIB.so" ;;
  MINGW* | MSYS* | CYGWIN*) host=windows; HOST_LIB="target/release/$LIB.dll" ;;
  *) echo "unsupported host $(uname -s)" >&2; exit 1 ;;
esac

# Bindings come from the metadata in a host build of the library. That build is not stripped:
# on Linux `strip = true` removes the symbol table that holds the UniFFI metadata ("No UniFFI
# metadata found"). The bindgen run rebuilds the same library, so it gets the same setting. The
# libraries the apps ship are built per target below and stay stripped.
unstripped() { CARGO_PROFILE_RELEASE_STRIP=false "$@"; }
unstripped cargo build --release -p ffi --lib
bindgen() { unstripped cargo run -q --release -p ffi --bin uniffi-bindgen -- generate --library "$HOST_LIB" "$@"; }
cross() { have cargo-zigbuild && have zig; }

if want android; then
  # Kotlin bytecode ran on every ABI; the Rust library has to be built for each of them.
  sdk="${ANDROID_HOME:-$HOME/Library/Android/sdk}"
  export ANDROID_NDK_HOME="${ANDROID_NDK_HOME:-${ANDROID_NDK_LATEST_HOME:-$(ls -d "$sdk/ndk/"* | sort -V | tail -1)}}"
  cargo ndk -t arm64-v8a -t armeabi-v7a -t x86_64 -t x86 \
    -o common-android/src/main/jniLibs build --release -p ffi --lib
  rm -rf common-kotlin/src/main/kotlin/uniffi
  bindgen --language kotlin --out-dir common-kotlin/src/main/kotlin --no-format
  python3 ffi/patch_kotlin_bindings.py common-kotlin/src/main/kotlin/uniffi/peopleinspace/peopleinspace.kt
fi

if want apple; then
  if [[ "$host" != macos ]]; then
    skipped+=("Apple XCFramework and Swift bindings (need macOS)")
  else
    # Match the apps' deployment targets, or the bundled SQLite is built for the SDK's.
    export IPHONEOS_DEPLOYMENT_TARGET=18.0 MACOSX_DEPLOYMENT_TARGET=13.3
    for t in aarch64-apple-ios aarch64-apple-ios-sim aarch64-apple-darwin x86_64-apple-darwin; do
      cargo build --release -p ffi --lib --target "$t"
    done
    mkdir -p target/universal-macos
    lipo -create -output "target/universal-macos/lib$LIB.a" \
      "target/aarch64-apple-darwin/release/lib$LIB.a" "target/x86_64-apple-darwin/release/lib$LIB.a"

    gen=target/swift-bindings
    rm -rf "$gen" && mkdir -p "$gen/headers"
    bindgen --language swift --out-dir "$gen"
    cp "$gen/PeopleInSpaceCoreFFI.h" "$gen/headers/"
    cp "$gen/PeopleInSpaceCoreFFI.modulemap" "$gen/headers/module.modulemap"

    out=PeopleInSpaceSwiftUI/RustCore
    rm -rf "$out" && mkdir -p "$out"
    xcodebuild -create-xcframework \
      -library "target/aarch64-apple-ios/release/lib$LIB.a" -headers "$gen/headers" \
      -library "target/aarch64-apple-ios-sim/release/lib$LIB.a" -headers "$gen/headers" \
      -library "target/universal-macos/lib$LIB.a" -headers "$gen/headers" \
      -output "$out/PeopleInSpaceCore.xcframework"
    cp "$gen/PeopleInSpaceCore.swift" "$out/"
  fi
fi

if want jvm; then
  # JNA looks for the library under <os>-<arch>/ on the classpath; the JVM ran on all of these.
  res=common-jvm/src/main/resources
  native() { # <rust target> <jna dir> <file name>, built with plain cargo
    cargo build --release -p ffi --lib --target "$1"
    mkdir -p "$res/$2" && cp "target/$1/release/$3" "$res/$2/"
  }
  zigged() { # same, cross-compiled
    cargo zigbuild --release -p ffi --lib --target "$1"
    mkdir -p "$res/$2" && cp "target/$1/release/$3" "$res/$2/"
  }
  others=()
  case "$host" in
    macos)
      export MACOSX_DEPLOYMENT_TARGET=13.3
      native aarch64-apple-darwin darwin-aarch64 "lib$LIB.dylib"
      native x86_64-apple-darwin darwin-x86-64 "lib$LIB.dylib"
      others=(x86_64-unknown-linux-gnu:linux-x86-64:lib$LIB.so aarch64-unknown-linux-gnu:linux-aarch64:lib$LIB.so
              x86_64-pc-windows-gnu:win32-x86-64:$LIB.dll) ;;
    linux)
      native x86_64-unknown-linux-gnu linux-x86-64 "lib$LIB.so"
      others=(aarch64-unknown-linux-gnu:linux-aarch64:lib$LIB.so x86_64-pc-windows-gnu:win32-x86-64:$LIB.dll) ;;
    windows)
      native x86_64-pc-windows-msvc win32-x86-64 "$LIB.dll"
      others=(x86_64-unknown-linux-gnu:linux-x86-64:lib$LIB.so aarch64-unknown-linux-gnu:linux-aarch64:lib$LIB.so) ;;
  esac
  if cross; then
    for t in "${others[@]}"; do IFS=: read -r triple dir file <<<"$t"; zigged "$triple" "$dir" "$file"; done
  else
    skipped+=("JVM natives for other OSes than this one (need cargo-zigbuild and zig)")
  fi
fi

if want windows; then
  out=windows/WinUiApp/RustCore
  mkdir -p "$out"
  if [[ "$host" == windows ]]; then
    cargo build --release -p ffi --lib --target x86_64-pc-windows-msvc
    cp "target/x86_64-pc-windows-msvc/release/$LIB.dll" "$out/"
  elif cross; then
    cargo zigbuild --release -p ffi --lib --target x86_64-pc-windows-gnu
    cp "target/x86_64-pc-windows-gnu/release/$LIB.dll" "$out/"
  else
    skipped+=("Windows DLL (needs Windows, or cargo-zigbuild and zig)")
  fi
  if have uniffi-bindgen-cs; then
    uniffi-bindgen-cs --library "$HOST_LIB" --out-dir "$out" --config common/uniffi.toml
    # Mark it generated, so the app's Nullable + TreatWarningsAsErrors settings do not apply to it.
    { printf '// <auto-generated/>\n#pragma warning disable\n'; cat "$out/peopleinspace.cs"; } > "$out/peopleinspace.cs.tmp"
    mv "$out/peopleinspace.cs.tmp" "$out/peopleinspace.cs"
  else
    skipped+=("C# bindings (need uniffi-bindgen-cs v0.12.1+v0.32.2)")
  fi
fi

if ((${#skipped[@]})); then
  printf 'SKIPPED: %s\n' "${skipped[@]}" >&2
fi
