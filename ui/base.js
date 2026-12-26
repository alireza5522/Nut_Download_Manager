"use strict";
const $ = (id) => document.getElementById(id);
// Both native WebKit ports use a private message handler on the local document.
const windowsHost = !!window.chrome?.webview;
const app = window.chrome?.webview ?? Object.assign(new EventTarget(), {
  postMessage(value) { window.webkit.messageHandlers.nut.postMessage(JSON.stringify(value)); },
});
if (!windowsHost) {
  window.nutReceive = (data) => app.dispatchEvent(new MessageEvent("message", { data }));
}
const paths = {
  add: "M12 5v14M5 12h14",
  close: "M6 6l12 12M6 18 18 6",
  resume: "M7 4.8a1 1 0 0 1 1.5-.85l11 7.2a1 1 0 0 1 0 1.7L8.5 20A1 1 0 0 1 7 19z",
  pause: "M6 4h3.5v16H6zM14.5 4H18v16h-3.5z",
  pauseAll: "M3 5h12m-12 5h12M3 15h6m-6 5h6m5-5v5m5-5v5",
  remove: "M3 6h18M9 6V3h6v3m-10 0 1 13q0 2 2 2h8q2 0 2-2l1-13M10 10v7m4-7v7",
  clear: "M3 6h18M9 6V3h6v3m-10 0 1 13q0 2 2 2h8q2 0 2-2l1-13M9 13l2 2 4-5",
  start: "M3 5h17M3 10h10M3 15h7M3 20h7m5-7 6 4-6 4z",
  stop: "M3 5h17M3 10h10M3 15h7M3 20h7m5-6h6v6h-6z",
  schedule: "M4 5h16v15H4zM4 10h16M8 3v4m8-4v4M9 15l2 2 4-4",
  settings:
    "M10 3h4l.6 2.4 2 .9L19 5l2 3.5-2 1.6v3.8l2 1.6-2 3.5-2.4-1.3-2 .9L14 21h-4l-.6-2.4-2-.9L5 19l-2-3.5 2-1.6v-3.8L3 8.5 5 5l2.4 1.3 2-.9zM15 12a3 3 0 1 1-6 0 3 3 0 0 1 6 0z",
  all: "M12 3v12m-5-5 5 5 5-5M4 15v4q0 2 2 2h12q2 0 2-2v-4",
  active: "M2 12h5l4-9 4 18 3-9h4",
  finished: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM8 12l3 3 5-6",
  pending: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM12 7v5l3 2",
  archive: "M4 4h16v5H4zM5 9v11h14V9M10 13h4",
  document: "M5 3h9l5 5v13H5zM14 3v6h5M9 13h6m-6 4h5",
  music: "M10 17V6l10-3v12M10 10l10-3M10 17a3.5 3 0 1 0 0 .1M20 15a3.5 3 0 1 0 0 .1",
  video: "M3 6h13v13H3zM16 10l5-3v11l-5-3z",
  program: "M3 5h18v15H3zM3 10h18M7 7.5h.2M10 7.5h.2",
  image: "M3 4h18v16H3zM3 17l6-6 5 5 3-3 4 4M15 8h.1",
  other: "M5 3h9l5 5v13H5zM14 3v6h5",
  search: "M17 10a7 7 0 1 1-14 0 7 7 0 0 1 14 0zM15 15l6 6",
  reveal: "M3 6q0-2 2-2h5l3 3h6q2 0 2 2v10H3zM3 10h18",
  more: "M5 12h.2M12 12h.2M19 12h.2",
  up: "M6 14l6-6 6 6",
  down: "M6 10l6 6 6-6",
  copy: "M8 8h12v13H8zM15 8V3H3v12h5",
  moon: "M21 14A9 9 0 0 1 10 3a9 9 0 1 0 11 11z",
  sun: "M17 12a5 5 0 1 1-10 0 5 5 0 0 1 10 0zM12 2v2m0 16v2M2 12h2m16 0h2M5 5l1 1m12 12 1 1M5 19l1-1M18 6l1-1",
  failed: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM12 7v6m0 3v.1",
  speed: "M3 18a10 10 0 1 1 18 0zM12 14l5-6M6 14h1m10 0h1",
  info: "M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0zM12 11v5m0-9v.1",
};
paths.later = paths.pending;
paths.queue = paths.start;
paths.browse = paths.reveal;
const icons = {
  archive: "#db922b",
  document: "#5089e9",
  music: "#b36bda",
  video: "#e06479",
  program: "#6076e5",
  image: "#1ea787",
  other: "#8495ae",
};
function icon(key, n = 18, color = "currentColor") {
  const d = paths[key] || paths.other;
  return `<svg width="${n}" height="${n}" viewBox="0 0 24 24" fill="none" stroke="${color}" stroke-linecap="round" stroke-linejoin="round" stroke-width="${key == "more" ? 3.5 : 1.75}" aria-hidden="true">${["resume", "pause", "remove", "schedule", "settings"].includes(key) ? `<path class="shade" fill="currentColor" fill-opacity=".12" d="${d}"/>` : ""}<path d="${d}"/></svg>`;
}
const labels = {
  network: ["چندشبکه‌ای", "Multi-Network"],
  add: ["افزودن لینک", "Add URL"],
  resume: ["ادامه", "Resume"],
  pause: ["توقف", "Pause"],
  pauseAll: ["توقف همه", "Pause all"],
  remove: ["حذف", "Delete"],
  clear: ["پاک‌سازی", "Clear done"],
  start: ["شروع صف", "Start queue"],
  stop: ["توقف صف", "Stop queue"],
  schedule: ["زمان‌بندی", "Scheduler"],
  settings: ["تنظیمات", "Options"],
  all: ["همهٔ دانلودها", "All downloads"],
  active: ["در حال دانلود", "Downloading"],
  pending: ["ناتمام", "Unfinished"],
  finished: ["تکمیل‌شده", "Completed"],
  failed: ["ناموفق", "Failed"],
  queue: ["صف دانلود", "Queue"],
  types: ["نوع فایل", "File type"],
  archive: ["فشرده", "Archives"],
  document: ["اسناد", "Documents"],
  music: ["موسیقی", "Music"],
  program: ["برنامه‌ها", "Programs"],
  video: ["ویدئو", "Video"],
  image: ["تصاویر", "Images"],
  other: ["سایر", "Other"],
  search: ["جستجو در دانلودها", "Search downloads"],
  moon: ["حالت تاریک", "Dark mode"],
  sun: ["حالت روشن", "Light mode"],
  name: ["نام فایل", "File name"],
  total: ["حجم", "Size"],
  state: ["وضعیت", "Status"],
  rate: ["سرعت", "Speed"],
  eta: ["زمان مانده", "Time left"],
  ready: ["صف فعال", "Queue active"],
  off: ["صف متوقف", "Queue stopped"],
  running: ["در حال دریافت", "Downloading"],
  waiting: ["برای بعد", "For later"],
  queued: ["در صف", "Queued"],
  paused: ["متوقف", "Paused"],
  joining: ["ترکیب بخش‌ها", "Merging"],
  stopping: ["در حال توقف", "Stopping"],
  connecting: ["اتصال…", "Connecting…"],
  retry: ["تلاش مجدد", "Retry"],
  empty: ["اولین دانلود را شروع کنید", "Start your first download"],
  hint: [
    "لینک فایل را با Ctrl + V بچسبانید یا از دکمهٔ زیر استفاده کنید.",
    "Paste a file link with Ctrl + V or use the button below.",
  ],
  nothing: ["دانلودی پیدا نشد", "No downloads found"],
  different: ["جستجو یا دستهٔ دیگری را امتحان کنید.", "Try a different search or category."],
  close: ["بستن", "Close"],
  cancel: ["انصراف", "Cancel"],
  confirm: ["تأیید", "Confirm"],
  save: ["ذخیره", "Save"],
  folder: ["مسیر ذخیره", "Save to"],
  browse: ["انتخاب پوشه", "Browse"],
  reveal: ["نمایش در پوشه", "Show in folder"],
  copy: ["کپی لینک", "Copy URL"],
  copied: ["لینک کپی شد", "URL copied"],
  up: ["اولویت بالاتر", "Move up"],
  down: ["اولویت پایین‌تر", "Move down"],
  later: ["دانلود بعداً", "Download later"],
  now: ["شروع دانلود", "Download now"],
  links: ["آدرس فایل‌ها، هر لینک در یک خط", "File URLs, one per line"],
  custom: ["نام فایل (اختیاری)", "File name (optional)"],
  description: ["توضیحات", "Description"],
  auto: ["تشخیص خودکار", "Automatic"],
  added: ["تاریخ افزودن", "Added"],
  info: ["جزئیات", "Properties"],
  done: ["دریافت‌شده", "Downloaded"],
  yes: ["بله", "Yes"],
  no: ["خیر", "No"],
  resumable: ["ادامه‌پذیر", "Resumable"],
  parts: ["اتصال‌ها", "Connections"],
  files: ["فایل", "files"],
  parallel: ["دانلود هم‌زمان (۱ تا ۶)", "Concurrent files (1–6)"],
  connections: ["اتصال برای هر فایل (۱ تا ۱۶)", "Connections per file (1–16)"],
  limit: ["سقف سرعت کل (KiB/s)", "Total speed limit (KiB/s)"],
  zero: ["برای سرعت نامحدود عدد صفر را وارد کنید.", "Use 0 for unlimited speed."],
  defaultFolder: ["پوشهٔ پیش‌فرض", "Default download folder"],
  scheduleHint: [
    "زمان‌ها بر اساس ساعت این رایانه‌اند. برای اجرای برنامهٔ زمان‌بندی، Nut باید باز باشد. شروع صف دانلودهای «برای بعد» را هم فعال می‌کند.",
    "Times use the local clock. Keep Nut open. Starting the queue also starts items saved for later.",
  ],
  startAt: ["شروع خودکار صف", "Start queue at"],
  stopAt: ["توقف خودکار صف", "Stop queue at"],
  reset: ["لغو زمان‌بندی", "Clear schedule"],
  invalidTime: [
    "زمان آینده و ترتیب شروع و توقف را بررسی کنید.",
    "Choose future times with stop after start.",
  ],
  removeHint: [
    "موارد انتخاب‌شده و بخش‌های ناتمام آن‌ها پاک می‌شوند. فایل‌های کامل روی دیسک باقی می‌مانند.",
    "Remove selected entries and their partial data? Completed files stay on disk.",
  ],
  clearHint: [
    "تاریخچهٔ دانلودهای کامل پاک شود؟ فایل‌های روی دیسک باقی می‌مانند.",
    "Clear completed entries? Files stay on disk.",
  ],
  invalid: ["لینک مستقیم HTTP یا HTTPS وارد کنید.", "Enter a direct HTTP or HTTPS link."],
  selected: ["انتخاب‌شده", "selected"],
  url: ["آدرس فایل", "URL"],
  details: ["نمایش جزئیات", "Details"],
  laterHint: [
    "با «شروع صف» می‌توانید دانلودهای ذخیره‌شده برای بعد را آغاز کنید.",
    "Use Start queue to start files saved for later.",
  ],
  unavailable: [
    "کپی خودکار ممکن نیست. لینک را در جزئیات انتخاب کنید.",
    "Select the URL in Properties to copy it.",
  ],
  restart: [
    "این سرور ادامهٔ مطمئن را پشتیبانی نمی‌کند. دریافت از ابتدا شروع می‌شود.",
    "This server cannot resume safely. Resuming will restart this file.",
  ],
  soon: ["زمان‌بندی فعال", "Scheduled"],
};

