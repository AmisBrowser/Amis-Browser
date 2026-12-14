// Amis Browser command-line handler.
// Opens our own shell window at startup. This is the only startup UI we have:
// no Firefox glue, no session restore, no telemetry.

const { classes: Cc, interfaces: Ci } = Components;

export function AmisContentHandler() {}

AmisContentHandler.prototype = {
  classID: Components.ID("{6f1b3f2a-9c1e-4b7a-9f2d-3a5c8e7d1b44}"),

  QueryInterface: ChromeUtils.generateQI(["nsICommandLineHandler"]),

  handle(cmdLine) {
    if (cmdLine.state != cmdLine.STATE_INITIAL_LAUNCH) {
      return;
    }

    const watcher = Cc["@mozilla.org/embedcomp/window-watcher;1"].getService(
      Ci.nsIWindowWatcher
    );

    watcher.openWindow(
      null,
      "chrome://amis/content/browser.xhtml",
      "_blank",
      "chrome,dialog=no,all,resizable,minimizable,centerscreen",
      null
    );
  },

  get helpInfo() {
    return "  --amis             Open the Amis Browser window\n";
  },
};
