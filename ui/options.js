"use strict";
const standardTypes =
  "3GP 7Z AAC ACE AIF APK ARJ ASF AVI BIN BZ2 EXE GZ GZIP IMG ISO LZH M4A M4V MKV MOV MP3 MP4 MPA MPE MPEG MPG MSI MSU OGG OGV PDF PLJ PPS PPT QT R0* R1* RA RAR RM RMVB SEA SIT SITX TAR TIF TIFF WAV WMA WMV Z ZIP";
const standardSites =
  "*.update.microsoft.com download.windowsupdate.com *.download.windowsupdate.com siteseal.thawte.com ecom.cimetz.com *.voice2page.com";
const addressDefaults =
  "*.akamaihd.net/*.mp3 *.akamaihd.net/*.zip *.appspot.com/*/audio/*.mp3 *.appspot.com/*/Sounds/* *.ask.com/*toolbar/*config*.zip *.cloudfront.net/game/*/res/*.bin *.cloudfront.net/game/*/res/*.zip *.cox.com/*.gz *.download.windowsupdate.com/* *.farmville.com/*.gz *.farmville.com*/sounds/*.mp3"
    .split(" ")
    .map((s) => "http://" + s);
const browserNames = [
  "Apple Safari",
  "Google Chrome",
  "Internet Explorer",
  "Microsoft Edge",
  "Microsoft Edge Legacy",
  "Mozilla Firefox",
  "Opera",
  "Brave",
  "Vivaldi",
];
const mediaDefaults = "FLV MP3 MP4 M4A MPG MPEG AVI WAV MOV MKV WEBM OGG WMV AAC"
  .split(" ")
  .map((type) => ({ type, on: true, kb: type === "MP3" ? 50 : 0 }));
const powers = [1, 2, 4, 8, 16, 32];
const ob = (key, text, attr = "") => `<button type="button" data-opt="${key}" ${attr}>${esc(text)}</button>`;
const radioOpt = (id, group, text, on) =>
  `<label class="check"><input type=radio name="${group}" id="${id}" ${on ? "checked" : ""}><bdi>${esc(text)}</bdi></label>`;
const numOpt = (id, v, min, max) => input(id, v, `type=number min=${min} max=${max} required class=num`);
const listOpt = (id, items, v, attr = "") =>
  select(
    id,
    items.map((x) => [x, x]),
    v,
    attr,
  );
const headerOpt = (ico, en, ir, extra = "") =>
  `<div class="section"><span class="optIcon">${ico}</span><div class="wide">${esc(tr(en, ir))}</div>${extra}</div>`;
const gridOpt = (id, cols) =>
  `<div class="prefGrid ${id}Grid"><table><thead><tr>${cols.map((c) => `<th>${esc(c)}</th>`).join("")}</tr></thead><tbody id="${id}"></tbody></table></div>`;
const lineOpt = (content, cls = "") => `<div class="line ${cls}">${content}</div>`;
const rightOpt = (text, key, label) =>
  lineOpt(text + ob(key, label || tr("Edit...", "ویرایش…")), "alignRight");
const optNew = () => tr("New", "جدید"),
  optDelete = () => tr("Delete", "حذف"),
  optAdd = () => tr("Add", "افزودن"),
  optBrowse = () => tr("Browse...", "انتخاب…");
let pref,
  optSelection = {},
  optBack,
  optSubmit,
  openingFile,
  saveKey = "other";
