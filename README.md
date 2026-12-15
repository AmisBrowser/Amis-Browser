# Amis Browser

> Канонический репозиторий: <https://github.com/AmisBrowser/Amis-Browser>

Amis Browser — экспериментальный браузер на движке Gecko/Firefox с собственной
оболочкой (shell) и Rust-backend'ом для локальных функций: каталог расширений,
проверка и установка XPI, SQLite-настройки, история, закладки и adblock.

> **Статус: Alpha / DEV PREVIEW**
>
> Это не security-hardened браузер и не замена Firefox. В preview-сборке
> отключён многопроцессный режим Gecko, поэтому веб-страницы работают в том же
> процессе, что и оболочка, **без sandbox**. Не используйте сборку для работы с
> важными аккаунтами, банковскими данными и другими чувствительными сайтами.
> Подробности и ограничения: [SECURITY.md](SECURITY.md).

## Что уже работает

- Запускается **ровно одно** окно браузера (единственный создатель окна —
  `AmisContentHandler`; `toolkit.defaultChromeURI` не используется).
- Вкладки, адресная строка, кнопки назад/вперёд/обновить, поиск, DEV PREVIEW badge.
- F11 — полноэкранный режим, Ctrl+L — адресная строка, Ctrl+R — обновление,
  Ctrl+Shift+Enter — «чистый» URL без поиска.
- Магазин расширений: каталог AMO, загрузка XPI через Rust-backend, проверка
  манифеста и ZIP, установка подписанных расширений.
- Пользовательские (неподписанные) расширения: постоянная установка запрещена по
  умолчанию (`xpinstall.signatures.required=true`); временная установка возможна
  только после явного подтверждения и действует до перезапуска.
- Локальный backend: `127.0.0.1`, эфемерный порт на каждый запуск, bearer-token
  только в памяти и в окружении дочернего процесса, без записи токена на диск.
- Нет телеметрии, studies, sponsored content и собственного updater'а.

## Требования

- Windows 10/11 x64.
- Для сборки Gecko: MozillaBuild, Visual Studio Build Tools (MSVC), Python 3.12,
  Rust, ~40 ГБ свободного места. Точные версии и пути — в
  [docs/BUILD.md](docs/BUILD.md).
- Для сборки только Rust-частей: Rust stable и MSVC linker.

## Быстрая сборка

```powershell
# 1. Rust backend + portable launcher
cargo build --release -p amis-backend
cargo build --release -p amis-portable

# 2. Скопировать исходники приложения в дерево Gecko
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sync-app.ps1

# 3. Собрать Gecko-приложение (долго; нужен подготовленный obj-amis)
cd F:\gecko\firefox
cmd /c "mach.cmd build"

# 4. Упаковать portable
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1
```

Подробно: [docs/BUILD.md](docs/BUILD.md) и [docs/RELEASE.md](docs/RELEASE.md).

## Запуск

```powershell
F:\gecko\AmisBrowser.exe
```

Portable-лаунчер распаковывает payload в
`%LOCALAPPDATA%\AmisBrowser\app-<build-id>` и запускает `amis.exe` без окна
консоли. Профиль по умолчанию: `%APPDATA%\Amis\Amis\Profiles\...`.

Для отладки можно запустить `dist\bin\amis.exe` напрямую — тогда окно консоли
останется видимым, а логи backend'а будут доступны в консоли.

## Структура репозитория

```text
crates/
  amis-backend/     Rust backend: HTTP/JSON на loopback, store, XPI, SQLite, adblock
  portable/         Portable-лаунчер (payload + извлечение + запуск без консоли)
  url-engine/       Небольшой Rust-модуль нормализации URL (экспериментальный)
gecko-app/
  amis/             Исходники приложения Gecko: app, chrome, components, branding
  mozconfig         Конфигурация сборки
scripts/            Сборка, синхронизация, упаковка, проверка окружения
docs/               Архитектура, сборка, релиз, приватность
assets/             Иконки и изображения
ui/                 Экспериментальные userChrome-стили (не входят в сборку)
```

## Безопасность

Кратко:

- Backend слушает только `127.0.0.1`, проверяет точный `Host`, `Origin` и
  bearer-token; токен генерируется CSPRNG и не попадает в файлы.
- Для каждого запуска — отдельный процесс backend'а на эфемерном порту; файл
  `instance-<pid>-<random>.port` содержит только порт, PID и время старта.
- Загрузки XPI ограничены по размеру, проверяются ZIP-пути и распакованный
  размер; манифест читается с жёстким лимитом.
- Неподписанные расширения по умолчанию запрещены. Временная установка требует
  подтверждения пользователя.
- **Ограничение preview:** e10s/sandbox отключены, потому что в минимальном
  лаунчере нет Windows sandbox broker. Это осознанный компромисс ради
  работающего Alpha; см. [SECURITY.md](SECURITY.md).

Если вы нашли уязвимость, не открывайте публичный issue с эксплойтом. Контакты и
правила — в [SECURITY.md](SECURITY.md).

## Лицензия и сторонние компоненты

- Собственный код проекта: MPL-2.0, полный текст — [LICENSE](LICENSE).
- Gecko/Firefox: MPL-2.0 и другие лицензии Mozilla; см. [NOTICE.txt](NOTICE.txt).
- Rust-зависимости: список — [THIRD_PARTY_NOTICES.txt](THIRD_PARTY_NOTICES.txt),
  лицензии — [docs/THIRD_PARTY_LICENSES.md](docs/THIRD_PARTY_LICENSES.md),
  точные версии — [Cargo.lock](Cargo.lock).
- Ревизия Gecko и локальные патчи: [GECKO_REVISION.txt](GECKO_REVISION.txt),
  полный манифест — [docs/GECKO_PATCHES.md](docs/GECKO_PATCHES.md).
- Приватность: [docs/PRIVACY.md](docs/PRIVACY.md).
- Сборка и релиз: [docs/BUILD.md](docs/BUILD.md),
  [docs/RELEASE.md](docs/RELEASE.md).
- Подпись кода (пока не подключена; релизы unsigned): [docs/CODE_SIGNING.md](docs/CODE_SIGNING.md).

## English

See [README.en.md](README.en.md).
