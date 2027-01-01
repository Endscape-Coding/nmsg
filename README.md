# Nmsg

`Данный Readme будет улучшен в ближайшее время`

Nmsg - это кроссплатформенный self-hosted мессенджер имеющий высокий уровень приватности и стабильности.&#x20;

Для вашего общения используется ваш же сервер, на котором развернута серверная часть мессенджера.&#x20;

Здесь нет глобальной сети и глобальной БД пользователей (все сервера как острова), но вы сами контроллируете где и как хранятся ваши переписки, а удобные клиенты предоставляют возможность бесперебойного общения из любой точки мира.&#x20;

Так же, такая схема "островов" хорошо работает против различных ограничений интернета в разных странах, т.к. вы можете хостить мессенджер даже на отечественных хостингах, а малое количество трафика не привлечет внимание регуляторов.

Быстрый старт
Для запускана сервере запустите установочный скрипт:

```
curl -sL https://raw.githubusercontent.com/Endscape-Coding/nmsg/refs/heads/main/install_server.sh | bash
```

#### Архитектура репозитория

```
nmsg
  /android - Андроид клиент
  /tui - Tui клиент (пока что только linux)
  /core - Главная библиотека, поверх которой работают все клиенты
  /server - Серверная часть мессенджера
  /assets - различные иконки
  build_android.sh - скрипт сборки клиента под Android
  build_tui.sh - скрипт сборки tui клиента
  build_server.sh - скрипт сборки сервера
  install_server.sh - скрипт для быстрого развертывания сервера
```

На данный момент разработаны клиенты мессенджера для linux и android, но в будущем клиенты будут поддерживать Windows и Mac OS, а так же возможно iOS.

#### Клиенты

Tui - Linux. Написан на Rust, использует библиотеку cursive для построения tui интерфейса.

<table>
  <tr>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/tui/tui_start.png" alt="Start" width="400"></td>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/tui/tui_login.png" alt="Login" width="400"></td>
  </tr>
  <tr>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/tui/tui_help.png" alt="Help" width="400"></td>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/tui/tui_chats.png" alt="Chats" width="400"></td>
  </tr>
</table>

Android app. Написан на kotlin, использует ядро core, а графический интерфейс держится на material ui 3.

<table>
  <tr>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/android/login.jpg" alt="Login screen" width="400"></td>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/android/settings_dark.jpg" alt="Settings (dark theme)" width="400"></td>
  </tr>
  <tr>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/android/chats_dark.jpg" alt="Chats (dark theme)" width="400"></td>
    <td><img src="https://github.com/Endscape-Coding/nmsg/blob/main/assets/screenshots/android/chat.jpg" alt="Chatt" width="400"></td>
  </tr>
</table>

#### Архитектура мессенджера

Сама архитектура довольно проста: `клиент <-> сервер <-> клиент.`&#x20;

Вся серверная часть написана на Rust, а клиенты используют центральную rust библиотеку (core) как бэкенд (отправка/принятие сообщений, работа с БД и прочее).

Android клиент использует Matrial design 3 и ядро под jni оберткой, а Tui написан на чистом Rust с библиотекой cursive.

На вашем сервере развертывается postgres SQL база данных, бинарник с самим сервером и программой, предоставляющей реверс-прокси (например nginx), а на клиенте вы вводите домен сервера (в целях безопасности поддерживается только HTTPS соединение), ваш логин и пароль и подключаетесь к серверу.&#x20;

Все, готово!
