#!/usr/bin/env bash
#
# setup-ios.sh — 下载 sherpa-onnx iOS 预编译 xcframework 到 src-tauri/。
#
# 用法：  VERSION=2.0.4 ./src-tauri/setup-ios.sh
#
# 为什么需要它：Xcode 在跑构建脚本之前就会检查 bundle.iOS.frameworks 里列出的
# xcframework 是否存在；而 sherpa-onnx-sys 的 build.rs 要等到“Build Rust Code”
# 阶段才会下载，来不及。先跑一次这个脚本即可（幂等，已存在则跳过）。
#
set -e

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
VERSION="${VERSION:-2.0.4}"
DEST="$SCRIPT_DIR"
XCFRAMEWORK="$DEST/sherpa-onnx.xcframework"

if [ -d "$XCFRAMEWORK" ]; then
  echo "sherpa-onnx.xcframework already exists at $XCFRAMEWORK"
  exit 0
fi

URL="https://github.com/k2-fsa/sherpa-onnx/releases/download/xcframework/sherpa-onnx-v${VERSION}-ios-shared-onnxruntime-static.xcframework.zip"
echo "Downloading sherpa-onnx xcframework v${VERSION}..."
echo "  $URL"

TMPFILE="$(mktemp /tmp/sherpa-onnx-XXXXXX.zip)"
trap 'rm -f "$TMPFILE"' EXIT

curl --fail -L -o "$TMPFILE" "$URL"
unzip -q "$TMPFILE" -d "$DEST"

# 压缩包里可能是 SherpaOnnxC.xcframework，也可能是 build-ios/sherpa-onnx.xcframework
if [ -d "$DEST/SherpaOnnxC.xcframework" ] && [ ! -d "$XCFRAMEWORK" ]; then
  mv "$DEST/SherpaOnnxC.xcframework" "$XCFRAMEWORK"
fi
if [ ! -d "$XCFRAMEWORK" ] && [ -d "$DEST/build-ios/sherpa-onnx.xcframework" ]; then
  mv "$DEST/build-ios/sherpa-onnx.xcframework" "$XCFRAMEWORK"
fi

if [ ! -d "$XCFRAMEWORK" ]; then
  echo "ERROR: xcframework not found after unzip; check the archive layout" >&2
  exit 1
fi

echo "Installed sherpa-onnx.xcframework to $XCFRAMEWORK"
