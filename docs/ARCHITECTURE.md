# Архитектура Amis Browser

## Общая схема

```text
+--------------------------- Windows ----------------------------+
|  AmisBrowser.exe (portable launcher, Rust)                     |
|    -> извлекает payload в %LOCALAPPDATA%\AmisBrowser\app-<id>  |
|    -> запускает amis.exe (console subsystem) без окна консоли  |
|                                                                |
|  amis.exe = Gecko + Amis shell (XUL/XHTML/chrome JS)           |
|    AmisContentHandler (nsICommandLineHandler)                  |
|      -> открывает ровно одно окно browser.xhtml                |
|    browser.xhtml + amis.js                                     |
|      -> вкладки, omnibox, навигация, F11, магазин              |
|    store.html + store.js (chrome://amis/content/store.html)    |
|      -> каталог, установка XPI, custom extensions              |
|                                                                |
|  amis-backend.exe (Rust, loopback HTTP/JSON)                   |
|    -> SQLite, AMO catalog, XPI download/validate, adblock      |
+----------------------------------------------------------------+
```

## Одно окно на запуск

Историческая регрессия «два окна» возникала из-за того, что окно создавали
одновременно два механизма:

1. `toolkit.defaultChromeURI` в prefs;
2. `AmisContentHandler`, который вызывает `nsIWindowWatcher.openWindow`.

В текущей схеме `toolkit.defaultChromeURI` **не задан**. Единственный создатель
стартового окна — `gecko-app/amis/components/AmisContentHandler.sys.mjs`.
`AmisContentHandler.handle()` проверяет `STATE_INITIAL_LAUNCH` и вызывает
`openWindow("chrome://amis/content/browser.xhtml", ...)` один раз. Не добавляйте
`toolkit.defaultChromeURI` обратно.

## Оболочка

- `chrome/browser.xhtml` — XHTML-документ с `windowtype="navigator:browser"`.
- `chrome/amis.js` — вкладки, навигация, прогресс, клавиатурные сокращения,
  запуск backend'а, frame script, install observer.
- `chrome/amis-content.js` — frame script для средней кнопки мыши и боковых
  кнопок; регистрируется в `chrome/jar.mn`.
- `chrome/amis.css` — тёмная тема.
- `components/AmisContentHandler.sys.mjs` — стартовое окно.

Каждая вкладка — XUL `<browser>`. `webNavigation` и `webProgress` создаются
асинхронно после вставки элемента, поэтому `createTab()` ждёт их появления,
прежде чем вызвать `fixupAndLoadURIString()`.

### Principals

- Навигация из UI (omnibox, кнопки, стартовая страница) использует system
  principal, потому что UI — доверенный chrome.
- Навигация из веб-контента (`createContentWindow`, `openURIInFrame`,
  middle-click) проходит через `navigateFromContent()`, проверяет схему
  (`http`, `https`, `about:blank`) и использует null principal. Веб-контент не
  получает system principal.
- `chrome://` и `moz-extension://` не разрешены для контентной навигации.

## Backend

`crates/amis-backend` — локальный HTTP/JSON-сервис на `127.0.0.1`.

### Запуск

`amis.js` при старте окна:

1. генерирует 64-символьный hex-токен из `Services.uuid` (CSPRNG);
2. создаёт уникальный путь
   `<ProfD>\amis-backend\instance-<pid>-<random>.port`;
3. запускает `amis-backend.exe` через `Subprocess.call` с аргументами
   `--data-dir`, `--parent-pid`, `--port 0`, `--port-file`;
4. передаёт токен только через `AMIS_BACKEND_TOKEN` в окружении;
5. ждёт появления port-файла и читает `{port, pid, started}` через XPCOM
   `nsIFileInputStream` (в минимальной сборке Gecko нет `IOUtils`/`OS.File`);
6. публикует `window.__amisBackend = { port, token, base, ready }` в памяти.

Backend:

- биндится на `127.0.0.1:0` — ОС выбирает эфемерный порт;
- не сканирует диапазон портов и не запускает второй экземпляр;
- пишет port-файл атомарно (tmp + rename), без токена;
- завершается, когда завершается родительский процесс (monitor по PID);
- не принимает `--token` (только env), слабый токен отвергается.

Токен никогда не пишется в prefs, SQLite, port-файл или логи.

### HTTP-проверки

Порядок обработки запроса:

1. rate limit (60 req/s на IP, отдельные лимиты для `/catalog`, `/download`,
   `/moderation`, `/adblock/update`);
2. точный `Host`: `127.0.0.1:<фактический порт>` или
   `localhost:<фактический порт>`;
3. `Origin`, если передан: `chrome://*`, `moz-extension://*`, `null`, либо
   точный loopback-origin с фактическим портом;
4. `X-Amis-Token` (constant-time сравнение);
5. лимит тела запроса и JSON-парсинг;
6. маршрут.

Ошибки возвращаются в JSON `{"error": "..."}`; слишком большое тело — HTTP 413.

### Основные маршруты

| Метод | Путь | Назначение |
|---|---|---|
| GET | `/health` | состояние backend'а |
| POST | `/shutdown` | остановить backend |
| GET | `/catalog` | каталог AMO + curated fallback |
| POST | `/download` | скачать/проверить XPI, вернуть basename |
| POST | `/xpi/validate` | проверить XPI внутри разрешённых каталогов |
| POST | `/custom` | собрать XPI из manifest.json |
| POST | `/moderation` | очередь пользовательских расширений |
| GET/POST/DELETE | `/history`, `/bookmarks`, `/settings`, `/search` | локальные данные |
| POST | `/telemetry` | выключено по умолчанию |
| POST | `/log` | ограниченный лог |
| POST | `/adblock/check`, `/adblock/rules`, `/adblock/update` | adblock |

Backend возвращает только basenames (`file`, `dir_name`, `xpi_file`), не
абсолютные пути. Оболочка проверяет basename регулярным выражением и строит путь
внутри `ProfD\amis-backend\{store\xpi,custom}`.

### Ограничения размеров

- тело запроса: 64 КБ–160 МБ в зависимости от маршрута;
- XPI: 96 МБ;
- manifest.json: 2 МБ;
- распакованный ZIP: 512 МБ, не более 50 000 записей;
- кеш каталога: 8 МБ;
- порт-файл: несколько десятков байт;
- лог: 32 МБ, строка — 4 КБ (PANIC — 64 КБ).

## Portable launcher

`crates/portable` — отдельный Rust-бинарник. Формат:

```text
[launcher PE][payload ZIP][footer: "AMISPKG1"][launcher_len u64][zip_len u64][build_id u64]
```

При запуске он извлекает ZIP в
`%LOCALAPPDATA%\AmisBrowser\app-<build_id>` (если каталога ещё нет) и запускает
`amis.exe` с `CREATE_NO_WINDOW`. Поэтому `amis.exe` остаётся console subsystem,
но пользователь не видит окно консоли. GUI-patch PE не используется: он
приводит к падению в `xul.dll`.

## Ограничения Alpha

- single-process, без sandbox/site isolation (см. `SECURITY.md`);
- нет полноценного download manager, закладок UI, истории UI;
- нет автообновления;
- нет подписи Authenticode;
- backend не является границей безопасности против локального пользователя.
