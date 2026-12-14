/* Amis Browser launcher.
 * Minimal XRE host for our own chrome (chrome://amis/content/browser.xhtml).
 * Based on the structure of toolkit/xre's application startup, without any
 * Firefox-specific launcher process or skeleton UI.
 */

#include "nsXULAppAPI.h"
#include "mozilla/Bootstrap.h"
#include "mozilla/ProcessType.h"
#if defined(XP_WIN)
#  include "mozilla/WindowsDpiInitialization.h"
#endif
#include "mozilla/XREAppData.h"
#include "XREChildData.h"
#include "application.ini.h"
#include "BinaryPath.h"

#include <stdio.h>
#include <stdlib.h>
#if !defined(XP_WIN)
#  include <strings.h>
#endif

#if defined(XP_WIN)
#  define XRE_WANT_ENVIRON
#  include "nsWindowsWMain.cpp"
#  define strcasecmp _stricmp
#endif

using namespace mozilla;

Bootstrap::UniquePtr gBootstrap;

static bool IsArg(const char* arg, const char* s) {
  if (*arg == '-') {
    if (*++arg == '-') ++arg;
    return !strcasecmp(arg, s);
  }
#if defined(XP_WIN)
  if (*arg == '/') return !strcasecmp(++arg, s);
#endif
  return false;
}

static nsresult InitXPCOMGlue(LibLoadingStrategy aLibLoadingStrategy) {
  if (gBootstrap) {
    return NS_OK;
  }
  UniqueFreePtr<char> exePath = BinaryPath::Get();
  if (!exePath) {
    fprintf(stderr, "Couldn't find the application directory.\n");
    return NS_ERROR_FAILURE;
  }
  auto bootstrapResult =
      mozilla::GetBootstrap(exePath.get(), aLibLoadingStrategy);
  if (bootstrapResult.isErr()) {
    fprintf(stderr, "Couldn't load XPCOM.\n");
    return NS_ERROR_FAILURE;
  }
  gBootstrap = bootstrapResult.unwrap();
  gBootstrap->NS_LogInit();
  return NS_OK;
}

static int do_main(int argc, char* argv[]) {
  // Value-initialize the whole struct: on Windows it contains the sandbox
  // broker pointer, and our launcher deliberately does not ship a broker.
  BootstrapConfig config{};
  config.appData = &sAppData;
  config.appDataPath = "amis";
  return gBootstrap->XRE_main(argc, argv, config);
}

#if defined(XP_WIN)
int main(int argc, char* argv[], char* envp[]) {
#else
int main(int argc, char* argv[]) {
#endif
  // Alpha/DEV PREVIEW: this minimal launcher does not ship the Windows
  // sandbox broker. Gecko's multiprocess mode crashes at startup without it,
  // so the preview runs in a single process. Do not treat this build as a
  // security boundary. See SECURITY.md before enabling e10s/sandboxing.
  putenv(const_cast<char*>("MOZ_FORCE_DISABLE_E10S=1"));
  putenv(const_cast<char*>("MOZ_DISABLE_CONTENT_SANDBOX=1"));
  putenv(const_cast<char*>("MOZ_DISABLE_GPU_SANDBOX=1"));
  putenv(const_cast<char*>("MOZ_DISABLE_RDD_SANDBOX=1"));
  putenv(const_cast<char*>("MOZ_DISABLE_SOCKET_PROCESS_SANDBOX=1"));
  putenv(const_cast<char*>("MOZ_DISABLE_UTILITY_SANDBOX=1"));
  putenv(const_cast<char*>("MOZ_DISABLE_GMEDIA_SANDBOX=1"));

  if (argc > 1 && IsArg(argv[1], "contentproc")) {
    SetGeckoProcessType(argv[--argc]);
    SetGeckoChildID(argv[--argc]);

    nsresult rv = InitXPCOMGlue(LibLoadingStrategy::NoReadAhead);
    if (NS_FAILED(rv)) {
      return 255;
    }

    XREChildData childData;
    rv = gBootstrap->XRE_InitChildProcess(argc, argv, &childData);
    gBootstrap->NS_LogTerm();
    return NS_FAILED(rv) ? 1 : 0;
  }

#if defined(XP_WIN)
  {
    auto result = mozilla::WindowsDpiInitialization();
    (void)result;
  }
#endif

  nsresult rv = InitXPCOMGlue(LibLoadingStrategy::ReadAhead);
  if (NS_FAILED(rv)) {
    return 255;
  }

  gBootstrap->XRE_EnableSameExecutableForContentProc();

  int result = do_main(argc, argv);

  gBootstrap->NS_LogTerm();
  gBootstrap.reset();
  return result;
}
