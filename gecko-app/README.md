# Amis application directory

Это исходники приложения `amis/` для дерева Gecko. Это не Firefox: свой
лаунчер, свой chrome, свой профиль и брендинг; движок — Gecko/toolkit.

```text
amis/
  confvars.sh            MOZ_APP_NAME=amis, брендинг
  moz.configure          BROWSER_CHROME_URL=chrome://amis/content/browser.xhtml
  app.mozbuild           include toolkit + наш каталог
  moz.build              DIRS app/chrome/components, DIST_SUBDIR=amis, prefs
  app/                   AmisApp.cpp (XRE bootstrap), resources, prefs
  chrome/                shell: browser.xhtml, amis.js, amis.css, store.html/js
  components/            AmisContentHandler.sys.mjs — единственный создатель окна
  branding/              имя, иконки, брендинг
```

## Синхронизация и сборка

`gecko-app/amis` — отслеживаемая копия. Скрипт `scripts/sync-app.ps1`
копирует её в дерево Gecko (`F:\gecko\firefox\amis` по умолчанию).

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\sync-app.ps1
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-amis.ps1
```

Подробности: [../docs/BUILD.md](../docs/BUILD.md) и
[../docs/GECKO_BUILD.md](../docs/GECKO_BUILD.md).

## Важное про окно

`toolkit.defaultChromeURI` намеренно не задаётся. Окно создаёт только
`AmisContentHandler` по `STATE_INITIAL_LAUNCH`, поэтому при запуске
открывается ровно одно окно.

## Локальные патчи Gecko

В дереве Gecko нет изменённых отслеживаемых файлов: добавлен только
untracked-каталог `amis/`. Полный список файлов и SHA-256:
[../docs/GECKO_PATCHES.md](../docs/GECKO_PATCHES.md). Ревизия Gecko:
[../GECKO_REVISION.txt](../GECKO_REVISION.txt).
