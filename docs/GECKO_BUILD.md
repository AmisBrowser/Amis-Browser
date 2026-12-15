# Amis Browser - сборка на Gecko (актуальный статус)

## Где что лежит

| Что | Путь |
|---|---|
| Исходники Gecko (официальный `mozilla-firefox/firefox`, ветка `main`) | `F:\gecko\firefox` |
| Наше приложение (оболочка) | `F:\gecko\firefox\amis` |
| Копия исходников приложения | `glass-browser\gecko-app\amis` |
| MozillaBuild | `C:\mozilla-build` |
| Кэш сборки | `F:\mozbuild` |
| Объекты сборки | `F:\gecko\firefox\obj-amis` |
| mozconfig | `F:\gecko\firefox\mozconfig` |

Старый клон `F:\gecko\gecko-dev` — архивное GitHub-зеркало с другими SHA
коммитов; Taskcluster не находит для него артефакты тулчейнов, поэтому он
больше не используется и может быть удалён после успешной сборки.

## Устройство нашего приложения

Это не Firefox: `--enable-application=amis` собирает только toolkit + Gecko,
без каталога `browser/`.

```
amis/
  confvars.sh            MOZ_APP_NAME=amis, брендинг
  moz.configure          BROWSER_CHROME_URL=chrome://amis/content/browser.xhtml,
                         MOZ_APP_VENDOR/ID
  app.mozbuild           include toolkit + наш каталог
  moz.build              DIRS app/chrome/components, DIST_SUBDIR=amis, префы
  app/AmisApp.cpp       свой лаунчер: XRE bootstrap + child process handling
  app/profile/amis-prefs.js   префы без телеметрии
  chrome/browser.xhtml   наш shell: горизонтальные вкладки, omnibox
  chrome/amis.css       тёмное стекло, аврора
  chrome/amis.js        вкладки + Ctrl+Shift+Enter (чистый URL)
  chrome/store.html     магазин расширений (AMO API)
  chrome/jar.mn          регистрация chrome://amis/content/
  components/components.conf + AmisContentHandler.sys.mjs
                         открывает наше окно при старте
```

## Сборка

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-amis.ps1
```

или вручную:

```powershell
$env:MOZBUILD_STATE_PATH = "F:\mozbuild"
cd F:\gecko\firefox
py -3.12 mach --no-interactive configure
py -3.12 mach build
py -3.12 mach run
```

Первая полная сборка Gecko: часы, десятки ГБ в `obj-amis`.

## Требования (проверено)

- MSVC: `F:\MSVC_Tools` (VC Tools 14.51, SDK) — есть.
- MozillaBuild: `C:\mozilla-build` — установлен.
- Python 3.12 — есть (3.14 mach не поддерживает).
- Rust 1.97.1 — есть.
- Диск F: 810 ГБ свободно — есть.

## Известные ограничения первой итерации

- Песочница Windows отключена через переменные окружения лаунчера и prefs
  (`security.sandbox.*.level = 0`): в минимальной Alpha-сборке нет
  launcher-процесса с sandbox broker. Это осознанное ограничение preview,
  а не незавершённая задача; подробности — в `SECURITY.md`.
- Логика чистого URL реализована в shell на JS; Rust-модуль
  (`crates/url-engine`) используется для нормализации/тестов и не является
  обязательной runtime-зависимостью.
- Магазин расширений встроен кнопкой `▦` в панели (страница
  `chrome://amis/content/store.html`); установка подписанных XPI проверена,
  неподписанные по умолчанию запрещены.

## Портативная сборка одним файлом

После успешного `mach build`:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1
```

Результат по умолчанию: `F:\gecko\AmisBrowser.exe`. Это один файл: Rust-лаунчер
с вложенным ZIP. При первом запуске он распаковывает браузер в
`%LOCALAPPDATA%\AmisBrowser\app-<id>` и запускает `amis.exe`. Файл можно
переслать в мессенджере; из-за отсутствия подписи Windows SmartScreen может
попросить «Подробнее → Выполнить всё равно».
