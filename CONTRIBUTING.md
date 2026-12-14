# Contributing / Участие

Спасибо за интерес к Amis Browser. Проект в Alpha, поэтому небольшие
сфокусированные изменения приветствуются больше, чем большие рефакторинги.

## Перед началом

1. Прочитайте [SECURITY.md](SECURITY.md) и [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
2. Для сборки Gecko подготовьте окружение по [docs/BUILD.md](docs/BUILD.md).
3. Не коммитьте `target/`, `obj-*`, `dist/`, профили, логи, токены и собранные
   `.exe`/`.xpi`.

## Сборка и проверки

```powershell
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace

# Gecko-часть (после sync-app)
cd F:\gecko\firefox
cmd /c "mach.cmd build"
```

Если clippy недоступен в вашем окружении, приложите вывод `cargo check
--workspace` и объясните это в PR.

## Стиль

- Rust: `cargo fmt`, без `unsafe` вне Windows-специфичных мест; ошибки
  возвращайте через `Result<_, String>` в backend, как в существующем коде.
- JavaScript: `"use strict"`, ES modules/chrome-скрипты, без inline-скриптов в
  chrome-документах (CSP).
- Не добавляйте system principal для навигации веб-контента. Для контента
  используйте `navigateFromContent` и null principal.
- Новые пути к файлам должны быть basename-only или проверяться через
  канонический containment check.
- Новые сетевые загрузки должны иметь лимит размера, таймаут и allowlist хостов.

## Безопасность

- Не публикуйте эксплойты в открытых issue; см. [SECURITY.md](SECURITY.md).
- Не ослабляйте `xpinstall.signatures.required` и не включайте e10s/sandbox без
  соответствующего broker'а и обсуждения.
- Не логируйте токены, содержимое профиля и персональные данные.

## Pull request

Опишите:

- что меняется и зачем;
- как проверяли (команды, профиль, версия Windows);
- влияние на безопасность и приватность;
- известные ограничения.

Для UI-изменений приложите скриншот. Для изменений протокола backend'а —
обновите [docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
