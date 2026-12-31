echo "Nmsg builder. TUI version."

if command -v cargo &> /dev/null; then
    echo "Cargo установлен, продолжаем"
    cd tui
    cargo build --release

    cd ..

    echo "Даем права исполняемому файлу: $PWD/tui/target/release/nmsg-tui"

    chmod +x $PWD/tui/target/release/nmsg-tui

    echo "Сборка завершена. Программа находится в $PWD/tui/target/release/nmsg-tui"
else
    echo "cargo не найден, установите пожалуйста"
fi



