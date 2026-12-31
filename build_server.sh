#!/usr/bin/env bash
echo "Nmsg server builder."

if command -v cargo &> /dev/null; then
    echo "Cargo установлен, продолжаем"
    cd server
    cargo build --release
    cd ..

    echo "Сборка завершена. Программа находится в $PWD/server/target/release/nmsg-server"
else
    echo "cargo не найден, установите пожалуйста"
fi
