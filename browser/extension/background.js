// Read the browser's effective rule for this link. Never alter browser settings.
function route(value, url) {
  switch (value.mode) {
    case "system":
    case "auto_detect":
      return { mode: "system" };
    case "direct":
      return { mode: "direct" };
    case "pac_script":
      if (!/^https?:\/\//i.test(value.pacScript?.url || ""))
        throw Error("Inline PAC scripts are not supported. Select an HTTP proxy in Nut.");
      return { mode: "pac", address: value.pacScript.url };
    case "fixed_servers":
      break;
    default:
      throw Error("Unsupported proxy mode");
  }
  const r = value.rules || {},
    dest = new URL(url);
  const local = /^(localhost|127\..*|\[::1\])$/i.test(dest.hostname);
  if (local && !(r.bypassList || []).includes("<-loopback>")) return { mode: "direct" };
  for (let rule of r.bypassList || []) {
    rule = rule.trim().toLowerCase();
    if (rule === "<-loopback>") continue;
    if (rule === "<local>") {
      if (!/[.:]/.test(dest.hostname)) return { mode: "direct" };
      continue;
    }
    const pair = rule.split("://");
    if (pair.length > 1 && dest.protocol !== pair.shift() + ":") continue;
    rule = pair[0];
    if (rule.includes("/")) throw Error("CIDR exceptions need manual proxy selection");
    if (rule.startsWith(".")) rule = "*" + rule;
    const match =
      rule.endsWith("]") || !rule.includes(":")
        ? dest.hostname
        : dest.hostname + ":" + (dest.port || (dest.protocol === "https:" ? 443 : 80));
    if (
      new RegExp(
        "^" +
          rule
            .split("*")
            .map((p) => p.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"))
            .join(".*") +
          "$",
        "i",
      ).test(match)
    )
      return { mode: "direct" };
  }
  const server =
    r.singleProxy || (dest.protocol === "https:" ? r.proxyForHttps : r.proxyForHttp) || r.fallbackProxy;
  if (!server) return { mode: "direct" };
  const mode = server.scheme || "http",
    port = server.port || { http: 80, https: 443, socks4: 1080, socks5: 1080 }[mode];
  if (!port || !server.host || !["http", "https", "socks4", "socks5"].includes(mode))
    throw Error("Unsupported proxy type");
  const host =
    server.host.includes(":") && !server.host.startsWith("[") ? "[" + server.host + "]" : server.host;
  return { mode, address: host + ":" + port };
}
const firefox = !!globalThis.browser?.runtime?.getBrowserInfo;
const api = firefox ? browser : chrome;
const family = firefox ? "firefox" : "chrome";
const agent = navigator.userAgent;
const product = firefox ? family : /Edg\//.test(agent) ? "edge" : /OPR\//.test(agent) ? "opera"
  : navigator.brave ? "brave" : /Vivaldi\//.test(agent) ? "vivaldi" : "chrome";
const native = (data) => api.runtime.sendNativeMessage("app.nut.download", data);

function firefoxRoute(value, url) {
  switch (value.proxyType) {
    case "none": return {mode:"direct"};
    case "system":
    case "autoDetect": return {mode:"system"};
    case "autoConfig": return route({mode:"pac_script",pacScript:{url:value.autoConfigUrl}},url);
    case "manual": break;
    default: throw Error("Unsupported Firefox proxy configuration");
  }
  const http = value.httpProxyAll || url.startsWith("http:") ? value.http : value.ssl;
  const address = http || value.socks;
  if (!address) return {mode:"direct"};
  const server = new URL(address.includes("://") ? address : "http://" + address);
  const scheme = http ? "http" : value.socksVersion === 4 ? "socks4" : "socks5";
  return route({mode:"fixed_servers",rules:{
    singleProxy:{host:server.hostname,port:Number(server.port),scheme},
    bypassList:(value.passthrough || "").split(/[,;\s]+/).filter(Boolean),
  }},url);
}
function feedback(message) {
  api.action.setBadgeText({text:message ? "!" : ""});
  api.action.setTitle({title:message || "Nut Download Manager"});
}
let cached, expires = 0;
async function readOptions(force = false) {
  if (force || Date.now() >= expires) {
    expires = Date.now() + 30000;
    cached = native({options:true}).then((o) => {
      if (!o || o.accepted === false) throw Error("Check the Nut bridge installation");
      return {...o, enabled:(o[product] ?? o[family]) !== false};
    });
  }
  return cached;
}
async function menus(o) {
  await api.contextMenus.removeAll();
  if (!o.enabled) return;
  if (o.menu?.[family] !== false) {
    api.contextMenus.create({
      id:"send",title:"Download with Nut",contexts:["link","image","audio","video","selection"],
    });
    api.contextMenus.create({
      id:"selected",title:"Download selected links with Nut",contexts:["selection"],
    });
  }
  if (o.menu?.[family+"All"]) api.contextMenus.create({
    id:"all",title:"Download all links with Nut",contexts:["page","link","selection"],
  });
}
async function refresh() {
  try {
    await menus(await readOptions(true));
    feedback("");
  } catch (e) {
    await menus({enabled:true});
    feedback(e.message);
  }
}
api.runtime.onInstalled.addListener(refresh);
api.runtime.onStartup?.addListener(refresh);

function validLink(s) {
  if (typeof s !== "string" || s.length > 16384 || !/^https?:\/\/[^\s"\\]+$/i.test(s)) return false;
  try {
    const u = new URL(s);
    return !u.username && !u.password;
  } catch { return false; }
}
async function sendLinks(links, tab, batch = false) {
  const urls = [...new Set(links.filter(validLink))];
  if (!urls.length) throw Error("No direct links found");
  const prefs = await readOptions();
  if (!prefs.enabled) throw Error("Integration is disabled in Nut");
  const payload = {url:urls[0]};
  if (batch || urls.length>1) payload.links = urls;
  if (prefs.browserProxy !== false) {
    const {value} = await api.proxy.settings.get(firefox ? {} : {incognito:!!tab?.incognito});
    const routes = urls.map((url) => (firefox ? firefoxRoute : route)(value,url));
    if (routes.some((r) => r.mode !== routes[0].mode || r.address !== routes[0].address))
      throw Error("Different proxy routes. Send the links in separate groups.");
    payload.proxy = routes[0];
  }
  if (urls.length>500 || new TextEncoder().encode(JSON.stringify(payload)).length>29000)
    throw Error("Too many links. Select a smaller group.");
  if (!(await native(payload))?.accepted) throw Error("Check the Nut bridge installation and the selected address");
  feedback("");
}
api.contextMenus.onClicked.addListener(async (info,tab) => {
  try {
    const single = info.menuItemId === "send";
    const direct = info.linkUrl || info.srcUrl;
    if (single && direct) return await sendLinks([direct],tab);
    const target = {tabId:tab.id, frameIds:[info.frameId ?? 0]};
    let links;
    if (info.menuItemId === "all") {
      const [{result}] = await api.scripting.executeScript({target,func:()=>Array.from(document.links,a=>a.href)});
      links = result;
    } else {
      try {
        links = await api.tabs.sendMessage(tab.id,{nutSelection:true},{frameId:info.frameId ?? 0});
      } catch {
        links = info.selectionText?.match(/https?:\/\/[^\s<>"']+/gi) || [];
      }
    }
    await sendLinks(single ? links.slice(0,1) : links,tab,!single);
  } catch (e) { feedback(e.message); }
});
api.action.onClicked?.addListener(async (tab) => {
  try {
    const options = await readOptions(true);
    await menus(options);
    const target = {tabId:tab.id};
    await api.scripting.executeScript({target,files:["panel.js"]});
    await api.scripting.executeScript({target,func:(prefs)=>globalThis.nutPanel(prefs),args:[options]});
    feedback("");
  } catch (e) { feedback(e.message); }
});
api.runtime.onMessage?.addListener((msg,sender,reply) => {
  if (sender.id !== api.runtime.id || !sender.tab) return;
  if (msg?.options) {
    readOptions().then(reply).catch((e) => {
      feedback(e.message);
      reply({enabled:false});
    });
  } else if (Array.isArray(msg?.links)) {
    sendLinks(msg.links,sender.tab,msg.batch === true).then(()=>reply(true)).catch((e)=>{
      feedback(e.message);
      reply(false);
    });
  } else return;
  return true;
});
