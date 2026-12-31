#!/usr/bin/env bash
# Собирает Rust-core (core/jni) под Android и кладёт .so библиотеки в app/src/main/jniLibs.
# Зависимости:
#   rustup target add aarch64-linux-android x86_64-linux-android
#   Android NDK r27+ (sdkmanager "ndk;27.2.12479018")
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
ANDROID_DIR="$(dirname "$SCRIPT_DIR")"
JNI_DIR="$ANDROID_DIR/../core/jni"
OUT_DIR="$ANDROID_DIR/app/src/main/jniLibs"

missing=0

# Верхнеуровневые проверки (cargo, rustup-таргеты) выполняет build_android.sh.
# При прямом запуске build-core.sh проверяем их сами.
if [ "${NMSG_CORE_CHECK:-0}" != "1" ]; then
    if ! command -v cargo &> /dev/null; then
        echo "cargo не найден, установите Rust (https://rustup.rs)" >&2
        missing=1
    fi

    if command -v rustup &> /dev/null; then
        for target in aarch64-linux-android x86_64-linux-android; do
            if ! rustup target list --installed | grep -q "^$target$"; then
                echo "Rust-таргет $target не установлен. Выполните: rustup target add $target" >&2
                missing=1
            fi
        done
    else
        echo "rustup не найден. Убедитесь, что установлены таргеты: aarch64-linux-android, x86_64-linux-android" >&2
        missing=1
    fi
fi

# Проверки, специфичные для build-core.sh (их build_android.sh не делает)
if [ ! -f "$JNI_DIR/Cargo.toml" ]; then
    echo "Cargo.toml не найден: $JNI_DIR/Cargo.toml" >&2
    missing=1
fi

SDK="${ANDROID_HOME:-${ANDROID_SDK_ROOT:-$HOME/Android/Sdk}}"
NDK="${ANDROID_NDK_HOME:-${ANDROID_NDK_ROOT:-}}"
if [ -z "$NDK" ]; then
    NDK="$(find "$SDK/ndk" -maxdepth 1 -mindepth 1 -type d 2>/dev/null | sort -V | tail -1 || true)"
fi
if [ -z "$NDK" ] || [ ! -d "$NDK" ]; then
    echo "NDK не найден. Установите NDK (sdkmanager 'ndk;27.2.12479018') или задайте ANDROID_NDK_HOME." >&2
    missing=1
fi

HOST_TAG="linux-x86_64"
case "$(uname -s)" in
  Darwin) HOST_TAG="darwin-x86_64" ;;
esac

TOOLCHAIN="$NDK/toolchains/llvm/prebuilt/$HOST_TAG/bin"
API=26

if [ "$missing" -eq 0 ]; then
    for clang in "aarch64-linux-android${API}-clang" "x86_64-linux-android${API}-clang"; do
        if [ ! -x "$TOOLCHAIN/$clang" ]; then
            echo "Компилятор не найден: $TOOLCHAIN/$clang" >&2
            missing=1
        fi
    done
    if [ ! -x "$TOOLCHAIN/llvm-ar" ]; then
        echo "llvm-ar не найден: $TOOLCHAIN/llvm-ar" >&2
        missing=1
    fi
fi

if [ "$missing" -eq 1 ]; then
    echo "Сборка прервана: не хватает зависимостей." >&2
    exit 1
fi

build() {
  local target="$1" abi="$2" clang="$3"
  local cargo_env
  cargo_env="CARGO_TARGET_$(echo "$target" | tr '[:lower:]-' '[:upper:]_')_LINKER"
  local cc_env="CC_$(echo "$target" | tr '-' '_')"
  local ar_env="AR_$(echo "$target" | tr '-' '_')"

  echo "==> $target ($abi)"
  env \
    "$cargo_env=$TOOLCHAIN/$clang" \
    "$cc_env=$TOOLCHAIN/$clang" \
    "$ar_env=$TOOLCHAIN/llvm-ar" \
    cargo build --release --manifest-path "$JNI_DIR/Cargo.toml" --target "$target"

  local so_file="$JNI_DIR/target/$target/release/libnmsg_core.so"
  if [ ! -f "$so_file" ]; then
    echo "Ожидаемая библиотека не найдена: $so_file" >&2
    exit 1
  fi

  mkdir -p "$OUT_DIR/$abi"
  cp "$so_file" "$OUT_DIR/$abi/libnmsg_core.so"
}

build aarch64-linux-android arm64-v8a "aarch64-linux-android${API}-clang"
build x86_64-linux-android x86_64 "x86_64-linux-android${API}-clang"

echo "Сборка завершена!"
ls -lh "$OUT_DIR"/*/libnmsg_core.so