const opOpen = (kind, en, ir, payload, callback) => {
  optBack = callback;
  child("opt" + kind, tr(en, ir), { payload });
};
const opDisable = (k, b) => {
  root.querySelector(`[data-opt="${k}"]`).disabled = !!b;
};
function opTable(id, rows, render, selectRow, edit) {
  const el = $(id);
  el.innerHTML = rows
    .map(
      (r, i) =>
        `<tr class="${optSelection[id] === i ? "picked" : ""}" tabindex=0 data-idx="${i}">${render(r, i)
          .map((c) => `<td>${c}</td>`)
          .join("")}</tr>`,
    )
    .join("");
  const choose = (e) => {
    const tr = e.target.closest("tr");
    if (!tr || e.target.matches("input")) return;
    el.querySelector(".picked")?.classList.remove("picked");
    tr.classList.add("picked");
    optSelection[id] = +tr.dataset.idx;
    selectRow(optSelection[id]);
  };
  el.onclick = choose;
  el.ondblclick = (e) => {
    if (edit && !e.target.matches("input")) {
      choose(e);
      edit();
    }
  };
  el.onkeydown = (e) => {
    if (e.key === "Enter" && !e.target.matches("input")) {
      e.preventDefault();
      choose(e);
      edit?.();
    }
  };
  selectRow(optSelection[id]);
}
function wireOptions(actions) {
  root.addEventListener("click", (e) => {
    const b = e.target.closest("[data-opt]");
    if (b && !b.disabled) actions[b.dataset.opt]?.();
  });
}
function settingsForm() {
  page = "settings";
  const s = lib.settings,
    d = s.display,
    p = s.proxy;
  pref = structuredClone(d.options || {});
  pref.browsers ??= browserNames.map((name) => ({ name, on: s.browser }));
  pref.servers ??= [];
  pref.logins ??= [];
  pref.sounds ??= Array.from({ length: 4 }, () => ({ file: "", on: false }));
  pref.exceptions ??= { ask: true, list: addressDefaults.slice() };
  pref.progress = {
    start: s.progress ? pref.progress?.start || "normal" : "off",
    speed: !d.hideSpeed,
    after: !d.hideAfter,
    buttons: !d.hideButtons,
  };
  pref.extra = { tray: !!d.trayIcon, parallel: s.parallel, limit: s.limit };
  const top = [t("proxy"), t("sites"), t("vpn"), t("sounds")],
    bottom = [t("general"), t("types"), t("folder"), t("downloads"), t("connection")];
  const route = ["http", "https", "socks4", "socks5"].includes(p.mode) ? "manual" : p.mode;
  const manual = route === "manual" ? p.address : pref.manual || "127.0.0.1:8085";
  const cut = manual.lastIndexOf(":");
  const quota = lib.quota;
  root.innerHTML = `<div class="panel settings">${tabs(top, 5)}${tabs(bottom)}
 <div class="tabbody">
 <section data-pane="0" class="integration">
 ${headerOpt("🖥️", "Browser/System Integration", "ارتباط مرورگر و سیستم")}
 ${rightOpt('<span id="intState"></span>', "restart", tr("Restart", "راه‌اندازی مجدد"))}
 ${tick("startup", tr("Launch Nut Download Manager on startup", "اجرای Nut در شروع ویندوز"), d.startup)}
 ${tick("clipboard", tr("Automatically start downloading of URLs placed to clipboard", "شروع خودکار دانلود لینک‌های کپی‌شده در کلیپ‌بورد"), s.auto_clipboard)}
 <fieldset><legend>${tr("Capture downloads from the following browsers:", "دریافت دانلود از مرورگرهای زیر")}</legend>
 <div class="browserList" id="browserList"></div>
 ${rightOpt("", "browser", tr("Add browser...", "افزودن مرورگر…"))}
 <hr>${rightOpt(tr("Customize keys to prevent or force downloading with NDM", "تنظیم کلیدها برای جلوگیری یا اجبار دانلود با NDM"), "keys", tr("Keys...", "کلیدها…"))}</fieldset>
 ${rightOpt(tr("Customize NDM menu items in context menu of browsers", "تنظیم گزینه‌های NDM در منوی راست‌کلیک مرورگر"), "menu")}
 ${rightOpt(tr("Customize NDM Download panels in browsers", "تنظیم پنل دانلود NDM در مرورگر"), "panels")}</section>
 <section data-pane="1" class="fileTypes">
 ${headerOpt("🗂️", "Downloaded file types", "انواع فایل‌های دانلودی")}
 <label>${tr("Automatically start downloading the following file types:", "دانلود خودکار پسوندهای زیر")}<textarea id=extensions dir=ltr spellcheck=false>${esc(s.extensions)}</textarea></label>
 ${rightOpt("", "resetTypes", tr("Default", "پیش‌فرض"))}
 <label>${tr("Don't start downloading automatically from the following sites:", "دانلود خودکار از این سایت‌ها انجام نشود")}<textarea id=excludedHosts dir=ltr spellcheck=false>${esc(pref.excludedHosts ?? standardSites)}</textarea></label>
 ${rightOpt("<span class=wide>" + tr("(separate names by spaces)", "(نام‌ها را با فاصله جدا کنید)") + "</span>", "resetHosts", tr("Default", "پیش‌فرض"))}
 ${tr("Don't start downloading automatically from the following addresses:", "دانلود خودکار از این نشانی‌ها انجام نشود")}
 ${lineOpt(ob("exceptions", tr("Edit list ...", "ویرایش فهرست…"), 'style="width:180px"'))}</section>
 <section data-pane="2" class="destinations">
 ${headerOpt("📂", "Categories, file types, folders", "دسته‌ها، نوع فایل‌ها و پوشه‌ها")}
 <fieldset><legend>${tr("Save To...", "ذخیره در…")}</legend>
 ${rightOpt("<div class=wide>" + tr("Category", "دسته") + "</div>", "newCat", optNew())}
 ${rightOpt(select("saveCat", categories(), "other") + "<span class=wide></span>", "editCat")}
 <label id="typeCaption"></label>${input("catPreview", "", "readonly class=full dir=auto")}
 <label id="folderCaption"></label>${rightOpt(input("folder", "", "class=wide dir=ltr required"), "folder", t("browse"))}
 ${tick("lastPath", "")}</fieldset>
 ${tick("creationDate", tr("Set file creation date as provided by the server", "زمان ایجاد فایل را از سرور بگیر"), pref.creationDate)}
 <fieldset><legend>${tr("Temporary directory", "پوشهٔ موقت")}</legend>
 ${rightOpt(input("tempDir", pref.tempDir || "", "dir=ltr class=wide"), "temp", t("browse"))}
 ${tr("The temporary directory holds file parts during download. On computers with several physical drives, you can use separate drives for temporary files and finished downloads. Existing transfers keep their current location.", "این پوشه محل ذخیرهٔ بخش‌های فایل هنگام دانلود است. اگر چند دیسک دارید می‌توانید فایل‌های موقت و فایل نهایی را روی دیسک‌های جداگانه قرار دهید. مسیر دانلودهای قبلی حفظ می‌شود.")}</fieldset></section>
 <section data-pane="3" class="downloadPrefs">
 ${headerOpt("📥", "Default download settings", "تنظیمات پیش‌فرض دانلود")}
 ${rightOpt(tr('Customize "Download progress" dialog', "تنظیم پنجرهٔ پیشرفت دانلود"), "progress")}
 ${tick("showStart", tr("Show start download dialog", "نمایش پنجرهٔ شروع دانلود"), pref.showStart !== false)}
 ${tick("onlyQueue", tr("Do not start downloading, only add files to the queue", "فقط به صف اضافه کن و دانلود را شروع نکن"), pref.onlyQueue)}
 ${tick("showComplete", tr("Show download complete dialog", "نمایش پیام اتمام دانلود"), pref.showComplete ?? s.progress)}
 <p>${tr("Note: These settings don't relate to queue processing", "این تنظیمات مربوط به پردازش صف نیستند.")}</p><hr>
 ${tick("early", tr('Start downloading immediately while displaying "Download File Info" dialog', "شروع دانلود هم‌زمان با نمایش مشخصات فایل"), pref.early)}
 ${tick("laterQueue", tr('Show queue selection panel on pressing "Download Later" button', "نمایش انتخاب صف پس از زدن دانلود بعداً"), pref.laterQueue)}
 ${tick("batchQueue", tr("Show queue selection panel on closing batch download dialogs", "نمایش انتخاب صف هنگام تأیید دانلود گروهی"), pref.batchQueue)}
 ${tick("ignoreTime", tr("Ignore file modification time changes when resuming a download", "نادیده گرفتن تغییر زمان فایل هنگام ادامهٔ دانلود"), pref.ignoreTime)}
 <hr>${tr("If a duplicate download link is added:", "اگر لینک دانلود تکراری بود")}
 ${select(
   "duplicate",
   [
     ["ask", tr("Show a dialog and ask what to do.", "نمایش پنجره و پرسش از من")],
     ["number", tr("Add the duplicate with a numbered file name", "افزودن با نام شماره‌گذاری‌شده")],
     ["replace", tr("Add the duplicate and overwrite the existing file", "افزودن و جایگزینی فایل موجود")],
     [
       "resume",
       tr(
         "If existing file is complete, show download complete dialog. Otherwise resume it.",
         "نمایش پیام اتمام فایل کامل یا ادامهٔ دانلود ناتمام",
       ),
     ],
   ],
   pref.duplicate || "ask",
   "class=full",
 )}
 <hr>${tr("User-Agent for manually added downloads:", "شناسهٔ کاربر برای دانلودهای دستی")}
 ${input("agent", pref.agent ?? "Nut/0.2", "class=full dir=ltr maxlength=500")}
 <hr>${rightOpt(tr("Virus checking settings", "تنظیمات بررسی ویروس"), "virus")}</section>

 <section data-pane="4" class="networkPrefs">
 ${headerOpt("🌐", "Connections and Limits", "اتصال‌ها و محدودیت‌ها")}
 <fieldset><legend>${tr("Max. connections number", "حداکثر تعداد اتصال")}</legend>
 <div class="line centered">${tr("Default max. conn. number", "حداکثر تعداد اتصال پیش‌فرض")} ${listOpt(
   "connections",
   [...new Set([...powers, s.connections])].sort((a, b) => a - b),
   s.connections,
 )}</div>
 <hr>${tr("Exceptions:", "استثناها")}
 <div class=line>${gridOpt("servers", [tr("Server", "سرور"), tr("Number", "تعداد"), ""])}
 <div class=opStack>${ob("serverNew", optNew())}${ob("serverDel", optDelete())}${ob("serverEdit", tr("Edit", "ویرایش"))}</div></div></fieldset>
 <fieldset class="quotaPrefs"><legend>${tick("quotaOn", tr("Download limits", "محدودیت‌های دانلود"), quota.enabled)}</legend>
 <div class="line"><span>${tr("Download no more than", "حداکثر دانلود")}</span>${numOpt("quotaMb", quota.mb, 1, 10000000)} MBytes</div>
 <div class="line"><span>${tr("every", "هر")}</span>${numOpt("quotaHours", quota.hours, 1, 8760)} ${tr("hours", "ساعت")}</div>
 ${tick("quotaWarn", tr("Show warning before stopping downloads", "هشدار پیش از توقف دانلودها"), quota.warn)}</fieldset>
 ${rightOpt("", "extra", tr("More settings...", "تنظیمات بیشتر…"))}</section>
 <section data-pane="5" class="proxyPrefs">
 ${headerOpt("🌍", "Proxy / socks configuration", "پیکربندی پراکسی و ساکس", ob("system", tr("Get System", "دریافت از سیستم")))}
 ${tick("browserProxy", tr("Use proxy/socks from a browser's request if there are download errors for downloads intercepted from the browser", "استفاده از پراکسی مرورگر در صورت خطا در دانلودهای دریافتی از مرورگر"), pref.browserProxy !== false)}
 <hr>${radioOpt("direct", "route", tr("No proxy/socks", "بدون پراکسی"), route === "direct")}
 <hr>${radioOpt("system", "route", systemName(), route === "system")}
 <span id=sys class=ell></span>
 <hr>${radioOpt("pac", "route", tr("Use automatic configuration script", "استفاده از اسکریپت پیکربندی خودکار"), route === "pac")}
 <div class=line>${t("address")} ${input("pacAddress", route === "pac" ? p.address : pref.pac, "class=wide dir=ltr")}</div>
 <hr>${radioOpt("manual", "route", tr("Manual proxy/socks configuration", "تنظیم دستی پراکسی یا ساکس"), route === "manual")}
 <div class=manualFields>${[
   ["host", tr("Proxy server address", "نشانی پراکسی"), manual.slice(0, cut)],
   ["port", tr("Port", "درگاه"), manual.slice(cut + 1)],
   ["proxyUser", tr("UserName", "نام کاربری"), pref.proxyUser],
   ["proxyPass", t("password"), ""],
 ]
   .map(
     ([id, name, v]) =>
       `<label>${name}${input(id, v, "class=full dir=ltr autocomplete=off " + (id === "proxyPass" ? 'type=password placeholder="' + (pref.proxySecret ? "••••••" : "") + '"' : ""))}</label>`,
   )
   .join("")}</div>
 <p>${tr("Use this proxy for the following protocols:", "استفاده از پراکسی برای پروتکل‌های زیر")}</p>
 <div class=line>${["http", "https", "ftp"].map((k) => tick("use" + k, k, pref.protocols?.includes(k) ?? true)).join("")}
 ${ob("advancedProxy", tr("Advanced / Socks...", "پیشرفته / ساکس…"))}</div>
 <div class=proxyFoot><hr>${tick("pasv", tr("Use FTP in PASV mode", "استفاده از حالت PASV برای FTP"), pref.pasv !== false)}</div></section>
 <section data-pane="6" class=loginPrefs>${headerOpt("🔐", "User names and passwords for servers/sites", "نام کاربری و رمز عبور سرورها و سایت‌ها")}
 ${gridOpt("logins", [tr("Site/path", "سایت یا مسیر"), tr("User", "کاربر"), t("password"), ""])}
 <div class=line>${ob("loginNew", optNew())}${ob("loginEdit", tr("Edit", "ویرایش"))}${ob("loginDel", tr("Remove", "حذف"))}</div></section>
 <section data-pane="7" class=dialPrefs>${headerOpt("📡", "Dial up / VPN settings", "تنظیمات اتصال تلفنی و VPN")}
 ${tick("dial", tr("Use Windows Dial Up / VPN Networking", "استفاده از اتصال تلفنی یا VPN ویندوز"), pref.dial)}
 <fieldset><legend>${tr("Connection options", "گزینه‌های اتصال")}</legend>
 <div class=line>${tr("Connection:", "اتصال")} ${select("dialName", pref.dialName ? [[pref.dialName, pref.dialName]] : [], "")}</div>
 <div class=line>${tr("User name:", "نام کاربری")} ${input("dialUser", pref.dialUser, "dir=ltr")}</div>
 <div class=line>${t("password")} ${input("dialPass", "", "dir=ltr type=password autocomplete=off " + (pref.dialSecret ? "placeholder=••••••" : ""))}</div>
 ${tick("dialSave", tr("Save password", "ذخیرهٔ رمز عبور"), pref.dialSave)}
 <div class="line alignRight">${ob("dialApply", t("apply"))}</div></fieldset>
 <fieldset><legend>${tr("Redial options", "شماره‌گیری مجدد")}</legend>
 <div class=line>${tr("Redial attempts (zero for endlessly):", "تلاش مجدد (صفر برای نامحدود)")} ${numOpt("dialRetries", pref.dialRetries ?? 0, 0, 9999)} ${tr("times", "بار")}</div>
 <div class=line>${tr("Time between redial attempts:", "فاصلهٔ تلاش‌ها")} ${numOpt("dialSeconds", pref.dialSeconds ?? 30, 1, 86400)} ${tr("seconds", "ثانیه")}</div></fieldset></section>
 <section data-pane="8" class=soundPrefs>${headerOpt("🎶", "Sound settings", "تنظیمات صدا")}
 <fieldset><legend>${tr("Select sounds for Nut Download Manager events", "انتخاب صدا برای رویدادهای Nut")}</legend>
 ${gridOpt("sounds", [tr("Event", "رویداد"), tr("Sound file", "فایل صدا")])}
 <div class="line centered">${ob("wave", optBrowse())}${ob("play", tr("Play", "پخش"))}</div></fieldset></section>
 </div><div class=controls>${btn("saveSettings", tr("OK", "تأیید"), 'class="default"')}${ob("help", t("help"))}</div></div>`;
  pref.proxyMode ??= route === "manual" ? p.mode : "http";
  initPreferences();
  setPane(params.tab || 0);
}
function pickOpt(kind, done, initial = "") {
  openingFile = done;
  send("chooseOption", { kind, initial });
}
function optionsReply(r) {
  if (r.ok === "optionDone") {
    if (page === "option" && r.sender === params.kind) closeForm();
    else {
      const back = optBack;
      optBack = null;
      back?.(r.data);
    }
  }
  if (r.ok === "chooseOption" || (r.error && openingFile)) {
    const back = openingFile;
    openingFile = null;
    back?.(r.path || "");
  }
  if (r.ok === "refreshIntegration")
    notice(
      tr(
        "Browser preferences updated. Click the NDM extension to refresh the current tab.",
        "تنظیمات مرورگر به‌روز شد. برای اعمال در این صفحه روی افزونهٔ NDM کلیک کنید.",
      ),
    );
  if (r.ok === "systemProxy") {
    const p = r.proxy;
    $("sys").textContent =
      [p.server, p.pac ? "PAC" : "", p.auto ? tr("Auto detect", "تشخیص خودکار") : ""]
        .filter(Boolean)
        .join(" · ") || tr("No fixed proxy", "بدون پراکسی ثابت");
    $("sys").title = $("sys").textContent;
  }
  if (r.ok === "configInfo") {
    if (!$("tempDir").value) $("tempDir").value = r.parts;
    $("dialName").innerHTML = opts(
      r.ras.map((n) => [n, n]),
      pref.dialName,
    );
  }
  if (r.ok === "dialApply") notice(tr("Connection requested.", "اتصال درخواست شد."));
  if (r.ok === "categorySave") {
    delete pendingCats[r.id];
    $("saveCat").innerHTML = opts(categories(), r.id);
    renderSaveCategory();
  }
}
let pendingCats = {};
function rememberCat() {
  if (!saveKey || !$("folder").value) return;
  pendingCats[saveKey] = { folder: val("folder"), remember: checked("lastPath") };
}
function renderSaveCategory() {
  const k = (saveKey = val("saveCat")),
    name = labelCategory(k);
  $("folder").value = pendingCats[k]?.folder || categoryFolder(k);
  $("lastPath").checked = pendingCats[k]?.remember ?? rules()[k]?.remember ?? true;
  $("lastPath").nextElementSibling.textContent = tr(
    `Change folder for "${name}" category on last selected`,
    `حفظ آخرین پوشهٔ انتخابی برای «${name}»`,
  );
  $("catPreview").value =
    rules()[k]?.types ??
    typeDefaults[k] ??
    tr("The file types that are not listed in any other category", "پسوندهایی که در سایر دسته‌ها نیستند");
  $("typeCaption").textContent = tr(
    `Automatically put in "${name}" category the following file types:`,
    `پسوندهای دستهٔ «${name}»`,
  );
  $("folderCaption").textContent = tr(
    `Default download directory for "${name}" category`,
    `پوشهٔ پیش‌فرض دستهٔ «${name}»`,
  );
}
function renderBrowsers() {
  $("browserList").innerHTML = pref.browsers.map((b, i) => tick("browser" + i, b.name, b.on)).join("");
  pref.browsers.forEach((b, i) => {
    $("browser" + i).title = b.path || b.name;
    $("browser" + i).onchange = (e) => {
      b.on = e.target.checked;
      integrationState();
    };
  });
  integrationState();
}
function integrationState() {
  $("intState").textContent = pref.browsers.some((b) => b.on)
    ? tr("Advanced browser integration is enabled", "ارتباط با مرورگر فعال است")
    : tr("Browser integration is disabled", "ارتباط با مرورگر غیرفعال است");
}
function renderSounds() {
  const events = [
    tr("Download complete", "پایان دانلود"),
    tr("Download failed", "خطای دانلود"),
    tr("Queue processing started", "شروع صف"),
    tr("Queue processing stopped/finished", "توقف یا پایان صف"),
  ];
  opTable(
    "sounds",
    pref.sounds,
    (r, i) => [
      input("wav" + i, "", "type=checkbox " + (r.on ? "checked" : "")) + events[i],
      `<span title="${esc(r.file)}">${esc(leaf(r.file))}</span>`,
    ],
    (i) => {
      opDisable("wave", i == null);
      opDisable("play", !pref.sounds[i]?.file);
    },
  );
  pref.sounds.forEach(
    (r, i) =>
      ($("wav" + i).onchange = (e) => {
        if (e.target.checked && !r.file) {
          pickOpt("wav", (path) => {
            r.on = !!path;
            r.file = path;
            renderSounds();
          });
        } else r.on = e.target.checked;
      }),
  );
}
function renderRules() {
  opTable(
    "servers",
    pref.servers,
    (r) => [esc(r.protocol + r.server), r.count, ""],
    (i) => {
      opDisable("serverEdit", i == null);
      opDisable("serverDel", i == null);
    },
    () => editRule("servers", true),
  );
  opTable(
    "logins",
    pref.logins,
    (r) => [esc(r.protocol + r.server), esc(r.user), "••••••", ""],
    (i) => {
      opDisable("loginEdit", i == null);
      opDisable("loginDel", i == null);
    },
    () => editRule("logins", true),
  );
}
function editRule(id, edit) {
  const login = id === "logins",
    index = edit ? optSelection[id] : pref[id].length;
  const cb = (data) => {
    pref[id][index] = data;
    optSelection[id] = index;
    renderRules();
  };
  if (login) opOpen("Login", "Site login", "ورود به سایت", pref[id][index], cb);
  else
    opOpen(
      "Connection",
      "Max. connections number for a server",
      "حداکثر اتصال برای سرور",
      pref[id][index],
      cb,
    );
}
function removeRule(id) {
  pref[id].splice(optSelection[id], 1);
  delete optSelection[id];
  renderRules();
}
function dialValues() {
  return {
    dial: checked("dial"),
    dialName: val("dialName"),
    dialUser: val("dialUser"),
    dialSave: checked("dialSave"),
    dialRetries: +val("dialRetries"),
    dialSeconds: +val("dialSeconds"),
  };
}