let lib,
  params,
  fa,
  started = false,
  timer;
const languages = Object.entries(JSON.parse(String.raw`/*LANGUAGES*/`));
let dictionary = {},
  language = "en";
const tr = (en, ir) => (fa ? ir : (dictionary[en] ?? en));
const t = (k) => (labels[k] ? tr(labels[k][1], labels[k][0]) : k);
const esc = (v) =>
  String(v ?? "")
    .replaceAll("&", "&amp;")
    .replaceAll("<", "&lt;")
    .replaceAll(">", "&gt;")
    .replaceAll('"', "&quot;")
    .replaceAll("'", "&#39;");
const send = (op, data = {}) => app.postMessage({ op, ...data });
const child = (kind, title, args = {}) => send("window", { kind, title, ...args });
const qname = (q) =>
  q.id === "main"
    ? tr("Main download queue", "صف اصلی دانلود")
    : q.id === "sync"
      ? tr("Synchronization queue", "صف همگام‌سازی")
      : q.name;
const job = (id) => lib.jobs.find((j) => j.id === id);
let dateFormat;
const fmtDate = (n) => (n ? dateFormat.format(n) : "");
const units = ["Bytes", "KB", "MB", "GB", "TB", "PB"];
function bytes(n, precise = false) {
  if (n == null) return "";
  const i = Math.max(0, Math.min(5, Math.floor(Math.log2(Math.max(1, n)) / 10)));
  return (n / 1024 ** i).toFixed(i === 0 ? 0 : precise ? 3 : 2) + "  " + units[i];
}
const eta = (j) => (j.rate && j.total ? Math.ceil(Math.max(0, j.total - j.done) / j.rate) : 0);
function time(n) {
  if (!n) return "";
  return (
    (n >= 3600 ? Math.floor(n / 3600) + ":" : "") +
    [Math.floor(n / 60) % 60, n % 60].map((x) => String(x).padStart(2, "0")).join(":")
  );
}
const percent = (j) => (j.state === "finished" ? 100 : j.total ? Math.min(100, (j.done * 100) / j.total) : 0);
const opts = (items, val) =>
  items
    .map(([v, k]) => `<option value="${esc(v)}" ${v == val ? "selected" : ""}>${esc(k)}</option>`)
    .join("");
