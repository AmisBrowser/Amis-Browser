# Сборка Amis Browser

Этот документ описывает локальную сборку Amis Browser на Windows. Проект находится в статусе Alpha / DEV PREVIEW.

## Предпосылки

- Windows 10/11 x64
- Visual Studio 2022 (Desktop development with C++, Windows 10/11 SDK)
- MozillaBuild (обычно `C:\mozilla-build`)
- Rust stable toolchain (`x86_64-pc-windows-msvc`)
- LLVM/Clang (для bindgen в сборке Gecko)
- NSIS `makensis` в `PATH` (нужен packaging Gecko)

Проверка окружения:

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\check-prereqs.ps1
```

## Быстрая сборка (после bootstrap)

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\build-amis.ps1
```

Скрипт:

- синхронизирует `gecko-app\amis` в исходники Gecko (`F:\gecko\firefox\amis` по умолчанию);
- запускает `mach build` в objdir `obj-amis`;
- собирает `amis-backend` и копирует его в `dist\bin\amis\bin\amis-backend.exe`.

## Первый bootstrap Gecko

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\bootstrap-amis.ps1 -Mozbuild C:\mozilla-build
```

Bootstrap клонирует/обновляет исходники Gecko и создаёт objdir. Для повторных сборок используйте `build-amis.ps1`.

## Сборка Rust-компонентов отдельно

```powershell
cargo build --release -p amis-backend --manifest-path Cargo.toml
cargo build --release -p amis-portable --manifest-path Cargo.toml
cargo test --workspace --manifest-path Cargo.toml
```

## Portable-пакет

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1
```

Скрипт собирает `amis-portable` и `amis-backend` (если не отключено), копирует backend в `dist\bin\amis\bin`, упаковывает `dist\bin` в единый `AmisBrowser.exe` и печатает SHA256/размер.

Перед упаковкой убедитесь, что в `dist\bin` нет dev/test артефактов и лишних updater/pingsender бинарников. `make-portable.ps1` исключает известные dev-файлы, но payload всё равно стоит проверять.

## Артефакты

- Gecko dist: `F:\gecko\firefox\obj-amis\dist\bin\`
- Portable: путь из `-Out` (по умолчанию `F:\gecko\AmisBrowser.exe`)
- Backend: `target\release\amis-backend.exe`

## Примечания

- `mach build` может печатать посторонние traceback'и psutil/resource-monitor, но при этом завершиться успешно. Проверяйте наличие и timestamp `dist\bin\amis.exe`.
- Для прямого запуска используйте `dist\bin\amis.exe` или portable launcher. Не запускайте `firefox.exe` из dist.
- Не устанавливайте `MOZ_FORCE_DISABLE_E10S`/sandbox-disable переменные вручную для обычного использования; launcher сам задаёт их для текущей Alpha single-process конфигурации.
