// Test the extension's route selection without a real browser, network or registry.
const assert = require("node:assert/strict");
let onClick,
  config,
  sent,
  onAction,
  onMessage,
  options = {},
  menus = [],
  calls = [];
Object.defineProperty(global, "navigator", { value: { userAgent: "Edg/125" }, configurable: true });
global.chrome = {
  proxy: { settings: { get: async () => ({ value: config }) } },
  tabs: { sendMessage: async () => ["https://example.invalid/selected"] },
  runtime: {
    id: "test",
    onMessage: {
      addListener(cb) {
        onMessage = cb;
      },
    },
    onInstalled: { addListener() {} },
    sendNativeMessage: async (host, payload) => {
      assert.equal(host, "app.nut.download");
      if (payload.options) return options;
      sent = payload;
      return { accepted: true };
    },
  },
  contextMenus: {
    removeAll: async () => {
      menus = [];
    },
    create: ({ id }) => menus.push(id),
    onClicked: {
      addListener(fn) {
        onClick = fn;
      },
    },
  },
  scripting: {
    executeScript: async (args) => {
      calls.push(args);
      return [
        {
          result: [
            "https://example.invalid/a.zip",
            "http://example.invalid/b.zip",
            "javascript:bad",
            "http://example.invalid/b.zip",
          ],
        },
      ];
    },
  },
  action: {
    onClicked: {
      addListener(cb) {
        onAction = cb;
      },
    },
    setBadgeText() {},
    setTitle() {},
  },
};
require("../browser/extension/background.js");
async function run() {
  const url = "https://download.invalid/nut.zip";
  for (const [settings, route] of [
    [{ mode: "system" }, { mode: "system" }],
    [{ mode: "direct" }, { mode: "direct" }],
    [
      { mode: "fixed_servers", rules: { singleProxy: { host: "localhost", port: 9080 } } },
      { mode: "http", address: "localhost:9080" },
    ],
    [
      {
        mode: "fixed_servers",
        rules: { proxyForHttps: { host: "127.0.0.1", scheme: "socks5", port: 1080 } },
      },
      { mode: "socks5", address: "127.0.0.1:1080" },
    ],
    [
      { mode: "fixed_servers", rules: { singleProxy: { host: "proxy" }, bypassList: ["*.invalid"] } },
      { mode: "direct" },
    ],
    [
      { mode: "pac_script", pacScript: { url: "https://router.invalid/config.pac" } },
      { mode: "pac", address: "https://router.invalid/config.pac" },
    ],
    [{ mode: "pac_script", pacScript: { data: "unsupported" } }, null],
  ]) {
    config = settings;
    sent = null;
    await onClick({ menuItemId: "send", linkUrl: url }, { incognito: false });
    assert.deepEqual(sent, route ? { url, proxy: route } : null);
  }
  options = { edge: false, chrome: true, menu: { chrome: true } };
  await onAction({ id: 9 });
  assert.deepEqual(menus, []);
  assert.equal(calls.at(-1).args[0].enabled, false);
  options = { edge: true, menu: { chrome: false, chromeAll: true } };
  await onAction({ id: 9 });
  assert.deepEqual(menus, ["all"]);
  assert.deepEqual(calls.at(-2).files, ["panel.js"]);
  config = { mode: "direct" };
  await onClick({ menuItemId: "all" }, { id: 9 });
  assert.deepEqual(sent.links, ["https://example.invalid/a.zip", "http://example.invalid/b.zip"]);
  options = { edge: true, menu: { chrome: true } };
  await onAction({ id: 9 });
  assert.deepEqual(menus, ["send", "selected"]);
  await onClick({ menuItemId: "selected" }, { id: 9 });
  assert.deepEqual(sent.links, ["https://example.invalid/selected"]);
  await onClick({ menuItemId: "send", linkUrl:url }, { id: 9 });
  assert.equal(sent.links, undefined);
  await new Promise((resolve) => onMessage({ links: [url] }, { id: "test", tab: { id: 9 } }, resolve));
  assert.deepEqual(sent, { url, proxy: { mode: "direct" } });
  require("../browser/extension/panel.js");
  let events = {};
  global.window = { addEventListener: (name, cb) => (events[name] = cb) };
  global.document = { createElement: () => ({ style: {}, remove() {} }), documentElement: { append() {} } };
  chrome.runtime.sendMessage = (data) => { sent = data; return Promise.resolve(true); };
  nutPanel({
    enabled: true,
    keys: { prevent: true, preventCtrl: true, preventDel: false },
    extensions: "ZIP",
    exceptions: ["https://skip.invalid/*"],
  });
  const tryLink = (href, ctrlKey = false) => {
    sent = null;
    events.click({
      isTrusted: true,
      ctrlKey,
      target: { closest: (selector) => (selector === "a[href]" ? { href } : null) },
      preventDefault() {},
    });
    return sent;
  };
  assert.deepEqual(tryLink(url), { links: [url] });
  assert.equal(tryLink(url, true), null);
  assert.equal(tryLink("https://skip.invalid/a.zip"), null);
  assert.equal(tryLink("https://example.invalid/a.html"), null);
  console.log("7 browser routes, menu preferences, batch, panel and keyboard checks passed");
}
run().catch((e) => {
  console.error(e);
  process.exitCode = 1;
});
