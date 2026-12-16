# Release / Packaging

## Статус

Amis Browser — Alpha / DEV PREVIEW. Релизные артефакты предназначены для тестирования, не для production/security-critical использования.

## Что должно входить в portable payload

Обязательно:

- `amis.exe` и необходимые Gecko runtime DLL/ресурсы из `dist\bin`
- `amis\` app resources (chrome/components/defaults)
- `amis\bin\amis-backend.exe`
- профильные defaults (`defaults/profile`, prefs) из dist

Не должно входить:

- `*.pdb`, `*.ilk`, `*.exp`, `*.lib`
- `.lldbinit`, `.mkdir.done`, `*.testbak`, `*.noopbackup`
- dev/test binaries: `certutil.exe`, `pk12util.exe`, `signmar.exe`, `xpcshell.exe`, `zucchini.exe`, `logalloc-replay.exe`
- updater/service binaries: `updater.exe`, `maintenanceservice*.exe`, `default-browser-agent.exe`, `pingsender.exe`
- test plugin dirs: `gmp-fake`, `gmp-fakeopenh264`

`scripts\make-portable.ps1` содержит фильтр, но перед публикацией нужно вручную проверить содержимое ZIP.

## Сборка portable

```powershell
powershell -NoProfile -ExecutionPolicy Bypass -File scripts\make-portable.ps1 -Dist F:\gecko\firefox\obj-amis\dist\bin -Out F:\gecko\AmisBrowser.exe
```

## Проверки перед публикацией

1. `cargo test --workspace` проходит.
2. Portable запускается с чистым temp-профилем.
3. Открывается ровно одно окно браузера.
4. Консоль не видна при запуске через `AmisBrowser.exe`.
5. `F11` включает/выключает fullscreen.
6. Backend health работает (порт/токен берутся из runtime port-file, токен не пишется в prefs).
7. Store открывается (`chrome://amis/content/store.html`), установка uBlock Origin работает.
8. В payload нет dev/test/updater/pingsender бинарников.
9. В docs указаны Alpha/DEV PREVIEW и single-process security limitation.

## Подпись

Authenticode-подпись portable launcher/бинарников — отдельный этап после настройки сертификата. До подписи релиз должен помечаться как unsigned preview.

Бесплатный доверенный сертификат для нового OSS-проекта получить нельзя «сразу»:
единственный реальный вариант — SignPath Foundation, но он требует репутацию
проекта, MFA и проверяемую CI-сборку. Платные альтернативы и пошаговый план:
[docs/CODE_SIGNING.md](CODE_SIGNING.md). Шаблон artifact configuration:
[signing/artifact-configuration.xml](../signing/artifact-configuration.xml).

## Чеклист артефактов репозитория

- `README.md` (English, default)
- `LICENSE` (MPL-2.0)
- `NOTICE.txt`
- `THIRD_PARTY_NOTICES.txt`
- `SECURITY.md`
- `docs/BUILD.md`
- `docs/ARCHITECTURE.md`
- `docs/PRIVACY.md`
- `docs/GECKO_BUILD.md`
- `docs/RELEASE.md`
- `.github/workflows/ci.yml`
- `AmisBrowser.exe.sha256` (для конкретного опубликованного бинарника)
