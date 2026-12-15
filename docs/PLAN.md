# Amis Browser — план и статус

## Идея

Gecko-браузер под Windows с собственной минимальной оболочкой: тёмное «жидкое
стекло», голубо-фиолетовая аврора, горизонтальные вкладки, встроенный магазин
расширений и быстрый чистый URL по `Ctrl+Shift+Enter`.

Gecko нельзя встроить в стороннее приложение на Windows (embedding API удалён),
поэтому Amis — это собственное application directory поверх дерева Gecko, а не
плагин к Firefox.

## Архитектура (реализовано)

```text
amis-browser/
  Cargo.toml                  Rust workspace
  crates/url-engine/          нормализация/чистый URL (12 тестов)
  crates/amis-backend/        loopback HTTP/JSON: store, XPI, SQLite, adblock
  crates/portable/            однофайловый portable-лаунчер
  gecko-app/amis/             application directory: app/chrome/components/branding
  gecko-app/mozconfig         конфигурация сборки Gecko
  scripts/                    bootstrap/build/sync/package/prereqs
  docs/                       архитектура, сборка, релиз, приватность, патчи
  ui/                         ранний прототип стилей (не входит в сборку)
```

## Что сделано

- **M0 — прототип:** Rust-ядро чистого URL и CSS-прототип интерфейса.
- **M1 — свой браузер на Gecko:** application directory `amis/`, собственный
  shell (`browser.xhtml`, `amis.js`, `amis.css`), вкладки, omnibox, F11,
  `Ctrl+L`/`Ctrl+R`/`Ctrl+Shift+Enter`, страница магазина.
- **M2 — сборка и упаковка:** Windows-сборка через `mach`, Rust backend и
  portable-лаунчер одним `.exe`, portable-профиль.
- **M3 — стабилизация Alpha:** одно окно при старте, backend на эфемерном порту
  с токеном только в памяти, установка подписанных XPI, adblock, SQLite
  история/закладки/настройки, документация и CI.

## Текущий статус

Alpha / DEV PREVIEW. Основные пользовательские сценарии работают; сборка
неподписанная, single-process режим без sandbox — это осознанное ограничение
preview (см. `SECURITY.md`).

## Дальше (вне текущего Alpha)

- Authenticode-подпись релизных бинарников (нужен сертификат).
- Постепенный возврат многопроцессности/e10s и sandbox при появлении
  launcher-процесса с Windows sandbox broker.
- Расширение настроек, закладок и истории в UI.
- Полная автоматизация UI-тестов магазина и установки расширений.