function initPreferences() {
  renderBrowsers();
  renderSounds();
  renderRules();
  renderSaveCategory();
  $("saveCat").onchange = () => {
    rememberCat();
    renderSaveCategory();
  };
  const toggle = () => {
    $("onlyQueue").disabled = checked("showStart");
    $("early").disabled = !checked("showStart");
    for (const id of ["quotaMb", "quotaHours", "quotaWarn"]) $(id).disabled = !checked("quotaOn");
    for (const id of ["host", "port", "proxyUser", "proxyPass", "usehttp", "usehttps", "useftp"])
      $(id).disabled = !checked("manual");
    opDisable("advancedProxy", !checked("manual"));
    if (!windowsHost) {
      $("dial").disabled = $("pac").disabled = true;
      $("pac").title = "Choose a fixed proxy or use the environment settings.";
      $("dial").title = "Connect through your system network settings.";
    }
    $("pacAddress").disabled = !windowsHost || !checked("pac");
    for (const f of root.querySelectorAll(".dialPrefs fieldset")) f.disabled = !windowsHost || !checked("dial");
  };
  root.addEventListener("change", toggle);
  toggle();
  const edit = (key, kind, name, faName) => () =>
    opOpen(kind, name, faName, pref[key], (r) => (pref[key] = r));
  const folder = (id) => () =>
    pickOpt(
      "folder",
      (p) => {
        if (p) $(id).value = p;
      },
      val(id),
    );
  wireOptions({
    restart: () => {
      const { browsers, keys, menu, panels, exceptions } = pref;
      send("refreshIntegration", {
        browsers,
        keys,
        menu,
        panels,
        exceptions,
        extensions: val("extensions"),
        excludedHosts: val("excludedHosts"),
      });
      integrationState();
    },
    browser: () =>
      pickOpt("exe", (path) => {
        if (!path) return;
        if (!pref.browsers.some((b) => b.path === path))
          pref.browsers.push({ name: leaf(path), path, on: true });
        renderBrowsers();
        $("browserList").scrollTop = $("browserList").scrollHeight;
      }),
    keys: edit("keys", "Keys", "Using special keys", "کلیدهای ویژه"),
    menu: edit(
      "menu",
      "Menu",
      "Customize NDM menu items in context menu of browsers",
      "تنظیم منوی راست‌کلیک مرورگر",
    ),
    panels: edit("panels", "Panels", "Customize NDM Download panels in browsers", "پنل‌های دانلود مرورگر"),
    resetTypes: () => ($("extensions").value = standardTypes),
    resetHosts: () => ($("excludedHosts").value = standardSites),
    exceptions: edit("exceptions", "Exceptions", "The list of address exceptions", "فهرست استثناهای نشانی"),
    newCat: () => {
      rememberCat();
      editCategory();
    },
    editCat: () => editCategory(saveKey),
    folder: folder("folder"),
    temp: folder("tempDir"),
    progress: edit(
      "progress",
      "Progress",
      "Customize download progress dialog",
      "تنظیم پنجرهٔ پیشرفت دانلود",
    ),
    virus: edit("virus", "Virus", "Virus checking", "بررسی ویروس"),
    serverNew: () => editRule("servers", false),
    serverEdit: () => editRule("servers", true),
    serverDel: () => removeRule("servers"),
    extra: edit("extra", "Extra", "Additional settings", "تنظیمات بیشتر"),
    loginNew: () => editRule("logins", false),
    loginEdit: () => editRule("logins", true),
    loginDel: () => removeRule("logins"),
    advancedProxy: () =>
      opOpen(
        "Proxy",
        "Advanced / Socks",
        "پیشرفته / ساکس",
        { mode: pref.proxyMode, bypass: pref.bypass },
        (r) => {
          pref.proxyMode = r.mode;
          pref.bypass = r.bypass;
        },
      ),
    system: () => {
      $("system").click();
      send("systemProxy");
    },
    wave: () => {
      const r = pref.sounds[optSelection.sounds];
      pickOpt("wav", (path) => {
        if (path) {
          r.file = path;
          renderSounds();
        }
      });
    },
    play: () => send("playSound", { path: pref.sounds[optSelection.sounds].file }),
    dialApply: () => {
      if (!val("dialName"))
        return notice(tr("Choose a Windows connection first.", "ابتدا یک اتصال ویندوز انتخاب کنید."));
      send("dialApply", { ...dialValues(), pass: $("dialPass").value });
    },
    help: () =>
      child("guide", t("help"), {
        topic: [
          "browser",
          "fileTypes",
          "saveTo",
          "downloadPrefs",
          "connections",
          "proxy",
          "logins",
          "dial",
          "events",
        ][tab],
      }),
  });
  send("configInfo");
  send("systemProxy");
}
function saveOptions() {
  if (savePending) return;
  for (const el of root.querySelectorAll("input"))
    if (!el.checkValidity()) {
      setPane(+el.closest("[data-pane]").dataset.pane);
      el.reportValidity();
      return;
    }
  rememberCat();
  const s = lib.settings,
    d = structuredClone(s.display);
  d.paths ??= {};
  d.rules ??= {};
  for (const [k, v] of Object.entries(pendingCats)) {
    if (v.folder !== categoryFolder(k)) d.paths[k] = v.folder;
    if (v.remember !== (rules()[k]?.remember ?? true)) {
      d.rules[k] ??= { types: typeDefaults[k] || "", sites: "", restricted: false, edited: 0 };
      d.rules[k].remember = v.remember;
    }
  }
  for (const key of [
    "showStart",
    "showComplete",
    "onlyQueue",
    "early",
    "laterQueue",
    "batchQueue",
    "ignoreTime",
    "browserProxy",
    "pasv",
    "creationDate",
  ])
    pref[key] = checked(key);
  const manual = val("host") + ":" + val("port");
  const mode = checked("manual")
    ? pref.proxyMode
    : checked("direct")
      ? "direct"
      : checked("pac")
        ? "pac"
        : "system";
  const proxy = { mode, address: mode === "pac" ? val("pacAddress") : checked("manual") ? manual : "" };
  if (
    pref.manual !== manual ||
    pref.proxyUser !== val("proxyUser") ||
    pref.proxyMode !== d.options?.proxyMode
  )
    delete pref.proxySecret;
  if (pref.dialName !== val("dialName") || pref.dialUser !== val("dialUser") || !checked("dialSave"))
    delete pref.dialSecret;
  Object.assign(pref, dialValues(), {
    manual,
    pac: val("pacAddress"),
    proxyUser: val("proxyUser"),
    protocols: ["http", "https", "ftp"].filter((k) => checked("use" + k)),
    duplicate: val("duplicate"),
    excludedHosts: val("excludedHosts"),
    agent: val("agent"),
    tempDir: val("tempDir"),
  });
  Object.assign(d, {
    options: pref,
    startup: checked("startup"),
    trayIcon: pref.extra.tray,
    hideSpeed: !pref.progress.speed,
    hideAfter: !pref.progress.after,
    hideButtons: !pref.progress.buttons,
  });
  const data = {
    ...s,
    display: d,
    folder:
      pendingCats.other && pendingCats.other.folder !== categoryFolder("other")
        ? pendingCats.other.folder
        : s.folder,
    auto_clipboard: checked("clipboard"),
    browser: pref.browsers.some((b) => b.on),
    extensions: val("extensions"),
    progress: pref.progress.start !== "off",
    proxy,
    connections: +val("connections"),
    parallel: pref.extra.parallel,
    limit: pref.extra.limit,
  };
  savePending = true;
  send("settings", {
    data,
    proxyPass: $("proxyPass").value,
    dialPass: $("dialPass").value,
    quota: {
      enabled: checked("quotaOn"),
      warn: checked("quotaWarn"),
      mb: +val("quotaMb"),
      hours: +val("quotaHours"),
    },
  });
}
function optionForm() {
  page = "option";
  const kind = params.kind.slice(3),
    v = params.payload || {};
  const form = (content, read, actions = {}, cancel = true) => {
    root.innerHTML = `<form id="subForm" class="optDialog ${kind}">${content}<div class="controls"><button class="default">${tr("OK", "تأیید")}</button>${cancel ? btn("close", t("cancel")) : ""}</div></form>`;
    wireOptions(actions);
    $("subForm").onsubmit = (e) => {
      e.preventDefault();
      const data = read();
      if (data != null) send("optionDone", { sender: params.kind, data });
    };
  };
  const field = (k, l, value, attr = "") => lineOpt(`<span>${l}</span>` + input(k, value, attr));
  const flags = (...names) => Object.fromEntries(names.map((k) => [k, checked(k)]));
  const showAddress = (name, cb) =>
    opOpen("Address", "Add an address to exceptions list", "افزودن نشانی به استثناها", { name }, cb);
  switch (kind) {
    case "Address":
      form(
        field("addressValue", v.name || t("address"), "", "required class=wide dir=ltr"),
        () => val("addressValue") || null,
      );
      $("addressValue").focus();
      break;
    case "Keys": {
      const group = (id, label, last) =>
        `<hr>${tick(id, label, v[id] ?? id === "prevent")}<div class="line centered">${["Alt", "Shift", "Ctrl", last].map((k) => tick(id + k, k, v[id + k] ?? k === last)).join("")}</div>`;
      form(
        group(
          "prevent",
          tr(
            "Use the following key(s) to prevent downloading with NDM for any links:",
            "برای جلوگیری از دانلود لینک‌ها با NDM از این کلیدها استفاده کن",
          ),
          "Del",
        ) +
          group(
            "force",
            tr(
              "Use the following key(s) to force downloading with NDM for any links:",
              "برای اجبار دانلود لینک‌ها با NDM از این کلیدها استفاده کن",
            ),
            "Ins",
          ) +
          `<p>${tr("Note: Some links open a page with a countdown before a download starts. If the file is requested later, disable the following option to allow the shortcut to apply without a direct mouse click.", "بعضی لینک‌ها ابتدا صفحهٔ شمارش معکوس باز می‌کنند. برای اعمال میان‌بر بدون کلیک مستقیم، گزینهٔ زیر را غیرفعال کنید.")}</p>
 ${tick("clickOnly", tr("Check for left mouse button clicked on a link along with the special key(s) pressed to force downloading the link", "فقط با کلیک چپ هم‌زمان با کلیدهای ویژه دانلود کن"), v.clickOnly)}
 <p>${tr("Note 2:", "نکتهٔ دوم")}<br>${tr("When you follow a link, your browser can request many files at the same time. These may include scripts, images and other page resources. Intercepting one of them can prevent a page from working correctly. Enable the option below to restrict the shortcut to downloadable files.", "مرورگر ممکن است همراه لینک اصلی تصاویر، اسکریپت‌ها و فایل‌های جانبی صفحه را درخواست کند. برای جلوگیری از اختلال در صفحه، گزینهٔ زیر را فعال کنید.")}</p>
 ${tick("skipWeb", tr("While holding down a special key DO NOT take over downloads which are web pages, pictures, scripts and similar files.", "هنگام نگه داشتن کلید ویژه صفحات وب، عکس‌ها و اسکریپت‌ها را دریافت نکن"), v.skipWeb !== false)}<hr>`,
        () => flags(...[...root.querySelectorAll("input")].map((e) => e.id)),
      );
      const refresh = () => {
        for (const el of root.querySelectorAll("input"))
          if (!["prevent", "force"].includes(el.id))
            el.disabled = !checked(el.id.startsWith("prevent") ? "prevent" : "force");
      };
      root.onchange = refresh;
      refresh();
      break;
    }
    case "Menu":
      form(
        tabs([
          "Chrome, Edge, IE",
          tr("Firefox and other Mozilla based", "فایرفاکس و سایر مرورگرهای موزیلا"),
        ]) +
          `<div class=tabbody>${["chrome", "firefox"].map((k, i) => `<section data-pane="${i}"><p>${tr("Selected menu items will appear in browser context menu:", "گزینه‌های انتخاب شده در منوی راست‌کلیک مرورگر نمایش داده می‌شوند.")}</p>${tick(k, tr("Download with NDM", "دانلود با NDM"), v[k] !== false)}${tick(k + "All", tr("Download all links with NDM", "دانلود همهٔ لینک‌ها با NDM"), v[k + "All"])}</section>`).join("")}</div>`,
        () => flags("chrome", "chromeAll", "firefox", "firefoxAll"),
      );
      setPane(0);
      break;
    case "Progress":
      form(
        `<label>${tr("Start view:", "نحوهٔ نمایش در شروع")}${select(
          "startView",
          [
            ["normal", tr("Show normally sized", "اندازهٔ معمولی")],
            ["min", tr("Show minimized", "کوچک‌شده")],
            ["off", tr("Don't show", "نمایش نده")],
            ["tray", tr("Minimize to system tray", "کوچک کردن کنار ساعت")],
          ],
          v.start,
        )}</label>
 <p>${tr("The start view applies to individual downloads. Queue processing runs in the background. You can reopen an active download from the main list.", "این گزینه برای دانلود تکی است. صف‌ها در پس‌زمینه اجرا می‌شوند. برای نمایش وضعیت از فهرست اصلی استفاده کنید.")}</p><hr>
 ${tick("speed", tr('Show "Speed Limiter" tab', "نمایش زبانهٔ محدودیت سرعت"), v.speed)}
 ${tick("after", tr('Show "Options on completion" tab', "نمایش زبانهٔ گزینه‌های اتمام دانلود"), v.after)}
 ${tick("buttons", tr('Show "Hide tab" buttons', "نمایش دکمه‌های پنهان کردن زبانه"), v.buttons)}`,
        () => ({ ...flags("speed", "after", "buttons"), start: val("startView") }),
      );
      break;
    case "Exceptions": {
      const list = [...(v.list || [])];
      const refresh = () => {
        $("addresses").innerHTML = opts(
          list.map((s, i) => [i, s]),
          -1,
        );
        $("addresses").selectedIndex = -1;
        opDisable("del", true);
      };
      form(
        tick(
          "twice",
          tr(
            "Show the dialog to add an address to the list of exceptions for a twice-cancelled download",
            "پس از دو بار لغو دانلود، افزودن نشانی به استثناها را پیشنهاد کن",
          ),
          v.ask,
        ) +
          `<p>${tr("Don't start downloading automatically from the following addresses:", "دانلود خودکار از نشانی‌های زیر انجام نشود")}</p><select size=10 id=addresses class=full dir=ltr></select><p>${tr("You may use the asterisk as a wildcard for the address pattern.", "برای تعیین الگوی نشانی از ستاره استفاده کنید.")}</p><div class=exceptionActions>${ob("add", optAdd())}${ob("del", optDelete())}</div>`,
        () => ({ ask: checked("twice"), list }),
        {
          add: () =>
            showAddress(t("address"), (s) => {
              if (!list.includes(s)) list.push(s);
              refresh();
              $("addresses").selectedIndex = list.indexOf(s);
              opDisable("del", false);
            }),
          del: () => {
            list.splice($("addresses").selectedIndex, 1);
            refresh();
          },
        },
        false,
      );
      refresh();
      $("addresses").onchange = () => opDisable("del", $("addresses").selectedIndex < 0);
      break;
    }

    case "Virus":
      form(
        `${tr("Virus scanner program", "برنامهٔ ویروس‌یاب")}${rightOpt(input("scanner", v.path, "class=wide dir=ltr"), "scan", t("browse"))}
 ${tr("Command line parameters", "پارامترهای خط فرمان")}${input("scanArgs", v.args, "dir=ltr")}
 <p>${tr("Choose the program that scans your downloads. Enter the full path to its executable and the parameters specified in your antivirus documentation. Use the placeholder below wherever the scanner expects the downloaded file.", "مسیر کامل برنامهٔ ویروس‌یاب و پارامترهای ذکرشده در راهنمای آن را بنویسید. به جای مسیر فایل دانلودشده از عبارت زیر استفاده کنید.")}<br>[File]<br>${tr("Include the square brackets. If you omit this placeholder, Nut appends the full file path as the last argument. Put other arguments that contain spaces in double quotes.", "کروشه‌ها را هم بنویسید. در صورت نبود این عبارت مسیر کامل فایل به انتهای پارامترها اضافه می‌شود. پارامترهای دارای فاصله را در گیومه بگذارید.")}</p>
 <p>${tr("Many antivirus programs already scan files as they are written to disk. If real-time protection is enabled, you may not need to configure a second scan here. Leave the program field empty to disable extra scans.", "بسیاری از ویروس‌یاب‌ها هنگام ذخیرهٔ فایل آن را بررسی می‌کنند. اگر محافظت بلادرنگ فعال است شاید به بررسی دوم نیاز نداشته باشید. برای غیرفعال کردن این گزینه کادر برنامه را خالی بگذارید.")}</p>
 <p>${tr("Only choose a trusted local scanner. You will be asked to confirm before it runs.", "فقط ویروس‌یاب معتبر محلی انتخاب کنید. پیش از اجرا تأیید گرفته می‌شود.")}</p>`,
        () => ({ path: val("scanner"), args: val("scanArgs") }),
        {
          scan: () =>
            pickOpt("any", (s) => {
              if (s) $("scanner").value = s;
            }),
        },
      );
      break;
    case "Connection":
    case "Login": {
      const login = kind === "Login",
        protocols = login
          ? ["https://", "http://", "ftp://"]
          : ["http://", "https://", "ftp://", "rtmp://", "mms://"];
      form(
        `<div class=serverForm><span>${login ? tr("Server/path", "سرور یا مسیر") : tr("Server", "سرور")}</span>${listOpt("protocol", protocols, v.protocol || protocols[0])}${input("server", v.server, "dir=ltr required maxlength=512")}
 <span>${login ? tr("Note: Type the path only if you have different login names for different server directories.", "مسیر را فقط برای نام‌های کاربری متفاوت در پوشه‌های یک سرور وارد کنید.") : tr("You may use asterisk as a wildcard pattern", "می‌توانید از الگوی ستاره استفاده کنید.")}</span></div>` +
          (login
            ? field("username", tr("User", "کاربر"), v.user, "dir=ltr required autocomplete=off") +
              field(
                "pwd",
                t("password"),
                "",
                "dir=ltr type=password autocomplete=new-password " + (v.secret ? "placeholder=••••••" : ""),
              )
            : lineOpt(
                tr("Max. connections number", "حداکثر اتصال") + listOpt("count", powers, v.count || 1),
                "alignRight",
              )),
        () => {
          const server = val("server").replace(/\/+$/, ""),
            protocol = val("protocol");
          if (
            !server ||
            server.includes("://") ||
            /[\s@\\?#]/.test(server) ||
            (login ? server.includes("*") : server.includes("/"))
          ) {
            notice(t("invalid"));
            return null;
          }
          if (!login) return { server, protocol, count: +val("count") };
          const keep = v.server === server && v.protocol === protocol && v.user === val("username");
          if (v.secret && !keep && !$("pwd").value) {
            notice(
              tr("Enter the password again for the new account.", "رمز را برای حساب جدید دوباره وارد کنید."),
            );
            return null;
          }
          return {
            server,
            protocol,
            user: val("username"),
            password: $("pwd").value,
            secret: keep ? v.secret : null,
          };
        },
      );
      $("server").focus();
      break;
    }
    case "Proxy":
      form(
        lineOpt(
          tr("Proxy type", "نوع پراکسی") +
            select(
              "proxyMode",
              [
                ["http", "HTTP"],
                ["https", "HTTPS"],
                ["socks4", "SOCKS4a"],
                ["socks5", "SOCKS5"],
              ],
              v.mode,
              "class=wide",
            ),
        ) +
          `<p>${tr("Bypass proxy for these hosts (space separated)", "دامنه‌های بدون پراکسی با فاصله")}</p>${input("bypass", v.bypass, "class=full dir=ltr")}`,
        () => ({ mode: val("proxyMode"), bypass: val("bypass") }),
      );
      break;
    case "Extra":
      form(
        lineOpt(t("parallel") + numOpt("parallel", v.parallel, 1, 6)) +
          lineOpt(t("limit") + numOpt("limit", v.limit, 0, 1000000)) +
          `<p>${t("zero")}</p>` +
          tick("tray", tr("Minimize to the system tray", "کوچک کردن کنار ساعت"), v.tray),
        () => ({ parallel: +val("parallel"), limit: +val("limit"), tray: checked("tray") }),
      );
      break;
    case "Panels": {
      const types = v.types || structuredClone(mediaDefaults),
        hosts =
          v.hosts ||
          "rapidshare.com megaupload.com depositfiles.com filefactory.com mediafire.com sendspace.com uploading.com".split(
            " ",
          );
      let exceptions = v.exceptions || { list: [], ask: false };
      const mode = (k) =>
        `<hr>${tr("Panel view:", "نمای پنل")}${["Full", "Mini"].map((size, i) => `<div class="line viewMode">${radioOpt(k + size, k, tr(size + " mode", i ? "کوچک" : "کامل"), i ? v[k] : !v[k])}<div class=panelPreview><b>▶</b> ${i ? "" : (k === "media" ? tr("Download this video", "دانلود این ویدئو") : tr("Download with NDM", "دانلود با NDM")) + "  ❔"} ✕</div></div>`).join("")}<hr>`;
      const refresh = () =>
        opTable(
          "mediaTypes",
          types,
          (r, i) => [
            input("media" + i, "", "type=checkbox " + (r.on ? "checked" : "")) + esc(r.type),
            r.kb ? r.kb.toFixed(2) + " KB" : "",
          ],
          (i) => opDisable("minimum", i == null),
        );
      const sites = () => {
        $("hosts").innerHTML = opts(
          hosts.map((h, i) => [i, h]),
          -1,
        );
        $("hosts").selectedIndex = -1;
        siteState();
      };
      const siteState = () => {
        $("hosts").disabled = !checked("some");
        opDisable("siteAdd", !checked("some"));
        opDisable("siteDel", !checked("some") || $("hosts").selectedIndex < 0);
      };
      const check = (on) => {
        for (const r of types) r.on = on;
        refresh();
      };
      form(
        tabs([tr("For web-players", "پخش‌کننده‌های وب"), tr("For selected files", "فایل‌های انتخابی")]) +
          `<div class=tabbody>
 <section data-pane="0"><p>${tr("NDM can show its Download panel on a web player when it detects a multimedia request from the player.", "هنگام شناسایی رسانه می‌توان پنل دانلود را روی پخش‌کنندهٔ وب نمایش داد.")}</p>
 ${mode("media")}${tr("Show NDM download panel for the following file types:", "پنل دانلود برای پسوندهای زیر نمایش داده شود")}
 <div class="line centered">${gridOpt("mediaTypes", [tr("File Type", "پسوند"), tr("Minimum size", "حداقل حجم")])}
 <div class=opStack>${ob("typeAdd", optAdd())}${ob("minimum", tr("Minimum size", "حداقل حجم"))}${ob("check", tr("Check All", "انتخاب همه"))}${ob("clear", tr("Clear All", "پاک کردن همه"))}${ob("except", tr("Exceptions", "استثناها"))}</div></div>
 <p>${tr("If you uncheck a type that also appears under File types, your browser may still send direct download links to NDM. Choose the option below to avoid automatic capture from web players.", "اگر پسوندی در فهرست نوع فایل‌ها هم باشد ممکن است لینک مستقیم آن همچنان دریافت شود. با گزینهٔ زیر دریافت خودکار از پخش‌کننده را غیرفعال کنید.")}</p>
 ${tick("noCapture", tr("Don't capture downloads from web-players automatically", "از پخش‌کنندهٔ وب به‌طور خودکار دانلود نکن"), v.noCapture)}
 <hr>${tick("protectedMedia", tr("Show download panel for protected content which NDM may not download", "نمایش پنل برای رسانهٔ محافظت‌شده که شاید قابل دریافت نباشد"), v.protectedMedia)}</section>
 <section data-pane="1"><p>${tr("NDM can show its Download panel on a web page when you select text containing download links.", "هنگام انتخاب متن دارای لینک در صفحهٔ وب می‌توان پنل دانلود را نمایش داد.")}</p>
 ${mode("links")}
 ${radioOpt("any", "scope", tr("Show Download panel for any selected links", "نمایش پنل برای همهٔ لینک‌های انتخابی"), !v.scope || v.scope === "any")}
 ${radioOpt("none", "scope", tr("Don't show Download panel for selected links", "پنل برای لینک‌های انتخابی نمایش داده نشود"), v.scope === "none")}
 ${radioOpt("some", "scope", tr("Show Download panel for selected links for the following sites only:", "نمایش پنل فقط برای سایت‌های زیر"), v.scope === "some")}
 <div class="line centered"><select id=hosts size=7 dir=ltr></select><div class=opStack>${ob("siteAdd", optAdd())}${ob("siteDel", optDelete())}</div></div></section></div>`,
        () => ({
          types,
          hosts,
          exceptions,
          media: checked("mediaMini"),
          links: checked("linksMini"),
          scope: checked("some") ? "some" : checked("none") ? "none" : "any",
          ...flags("noCapture", "protectedMedia"),
        }),
        {
          typeAdd: () =>
            showAddress(t("types"), (s) => {
              const type = s.replace(/^\./, "").toUpperCase();
              if (/^[A-Z0-9]{1,24}$/.test(type) && !types.some((r) => r.type === type)) {
                types.push({ type, on: true, kb: 0 });
                refresh();
                $("mediaTypes").lastElementChild.scrollIntoView({ block: "nearest" });
              } else notice(t("invalid"));
            }),
          check: () => check(true),
          clear: () => check(false),
          minimum: () => {
            const r = types[optSelection.mediaTypes];
            promptBox(tr("Minimum size", "حداقل حجم"), numOpt("kb", r.kb, 0, 100000000) + " KB", () => {
              r.kb = +val("kb");
              refresh();
            });
          },
          except: () =>
            opOpen(
              "Exceptions",
              "The list of address exceptions",
              "استثناهای نشانی",
              exceptions,
              (r) => (exceptions = r),
            ),
          siteAdd: () =>
            showAddress(t("address"), (s) => {
              if (!hosts.includes(s)) hosts.push(s);
              sites();
            }),
          siteDel: () => {
            hosts.splice($("hosts").selectedIndex, 1);
            sites();
          },
        },
      );
      refresh();
      sites();
      root.onchange = (e) => {
        if (e.target.closest("#mediaTypes")) types[+e.target.closest("tr").dataset.idx].on = e.target.checked;
        siteState();
      };
      setPane(0);
      break;
    }
  }
}

function autoAllowed(url) {
  const s = lib.settings,
    p = s.display.options || {};
  try {
    const u = new URL(url),
      ext = u.pathname.split(".").at(-1);
    const match = (value, pattern) =>
      new RegExp(
        "^" +
          pattern
            .split("*")
            .map((piece) => piece.replace(/[.*+?^\x24{}()|[\]\\]/g, "\\$&"))
            .join(".*") +
          "$",
        "i",
      ).test(value);
    if ((p.excludedHosts ?? standardSites).split(/\s+/).some((v) => v && match(u.hostname, v))) return false;
    if ((p.exceptions?.list || addressDefaults).some((v) => match(url, v))) return false;
    return !s.extensions.trim() || s.extensions.split(/\s+/).some((v) => match(ext, v));
  } catch {
    return false;
  }
}
