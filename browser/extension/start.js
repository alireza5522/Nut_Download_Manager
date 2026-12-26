// Loaded once per permitted frame. The background shares one options read across tabs.
(() => {
  const api = globalThis.browser?.runtime || chrome.runtime;
  api.onMessage.addListener((msg, sender, reply) => {
    if (sender.id === api.id && msg?.nutSelection) reply(globalThis.nutSelection());
  });
  api.sendMessage({options:true}).then((prefs) => {
    if (prefs?.enabled) globalThis.nutPanel(prefs);
  }).catch(() => {});
})();
