/* Content frame script: middle-click links + mouse side buttons for Amis shell. */
addEventListener("mouseup", (event) => {
  try {
    if (event.button === 3) {
      sendAsyncMessage("Amis:MouseNav", { dir: "back" });
      return;
    }
    if (event.button === 4) {
      sendAsyncMessage("Amis:MouseNav", { dir: "forward" });
      return;
    }
    if (event.button === 1) {
      let a = event.target;
      while (a && String(a.tagName || "").toLowerCase() !== "a") {
        a = a.parentElement || null;
      }
      if (!a || !a.href) return;
      sendAsyncMessage("Amis:MiddleClickLink", { href: String(a.href) });
    }
  } catch (_) {}
}, true);

addEventListener("auxclick", (event) => {
  try {
    if (event.button === 1 || event.button === 3 || event.button === 4) {
      // Prevent default browser handling; parent decides.
      let a = event.target;
      while (a && String(a.tagName || "").toLowerCase() !== "a") {
        a = a.parentElement || null;
      }
      if (event.button === 1 && !(a && a.href)) return;
      event.preventDefault();
      event.stopPropagation();
    }
  } catch (_) {}
}, true);
