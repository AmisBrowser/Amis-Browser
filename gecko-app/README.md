# glass-app scaffold

Черновик собственного application directory `glass/` для дерева Gecko
(`F:\gecko\gecko-dev`). Это НЕ Firefox: наш лаунчер, наш chrome, наш профиль,
движок - Gecko.

```
glass/
  confvars.sh     имя приложения и брендинг
  moz.configure   BROWSER_CHROME_URL -> наш browser.xhtml
  app.mozbuild    toolkit + наш каталог
  moz.build       DIRS
  branding/       своё имя/иконки
  app/            лаунчер (TODO: GlassApp.cpp)
  chrome/         наш UI оболочки (TODO)
```

Копируется в `F:\gecko\gecko-dev\glass\`, собирается из корня дерева:

```
set MOZ_OBJDIR=F:\gecko\gecko-dev\obj-glass
py -3.12 mach --no-interactive configure
py -3.12 mach build
```

Статус: каркас черновой, итерации через `mach configure`.
