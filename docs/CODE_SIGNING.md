# Подпись кода (Authenticode)

## Статус

**Не подключено.** Текущие релизы Amis Browser — unsigned preview. Windows
SmartScreen показывает предупреждение «Unknown publisher»; это ожидаемо.

Этот документ описывает единственный реалистичный бесплатный путь — SignPath
Foundation — и то, что нужно сделать до подачи заявки. Приватный ключ и
сертификат никогда не должны попадать в репозиторий.

## Варианты сертификатов (2026)

| Вариант | Цена | Подходит для Amis сейчас | Комментарий |
| --- | --- | --- | --- |
| SignPath Foundation (OSS) | бесплатно | условно | Требует репутацию проекта, MFA, сборку в CI и публичную code-signing policy. Сертификат и ключ — в облачном HSM SignPath. |
| Certum Open Source Code Signing | ~29 EUR + crypto card | нет | Уже не бесплатно; нужна карта/токен и проверка личности. |
| Azure Trusted Signing (Artifact Signing) | ~9.99 USD/мес | нет | Платно, нужна подписка Azure и identity validation. |
| Самоподписанный сертификат | бесплатно | только для тестов | Не входит в Trusted Root Windows, SmartScreen всё равно покажет «Unknown publisher». |

Других бесплатных сертификатов, которым Windows доверяет для Authenticode,
фактически нет: Let's Encrypt и CAcert code signing не выдают.

## SignPath Foundation: требования

Источник: <https://signpath.org/terms>

- OSI-подтверждённая лицензия без коммерческого dual-licensing — MPL-2.0
  подходит.
- Проект уже выпущен и активно поддерживается — alpha-релиз есть.
- Публичная документация и code-signing policy на сайте/в репозитории.
- **Проверяемая репутация**: проект должен быть известен сообществу. Для
  репозитория, созданного 12.12.2026 и имеющего 0 звёзд, это главный блокер.
- **MFA** обязательно для всех участников GitHub-организации/аккаунта.
- Сборка артефактов должна быть воспроизводимой и проверяемой (GitHub Actions
  или другой trusted build system).
- Нельзя подписывать чужие бинарники; модифицированные форки upstream должны
  быть явно обозначены.

## Что уже готово в репозитории

- MPL-2.0 (`LICENSE`), NOTICE, третьи стороны.
- Публичный релиз `v0.1.0-alpha` с SHA-256.
- README, SECURITY, PRIVACY, BUILD/RELEASE.
- CI: `cargo check` / `cargo test`.
- Шаблон artifact configuration: `signing/artifact-configuration.xml`.

## Что блокирует заявку

1. **Личные данные.** В форме нужны имя, фамилия и email заявителя. Их нет в
   репозитории; выдумывать нельзя.
2. **MFA.** Нужно включить двухфакторную аутентификацию на GitHub-аккаунте
   `AmisBrowser` (и подтвердить это в заявке).
3. **Репутация.** Проект новый; заявка сейчас, скорее всего, будет отклонена.
   Разумнее набрать пользователей/звёзд/обзоров и подать позже.
4. **Provenance.** Gecko собирается локально (~40 ГБ, часы), а не в GitHub
   Actions. Для SignPath нужен проверяемый build pipeline. Как минимум нужно
   подписывать артефакт, собранный в CI, либо согласовать с SignPath локальную
   сборку.
5. **Code-signing policy.** Формулировка должна появиться на главной странице
   проекта после одобрения, не раньше.

## Данные для заявки (SignPath)

| Поле | Значение |
| --- | --- |
| Project Name | Amis Browser |
| Repository URL | https://github.com/AmisBrowser/Amis-Browser |
| Homepage URL | https://github.com/AmisBrowser/Amis-Browser |
| Download URL | https://github.com/AmisBrowser/Amis-Browser/releases |
| Privacy Policy URL | https://github.com/AmisBrowser/Amis-Browser/blob/main/docs/PRIVACY.md |
| License | MPL-2.0 |
| Tagline | Experimental Gecko-based browser with a Rust backend |
| Category | Web Browser / Developer Tools (уточнить в форме) |
| Maintainer Type | Individual |
| Build System | GitHub Actions |
| Reputation | Новый публичный alpha-проект; внешних обзоров пока нет (честно) |
| First/Last Name, Email | **нужно от владельца аккаунта** |

## Роли и политика (после одобрения)

Для соло-проекта все роли выполняет владелец `AmisBrowser`:

- Author: `AmisBrowser`
- Reviewer: `AmisBrowser`
- Approver: `AmisBrowser`

Требования политики:

- Каждый релиз собирается из тега в публичном репозитории.
- Подписывается только артефакт, прошедший CI и проверки из `docs/RELEASE.md`.
- Приватный ключ не экспортируется; подпись выполняется в SignPath.
- MFA включена; доступ к GitHub-аккаунту и SignPath — только у владельца.

Публикуемая формулировка (добавить **только после** одобрения):

> Free code signing provided by [SignPath.io](https://signpath.io/), certificate
> by [SignPath Foundation](https://signpath.org/).

## Артефакт и конфигурация

Подписывается внешний portable-лаунчер `AmisBrowser.exe`. Внутренние
`amis.exe`, `xul.dll` и `amis-backend.exe` остаются неподписанными; для
скачиваемого файла этого достаточно, но это нужно явно указать в release notes.

Шаблон: `signing/artifact-configuration.xml`.

Ограничения метаданных PE: `product-name="Amis Browser"`, при необходимости —
`product-version`, `file-version`, `company-name`. Сейчас `crates/portable/build.rs`
задаёт только `ProductName`; перед подписью стоит добавить версию и copyright.

## После одобрения

1. В SignPath создать organization/project/policy и загрузить artifact
   configuration; получить `organization-id`, `project-slug`, `policy-slug`,
   `artifact-configuration-slug`.
2. В GitHub добавить secret `SIGNPATH_API_TOKEN` (fine-grained, только нужный
   проект).
3. Добавить workflow (шаблон ниже) и подписывать релизный артефакт.
4. Проверить: `signtool verify /pa /v AmisBrowser.exe` и свойства файла →
   Digital Signatures.
5. Обновить release notes, README (формулировка SignPath) и `docs/RELEASE.md`.
6. Пересчитать `AmisBrowser.exe.sha256`.

Шаблон workflow (не активен, пока нет секретов и slug'ов):

```yaml
name: Sign release artifact
on:
  workflow_dispatch:
    inputs:
      artifact-url:
        description: URL of the unsigned AmisBrowser.exe
        required: true

permissions:
  contents: read

jobs:
  sign:
    runs-on: windows-latest
    steps:
      - uses: actions/download-artifact@v4
        with:
          name: AmisBrowser
      - uses: signpath/github-action-submit-signing-request@v1
        with:
          api-token: ${{ secrets.SIGNPATH_API_TOKEN }}
          organization-id: ${{ vars.SIGNPATH_ORGANIZATION_ID }}
          project-slug: amis-browser
          signing-policy-slug: release
          artifact-configuration-slug: portable-launcher
          github-artifact-id: ${{ github.run_id }}
          wait-for-completion: true
          output-artifact-directory: signed
```

## Чеклист перед повторной заявкой

- [ ] Включена MFA на GitHub.
- [ ] Есть имя/фамилия/email владельца.
- [ ] Репозиторий имеет внешние подтверждения (звёзды, обзоры, пользователи).
- [ ] Сборка релиза воспроизводима в CI или согласована с SignPath.
- [ ] Заполнены PE-метаданные лаунчера.
- [ ] Подготовлена code-signing policy (без ложного указания, что подпись уже есть).