const act = (id, text, attr = "") => `<button type="button" data-do="${id}" ${attr}>${esc(text)}</button>`;
const tick = (id, text, checked = false, attr = "") =>
  `<label class="check"><input type="checkbox" id="${id}" ${checked ? "checked" : ""} ${attr}><bdi>${esc(text)}</bdi></label>`;
const input = (id, value = "", attr = "") => `<input id="${id}" value="${esc(value)}" ${attr}>`;
const select = (id, items, value, attr = "") => `<select id="${id}" ${attr}>${opts(items, value)}</select>`;
const val = (k) => $(k).value.trim();
const checked = (k) => $(k).checked;
const disabled = (b) => (b ? "disabled" : "");
const replace = (el, html) => {
  if (el._html !== html) {
    el.innerHTML = html;
    el._html = html;
  }
};
const saveSettings = (patch) => send("settings", { data: { ...lib.settings, ...patch } });
const display = (patch) => saveSettings({ display: { ...lib.settings.display, ...patch } });
function notice(msg) {
  let e = $("notice");
  e.hidden = false;
  e.textContent = msg;
  clearTimeout(timer);
  timer = setTimeout(() => (e.hidden = true), 4200);
}
function promptBox(title, body, ok = null, name = "OK") {
  const d = $("prompt");
  if (d.open) d.close();
  d.innerHTML = `<form id="mini"><div class="caption">${esc(title)}</div><div class="message">${body}</div><div class="controls"><button type="submit" class="default">${esc(ok ? name : t("close"))}</button>${ok ? act("dismiss", t("cancel")) : ""}</div></form>`;
  $("mini").onsubmit = (e) => {
    e.preventDefault();
    d.close();
    ok?.();
  };
  d.showModal();
  d.querySelector("input,textarea")?.focus();
}
const ask = (title, msg, ok) => promptBox(title, `<p dir="auto">${esc(msg)}</p>`, ok);
const showInfo = (title, msg) => promptBox(title, `<p dir="auto">${esc(msg)}</p>`);
const systemName = () => windowsHost ? tr("Windows / browser settings", "تنظیمات ویندوز و مرورگر") : tr("Environment / browser settings", "\u062a\u0646\u0638\u06cc\u0645\u0627\u062a \u0645\u062d\u06cc\u0637 \u0648 \u0645\u0631\u0648\u0631\u06af\u0631");
function routeName(p) {
  if (!p || p.mode === "system") return systemName();
  if (p.mode === "direct") return tr("Direct connection", "اتصال مستقیم");
  return p.mode.toUpperCase() + " · " + p.address;
}
Object.assign(paths, {
  resume: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0 M12 6v11m-5-5 5 5 5-5",
  pause: "M22 12a10 10 0 1 1-20 0 10 10 0 0 1 20 0 M9 9h6v6H9z",
  pauseAll:
    "M5 11V5a1.5 1.5 0 0 1 3 0v5-7a1.5 1.5 0 0 1 3 0v7-8a1.5 1.5 0 0 1 3 0v8-6a1.5 1.5 0 0 1 3 0v7l1-3a1.8 1.8 0 0 1 3 1l-2 8q-2 6-7 6t-7-6z",
  clear: "M5 6l1 14q0 1 1 1h10q1 0 1-1l1-14M3 6V3h6l1-2h4l1 2h6v3z M9 13l2 2 4-5",
  schedule:
    "M21 13A9 9 0 1 1 3 13a9 9 0 0 1 18 0 M5 7 3 5q-1-2 1-3t4 1l1 2M15 5l1-2q3-3 5 0l-2 4M8 11l4 3 4-5",
  start: "M5 19H3V3h15v2M12 21H7V7h15v8M17 13v9m-4-4 4 4 4-4",
  stop: "M5 19H3V3h15v2M11 21H7V7h15v4M14 14h8v8h-8z",
  tell: "M5 12q-4-1-3 2l1 6q0 2 3 2h12V10l-3-1-3-6q-3-4-4 0v6H4q-3 1 1 3z M18 9h4v13h-4z",
  add: "M10 3h4v7h7v4h-7v7h-4v-7H3v-4h7z",
});
Object.assign(labels, {
  tasks: ["وظایف", "Tasks"],
  file: ["فایل", "File"],
  downloads: ["دانلودها", "Downloads"],
  view: ["نمایش", "View"],
  help: ["راهنما", "Help"],
  registration: ["ثبت برنامه", "Registration"],
  add: ["افزودن لینک", "Add URL"],
  pause: ["توقف", "Stop"],
  pauseAll: ["توقف همه", "Stop All"],
  clear: ["حذف کامل‌ها", "Delete Completed"],
  settings: ["تنظیمات", "Options"],
  start: ["شروع صف", "Start Queue"],
  stop: ["توقف صف", "Stop Queue"],
  tell: ["معرفی به دوست", "Tell a Friend"],
  all: ["همه دانلودها", "All Downloads"],
  archive: ["فشرده", "Compressed"],
  finished: ["تکمیل‌شده", "Finished"],
  complete: ["کامل", "Complete"],
  grab: ["پروژه‌های دریافت", "Grabber projects"],
  queues: ["صف‌ها", "Queues"],
  category: ["دسته‌بندی‌ها", "Categories"],
  name: ["نام فایل", "File Name"],
  queueCol: ["صف", "Q"],
  eta: ["زمان مانده", "Time left"],
  rate: ["سرعت انتقال", "Transfer rate"],
  referer: ["ارجاع‌دهنده", "Referer"],
  parent: ["صفحهٔ مبدأ", "Parent web page"],
  tried: ["آخرین تلاش", "Last Try Date"],
  added: ["تاریخ افزودن", "Date Added"],
  running: ["دریافت داده…", "Receiving data…"],
  waiting: ["در انتظار", "Waiting"],
  batch: ["دانلود گروهی", "Add batch download"],
  address: ["نشانی", "Address"],
  auth: ["استفاده از احراز هویت", "Use authorization"],
  login: ["نام کاربری", "Login"],
  password: ["رمز عبور", "Password"],
  newAddress: ["ورود نشانی جدید برای دانلود", "Enter new address to download"],
  fileInfo: ["مشخصات دانلود", "Download File Info"],
  now: ["شروع دانلود", "Start Download"],
  later: ["دانلود بعداً", "Download Later"],
  again: ["دانلود مجدد", "Redownload"],
  speed: ["محدودیت سرعت", "Speed Limiter"],
  status: ["وضعیت دانلود", "Download status"],
  after: ["پس از تکمیل", "Options on completion"],
  apply: ["اعمال", "Apply"],
  proxy: ["پراکسی / ساکس", "Proxy / Socks"],
  connection: ["اتصال", "Connection"],
  general: ["عمومی", "General"],
  types: ["نوع فایل‌ها", "File types"],
  sites: ["ورود به سایت‌ها", "Sites Logins"],
  vpn: ["اتصال / VPN", "Dial Up / VPN"],
  sounds: ["صداها", "Sounds"],
  config: ["تنظیمات Nut Download Manager", "Nut Download Manager Configuration"],
});

