// Collect only link elements touched by the current selection, including partial
// anchor text and Firefox's disjoint ranges. Do not copy entire page fragments.
globalThis.nutSelection = () => {
  const selection = getSelection();
  if (!selection || selection.isCollapsed) return [];
  const links = new Set();
  for (let i=0; i<selection.rangeCount; i++) {
    const range = selection.getRangeAt(i);
    const node = range.commonAncestorContainer;
    const root = node.nodeType === 1 ? node : node.parentElement;
    if (!root || root.closest("textarea,input,[contenteditable]")) continue;
    const add = a => {
      if (a && range.intersectsNode(a) && /^https?:\/\//i.test(a.href)) links.add(a.href);
    };
    add(root.closest("a[href]"));
    for (const a of root.querySelectorAll("a[href]")) add(a);
    for (const url of range.toString().match(/https?:\/\/[^\s<>"']+/gi) || []) links.add(url);
  }
  return [...links];
};

globalThis.nutPanel = (o) => {
  globalThis.nutCleanup?.();
  if (!o.enabled) return;
  const abort = new AbortController();
  const runtime = globalThis.browser?.runtime || chrome.runtime;
  const panel = document.createElement("button");
  panel.type = "button";
  panel.style.cssText =
    "all:initial;position:fixed;z-index:2147483647;display:none;background:linear-gradient(white,#a7c7f0);color:#144576;border:1px solid #577698;border-radius:4px;padding:3px 8px;cursor:pointer;font:bold 13px Segoe UI";
  panel.onmousedown = e => e.preventDefault();
  panel.dir = "ltr";
  const keys = o.keys || {},
    prefs = o.panels || {},
    down = new Set();
  const match = (str, pattern) =>
    new RegExp(
      "^" +
        pattern
          .split("*")
          .map((piece) => piece.replace(/[.*+?^\x24{}()|[\]\\]/g, "\\$&"))
          .join(".*") +
        "$",
      "i",
    ).test(str);
  const direct = (str) => /^https?:\/\/\S+$/i.test(str);
  const blocked = (url) =>
    (o.excludedHosts || "").split(/\s+/).some((h) => h && match(new URL(url).hostname, h)) ||
    o.exceptions?.some((p) => match(url, p));
  const listen = (name, fn) => window.addEventListener(name, fn, { capture: true, signal: abort.signal });
  globalThis.nutCleanup = () => {
    abort.abort();
    clearTimeout(delay);
    panel.remove();
  };
  let delay;
  const hide = () => {
    clearTimeout(delay);
    panel.style.display = "none";
    panel.onclick = null;
  };
  listen("keydown", (e) => { if (e.key === "Escape") hide(); });
  listen("scroll", hide);
  listen("blur", () => down.clear());
  listen("keydown", (e) => {
    if (e.isTrusted) down.add(e.code);
  });
  listen("keyup", (e) => down.delete(e.code));
  const combos = (id, e) => {
    const mods = ["Alt", "Ctrl", "Shift", "Ins", "Del"].filter(
      (k) => keys[id + k] ?? (id === "prevent" ? k === "Del" : k === "Ins"),
    );
    const held = {
      Alt: e.altKey,
      Ctrl: e.ctrlKey,
      Shift: e.shiftKey,
      Ins: down.has("Insert"),
      Del: down.has("Delete"),
    };
    return (keys[id] ?? id === "prevent") && mods.length && mods.every((k) => held[k]);
  };
  listen("click", (e) => {
    if (!e.isTrusted || e.target === panel || e.defaultPrevented) return;
    const link = e.target.closest?.("a[href]")?.href;
    if (!direct(link) || combos("prevent", e) || e.button > 0) return;
    if (prefs.noCapture && e.target.closest?.("video,audio")) return;
    const ext = new URL(link).pathname.split(".").pop();
    const force =
      combos("force", e) &&
      (!keys.clickOnly || e.detail > 0) &&
      (!keys.skipWeb || !/^(html?|js|css|jpg|gif|png|svg|webp)$/i.test(ext));
    const auto = !!o.extensions && o.extensions.split(/\s+/).some((x) => match(ext, x)) && !blocked(link);
    if (force || auto) {
      e.preventDefault();
      // Keep the browser download usable if the desktop bridge goes away.
      const fallback = () => {
        const a = document.createElement("a");
        a.href = link;
        a.download = e.target.closest?.("a[href]")?.download || "";
        a.click();
      };
      try {
        Promise.resolve(runtime.sendMessage({links:[link]})).then(ok => { if (!ok) fallback(); }, fallback);
      } catch { fallback(); }
    }
  });
  const display = (links, mini, text, x, y, batch = false) => {
    if (!panel.isConnected) document.documentElement.append(panel);
    panel.textContent = mini ? "▶" : "▶ " + text;
    panel.title = text;
    panel.style.display = "block";
    panel.style.left = Math.max(2, Math.min(x, innerWidth - panel.offsetWidth - 5)) + "px";
    panel.style.top = Math.max(2, Math.min(y, innerHeight - panel.offsetHeight - 5)) + "px";
    panel.onclick = (e) => {
      if (!e.isTrusted) return;
      e.stopPropagation();
      if (links.length) {
        Promise.resolve(runtime.sendMessage({links,batch})).then(ok => {
          if (!ok) display([], false, "Check Nut connection", x, y);
        });
      }
      hide();
    };
  };
  const selected = (x,y) => {
    if (prefs.scope === "none" || (prefs.scope === "some" &&
        !prefs.hosts?.some(h => match(location.hostname,h) || match(location.hostname,"*."+h)))) return;
    const links = globalThis.nutSelection();
    if (!links.length) return;
    if (x == null) {
      const rect = getSelection().getRangeAt(0).getBoundingClientRect();
      x = rect.left;
      y = rect.bottom;
    }
    display(links, prefs.links, "Download with Nut (" + links.length + ")", x, y+10, true);
  };
  listen("selectionchange", () => {
    hide();
    if (!getSelection()?.isCollapsed) delay = setTimeout(() => selected(), 220);
  });
  listen("mouseup", (e) => {
    if (!e.isTrusted || e.target === panel || e.button !== 0) return;
    hide();
    if (!e.target.closest?.("input,textarea,[contenteditable]")) selected(e.clientX,e.clientY);
  });
  listen("mouseover", (e) => {
    if (!e.isTrusted || !e.target.matches?.("video,audio")) return;
    hide();
    const el = e.target,
      url = el.currentSrc || el.src,
      rect = el.getBoundingClientRect();
    if (el.mediaKeys || !direct(url)) {
      if (prefs.protectedMedia) display([], prefs.media, "No direct media link", rect.left, rect.top);
      return;
    }
    const ext = new URL(url).pathname.split(".").pop().toUpperCase();
    const type = prefs.types?.find((t) => t.type === ext);
    if ((prefs.types && !type?.on) || prefs.exceptions?.list?.some((p) => match(url, p))) return;
    const size = performance.getEntriesByName(url).at(-1)?.encodedBodySize;
    if (size && size < type?.kb * 1024) return;
    display([url], prefs.media, "Download this " + el.localName, rect.left + 6, rect.top + 5);
  });
};
