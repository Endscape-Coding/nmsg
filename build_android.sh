#!/usr/bin/env bash
echo "Nmsg builder. Android version."

missing=0

if ! command -v java &> /dev/null; then
    echo "java не найден, установите JDK 17"
    missing=1
fi

if ! command -v cargo &> /dev/null; then
    echo "cargo не найден, установите Rust"
    missing=1
fi

if [ -z "$ANDROID_HOME" ] && [ -z "$ANDROID_SDK_ROOT" ] && [ ! -f "android/local.properties" ]; then
    echo "Android SDK не найден: задайте ANDROID_HOME или создайте android/local.properties с sdk.dir=..."
    missing=1
fi

if [ ! -x "android/gradlew" ]; then
    echo "android/gradlew не найден или не исполняемый"
    missing=1
fi

if [ ! -f "android/scripts/build-core.sh" ]; then
    echo "android/scripts/build-core.sh не найден"
    missing=1
fi

if command -v rustup &> /dev/null; then
    for target in aarch64-linux-android x86_64-linux-android; do
        if ! rustup target list --installed | grep -q "^$target$"; then
            echo "Rust-таргет $target не установлен. Выполните: rustup target add $target"
            missing=1
        fi
    done
else
    echo "rustup не найден, проверьте вручную: aarch64-linux-android, x86_64-linux-android"
    missing=1
fi

if [ "$missing" -eq 1 ]; then
    echo "Сборка прервана: не хватает зависимостей."
    exit 1
fi

echo "Все зависимости на месте, продолжаем"

echo "Собираем Rust-ядро под Android..."
cd android
NMSG_CORE_DEPS_CHECKED=1 ./scripts/build-core.sh
status=$?
cd ..

if [ "$status" -ne 0 ]; then
    echo "Сборка Rust-ядра не удалась."
    exit $status
fi

echo "Собираем  APK..."
cd android
./gradlew assembleRelease
status=$?
cd ..

if [ "$status" -ne 0 ]; then
    echo "Сборка release APK не удалась."
    exit $status
fi

apk="$PWD/android/app/build/outputs/apk/release/app-release.apk"
echo "Сборка завершена в $apk"