const iconCache = new Map(),
  requested = new Set();
let iconScheduled = false;
function fileIcon(name, n = 16) {
  const ext = /\.([a-z0-9]{1,24})$/i.exec(name)?.[1]?.toLowerCase() || "";
  const key = n + "." + ext;
  if (!iconCache.has(key)) {
    requested.add(key);
    if (!iconScheduled) {
      iconScheduled = true;
      queueMicrotask(() => {
        iconScheduled = false;
        const keys = [...requested];
        requested.clear();
        for (const k of keys) iconCache.set(k, "");
        for (let i = 0; i < keys.length; i += 500) send("icons", { keys: keys.slice(i, i + 500) });
      });
    }
  }
  const src = iconCache.get(key);
  return `<span class="shellIcon" data-ext="${key}" style="width:${n}px;height:${n}px">${src ? `<img src="${src}" alt="">` : picture("other")}</span>`;
}
function applyIcon({ icon, data, png }) {
  if (png) {
    const src = "data:image/png;base64," + png;
    iconCache.set(icon, src);
    document.querySelectorAll('.shellIcon[data-ext="' + icon + '"]').forEach((el) => {
      const image = new Image();
      image.src = src;
      image.alt = "";
      el.replaceChildren(image);
    });
    return;
  }
  const c = document.createElement("canvas");
  c.width = c.height = parseInt(icon);
  c.getContext("2d").putImageData(new ImageData(new Uint8ClampedArray(data), c.width, c.height), 0, 0);
  const src = c.toDataURL();
  iconCache.set(icon, src);
  document.querySelectorAll(`[data-ext="${icon}"]`).forEach((el) => {
    el.innerHTML = `<img src="${src}" alt="">`;
  });
}
function labelCategory(k) {
  return rules()[k]?.name || (k.startsWith("@") ? k.slice(1) : t(k === "other" ? "general" : k));
}
function categories() {
  return [
    ...new Set([
      "other",
      ...cats,
      "image",
      ...lib.jobs.map((j) => j.category),
      ...Object.keys(lib.settings.display.paths || {}),
    ]),
  ].map((k) => [k, labelCategory(k)]);
}

function limited(j) {
  return (
    lib.quota.enabled &&
    lib.quota.used >= lib.quota.mb * 1048576 &&
    ["queued", "running"].includes(j.state) &&
    j.phase !== "joining"
  );
}
function limitText() {
  return tr("Download limit reached", "سقف دانلود پر شده است");
}
