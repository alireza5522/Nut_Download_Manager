"use strict";
let page = "",
  tab = 0,
  entry = {},
  manualName = false,
  savePending = false,
  showParts = true,
  selectedQueue = "main";
const root = $("root");
const closeForm = () => send("close");
const btn = (k, label = t(k), attr = "") => act(k, label, attr);
const browseLine = (id, value) =>
  `<div class="line"><label>${t("folder")}</label>${input(id, value, 'dir="ltr" class="wide" required')}${btn("browse", "…", 'title="' + t("browse") + '"')}</div>`;
function tabs(titles, start = 0) {
  return `<div class="tabs">${titles.map((n, i) => act("tab:" + (i + start), n, tab === i + start ? 'class="current"' : "")).join("")}</div>`;
}
function setPane(n) {
  tab = n;
  if (page === "settings") root.querySelector(".settings").classList.toggle("upper", n >= 5);
  document
    .querySelectorAll(".tabs button")
    .forEach((el) => el.classList.toggle("current", el.dataset.do === "tab:" + n));
  document.querySelectorAll("[data-pane]").forEach((el) => (el.hidden = +el.dataset.pane !== n));
}
function addressForm() {
  page = "address";
  root.innerHTML = `<form class="address" id="entry"><div class="wide"><div class="line"><label style="width:57px">${t("address")}</label>${input("url", params.text, 'class="wide" dir="ltr" required spellcheck="false" list="addresses" autocomplete="off"')}<datalist id="addresses">${lib.jobs
    .slice(-15)
    .reverse()
    .map((j) => `<option value="${esc(j.url)}"></option>`)
    .join("")}</datalist></div>
 <fieldset><legend>${tick("auth", t("auth"))}</legend><div class="credentials off" id="creds"><label>${t("login")}</label>${input("login", "", "disabled autocomplete=off required")}<label>${t("password")}</label>${input("password", "", "type=password disabled autocomplete=off")}</div></fieldset></div>
 <div class="actions"><button type="submit" class="default">${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div></form>`;
  $("auth").onchange = () => {
    const off = !checked("auth");
    $("creds").classList.toggle("off", off);
    $("login").disabled = $("password").disabled = off;
  };
  $("entry").onsubmit = (e) => {
    e.preventDefault();
    const url = val("url");
    if (!/^https?:\/\/\S/i.test(url)) return notice(t("invalid"));
    if (checked("auth") && !/^https:\/\//i.test(url))
      return notice(tr("Authorization requires HTTPS", "احراز هویت با HTTPS امکان‌پذیر است"));
    entry = {
      urls: url,
      login: checked("auth") ? val("login") : "",
      password: checked("auth") ? $("password").value : "",
    };
    send("resize", { w: 666, h: 256, title: t("fileInfo") });
    fileForm(false);
  };
  $("url").focus();
  $("url").select();
}
function guess(url) {
  const name = url.split(/[?#]/)[0].split("/").slice(3).at(-1) || "download.bin";
  try {
    return decodeURIComponent(name);
  } catch {
    return name;
  }
}
let fileSelection = "",
  afterSave = "";
const stamp = (ms, clock = true) => {
  let d = new Date(ms || Date.now() + 3600000);
  let s = new Date(d.getTime() - d.getTimezoneOffset() * 60000).toISOString();
  return clock ? s.slice(11, 19) : s.slice(0, 10);
};
function progressForm() {
  page = "progress";
  const j = job(params.id);
  if (!j) {
    closeForm();
    return;
  }
  root.className = "progressRoot";
  const hideTab = (i) => btn("hideTab:" + i, tr("Hide tab", "پنهان کردن زبانه"));
  root.innerHTML = `<header class="downloadTitle"><svg width="20" height="20" viewBox="0 0 24 24" style="margin-right:6px" aria-hidden="true"><g transform="rotate(32 12 12)"><ellipse cx="12" cy="12" rx="11" ry="5.6" fill="none" stroke="#52dbd1" stroke-width="1.7"/><ellipse cx="12" cy="12" rx="5.3" ry="9.5" fill="#ead799"/><ellipse cx="12" cy="11" rx="3.5" ry="7" fill="#84c037"/><path d="M12 2Q5 10 12 21" fill="none" stroke="#fff6c4" stroke-width="1.8"/></g><ellipse transform="rotate(-32 12 12)" cx="12" cy="12" rx="11" ry="5.6" fill="none" stroke="#ffbf35" stroke-width="1.5"/></svg><span class="ell" dir="auto">${esc(j.name)}</span><button data-frame="tray" title="${tr("Minimize to system tray", "کوچک کردن کنار ساعت")}"><svg width="22" height="12" viewBox="0 0 22 12"><path d="M0 5H14V8H0Z" fill="#404040"/><path d="M12 2L21 6L12 10Z" fill="#46ef32"/></svg></button><button data-frame="min" title="${tr("Minimize", "کوچک کردن")}">─</button><button data-frame="max" title="${tr("Maximize / Restore", "بزرگ کردن / بازگردانی")}">□</button>${btn("close", "×")}</header>
 <div class="panel progress">${tabs([t("status"), t("speed"), t("after"), t("network")])}
 <div class="tabbody">
 <section data-pane="0"><span class="url ell" dir="ltr" title="${esc(j.url)}">${esc(j.url)}</span><div id="stats" class="stats"></div></section>
 <section data-pane="1" class="fileSpeed"><div class="line"><span>${t("rate")}</span><span id="currentRate"></span></div>
 ${tick("useLimit", tr("Use Speed Limiter", "استفاده از محدودکنندهٔ سرعت"), !!j.limit)}
 <label for="fileLimit">${tr("Maximum download speed:", "حداکثر سرعت دانلود")}</label>
 <div class="line">${input("fileLimit", j.limit || 10, "type=number min=1 max=1000000 required")} KBytes/sec</div>
 ${tick("rememberLimit", tr("Remember Speed Limiter settings for this file on download stop/resume", "حفظ تنظیمات سرعت این فایل هنگام توقف و ادامهٔ دانلود"), !j.temporary_limit && !!j.limit)}${hideTab(1)}</section>
 <section data-pane="2"><div class="ell" dir="auto">${tr("Save To: ", "ذخیره در ")}${esc(j.folder)}</div>
 ${tick("completeDialog", tr("Show download complete dialog", "نمایش پیام اتمام دانلود"), j.completion.dialog)}<hr>
 <div class="explain">${tr('These settings are unavailable when "Show download complete dialog" is turned on', "هنگام نمایش پیام اتمام دانلود این تنظیمات در دسترس نیستند.")}</div>
 ${completionControls(j.completion)}${hideTab(2)}</section>
 <section data-pane="3" class="netCompact"><div class="line"><strong id="netRate" class="wide"></strong>${btn("netEdit", "Multi-Network…")}</div><div id="netGraphs"></div></section>
 </div>
 <div class="meter"><i id="pct"></i></div><div class="rowBtns">${btn("hide", "")}${btn("change", "")}${btn("abort", t("cancel"))}</div>
 <div id="segments">${tr("Start positions and download progress by connections", "موقعیت شروع و پیشرفت دانلود در هر اتصال")}
 <div id="chunks" class="meter"></div>
 <div class="partList"><table><thead><tr><th style="width:37px">N.</th><th style="width:125px">${t("done")}</th><th style="width:59%">${tr("Info", "جزئیات")}</th><th></th></tr></thead><tbody id="partRows"></tbody></table></div></div>
 </div>`;
  const title = root.querySelector(".downloadTitle");
  title.onmousedown = (e) => {
    if (e.button === 0 && !e.target.closest("button")) send("moveDrop");
  };
  title.ondblclick = (e) => {
    if (!e.target.closest("button")) send("progressWindow", { action: "max" });
  };
  title
    .querySelectorAll("[data-frame]")
    .forEach((b) => (b.onclick = () => send("progressWindow", { action: b.dataset.frame })));
  const refresh = () => {
    $("fileLimit").disabled = !checked("useLimit");
    syncCompletion();
  };
  refresh();
  root.querySelector(".tabbody").onchange = () => {
    refresh();
    if ($("fileLimit").reportValidity())
      send("fileSettings", {
        id: j.id,
        limit: checked("useLimit") ? +val("fileLimit") : 0,
        reveal: j.reveal,
        remember: checked("rememberLimit"),
        completion: completionData(),
      });
  };
  setPane(tab);
  progressUpdate();
}
function progressUpdate() {
  const j = job(params.id);
  if (!j) {
    closeForm();
    return;
  }
  const prefs = lib.settings.display;
  const netTab = root.querySelector('[data-do="tab:3"]');
  netTab.hidden = !(j.network ?? lib.settings.network)?.enabled && !j.network_stats;
  if (tab === 3 && netTab.hidden) setPane(0);
  if (tab === 3) networkCharts([j]);
  for (const b of root.querySelectorAll('[data-do^="hideTab"]')) b.hidden = !!prefs.hideButtons;
  for (const [i, hidden] of [
    [1, prefs.hideSpeed],
    [2, prefs.hideAfter],
  ]) {
    root.querySelector(`[data-do="tab:${i}"]`).hidden = !!hidden;
    if (tab === i && hidden) setPane(0);
  }
  $("currentRate").textContent = bytes(j.rate, true) + "/sec";
  if (j.state === "paused" && !j.limit && j.temporary_limit) {
    $("useLimit").checked = false;
    $("fileLimit").disabled = true;
  }
  const name = tr("Resume capability", "امکان ادامه"),
    pc = percent(j);
  const state = limited(j)
    ? limitText()
    : j.phase
      ? t(j.phase)
      : j.state === "finished"
        ? t("complete")
        : t(j.state);
  const pairs = [
    [t("state"), j.error || state + (j.retry ? " · " + t("retry") + " " + j.retry : "")],
    [tr("File size", "حجم فایل"), bytes(j.total, true) || "—"],
    [t("done"), bytes(j.done, true) + "  ( " + pc.toFixed(2) + " % )"],
    [t("rate"), bytes(j.rate, true) + "/sec"],
    [t("eta"), time(eta(j)) || "—"],
    [name, j.lanes || j.done ? t(j.resume ? "yes" : "no") : "—"],
  ];
  if (!$("stats").children.length) {
    $("stats").innerHTML = pairs.map(() => '<span></span><b class="ell" dir="auto"></b>').join("");
  }
  pairs.forEach(([label, value], i) => {
    const key = $("stats").children[2 * i],
      field = key.nextElementSibling;
    if (key.textContent !== label) key.textContent = label;
    if (field.textContent !== value) field.title = field.textContent = value;
  });
  $("pct").style.width = pc + "%";
  const change = root.querySelector("[data-do=change]"),
    cancel = root.querySelector("[data-do=abort]");
  change.textContent =
    j.state === "finished"
      ? t("reveal")
      : ["running", "queued"].includes(j.state)
        ? tr("Pause", "مکث")
        : t("resume");
  change.disabled = j.phase === "stopping";
  cancel.textContent = j.state === "running" ? t("cancel") : t("close");
  root.querySelector("[data-do=hide]").textContent = showParts
    ? tr("<<  Hide details", "<<  پنهان کردن جزئیات")
    : tr("Show details  >>", "نمایش جزئیات  >>");
  $("segments").hidden = !showParts;
  if (!showParts) return;
  const parts = j.parts.length ? j.parts : [j.done];
  const n = parts.length,
    share = (i) => (j.total ? Math.floor((j.total * (i + 1)) / n) - Math.floor((j.total * i) / n) : 0);
  const filled = (v, i) =>
    j.state === "finished" ? 100 : share(i) ? Math.min(100, (v * 100) / share(i)) : 0;
  replace(
    $("chunks"),
    parts
      .map((v, i) => `<span style="width:${100 / n}%"><i style="width:${filled(v, i)}%"></i></span>`)
      .join(""),
  );
  replace(
    $("partRows"),
    parts
      .map(
        (v, i) =>
          `<tr><td>${i + 1}</td><td>${bytes(v, true)}</td><td>${esc(filled(v, i) >= 100 ? t("complete") : j.state === "running" && !v ? t("connecting") : state)}${j.network_lanes?.[i] ? " · " + esc(j.network_lanes[i]) : ""}</td><td>${filled(v, i).toFixed(1)}%</td></tr>`,
      )
      .join(""),
  );
}

function completionForm() {
  const j = job(params.id);
  if (!j || j.state !== "finished") return closeForm();
  page = "complete";
  const path = joinFile(j.folder, j.name);
  const title = tr("Download complete", "پایان دانلود");
  const unit = Math.min(units.length - 1, Math.floor(Math.log2(Math.max(1, j.done)) / 10));
  const size = unit ? (Math.floor(j.done * 100 / 1024 ** unit) / 100).toFixed(2) + "  " + units[unit] : bytes(j.done);
  const exact = j.done >= 1024 ? ` (${j.done} ${tr("Bytes", "بایت")})` : "";
  const copy = tr("Copy the file path", "کپی مسیر فایل");
  root.innerHTML = `<section class="completePane">
    <div class="completeSummary">
      <svg width="40" height="42" viewBox="0 0 40 42" aria-hidden="true">
        <defs>
          <linearGradient id="folderGold" x2="0.2" y2="1">
            <stop stop-color="#fffdd5"/><stop offset=".35" stop-color="#ffeb8a"/><stop offset="1" stop-color="#ffb732"/>
          </linearGradient>
          <linearGradient id="sheetBlue" x2=".8" y2="1">
            <stop stop-color="#59a9ff"/><stop offset=".25" stop-color="#fff"/><stop offset="1" stop-color="#85c7ff"/>
          </linearGradient>
        </defs>
        <path d="M3 14 5 10 13 9 16 11 31 9 32 32 5 38Z" fill="url(#folderGold)" stroke="#c28c2e"/>
        <path d="M6 17 19 1 24 1 36 15 21 32Z" fill="url(#sheetBlue)" stroke="#75a6db"/>
        <path d="m19 2 4 4 2-4" fill="#2277c7"/><path d="m9 17 10 9 14-10" fill="none" stroke="#548ad0"/>
        <path d="M4 38 6 24 10 21 17 22 21 19 36 16 31 31 29 33Z" fill="url(#folderGold)" stroke="#d3a43e"/>
        <path d="M6 35 8 25 10 23 17 24 22 21 34 18" fill="none" stroke="white" opacity=".8"/>
      </svg>
      <div><div>${esc(title)}</div><div dir="auto">${esc(tr("Downloaded", "دانلود شده"))} ${esc(size + exact)}</div></div>
    </div>
    <label>${esc(tr("Address", "آدرس"))}${input("completeUrl", j.url, "readonly dir=ltr spellcheck=false")}</label>
    <label>${esc(tr("The file saved as", "فایل ذخیره شده در"))}${input("completePath", path, "readonly dir=ltr spellcheck=false")}</label>
    <div class="completeActions">
      ${btn("openFile", tr("Open", "باز کردن"))}
      ${btn("openWith", tr("Open with...", "باز کردن با…"))}
      ${btn("reveal", tr("Open folder", "باز کردن پوشه"))}
      ${btn("close", tr("Close", "بستن"))}
    </div>
    <div class="completeFooter">
      ${tick("skipCompletion", tr("Don't show this dialog again", "این پنجره دیگر نمایش داده نشود"), lib.settings.display.options?.showComplete === false)}
      <button type="button" class="pathHandle" id="pathHandle" title="${esc(copy)}" aria-label="${esc(copy)}" draggable="true">
        <svg width="26" height="18" viewBox="0 0 26 18" aria-hidden="true">
          <path d="m9 17-6-5q-1-2 1-2l3 1-5-7q0-2 2-1l4 4-2-5q1-2 2 0l3 5-1-5q2-1 2 1l2 5 1-3q1-1 1 1v6l-3 4z" fill="#fff" stroke="#222"/>
          <path d="M14 9 19 4v3h3V4l4 5-4 5v-3h-3v3z" fill="#ff9400" stroke="#b86000" stroke-width=".6"/>
        </svg>
      </button>
    </div></section>`;
  $("completeUrl").title = j.url;
  $("completePath").title = path;
  $("skipCompletion").onchange = () => send("showCompletion", { enabled: !checked("skipCompletion") });
  $("pathHandle").onclick = () => send("copyText", { text: path });
  $("pathHandle").ondragstart = (e) => {
    e.dataTransfer.effectAllowed = "copy";
    e.dataTransfer.setData("text/plain", path);
    const file = path.replaceAll("\\", "/").split("/").map(encodeURIComponent).join("/");
    e.dataTransfer.setData("text/uri-list", "file://" + (windowsHost ? "/" : "") + file.replace(/^([a-z])%3A\//i, "$1:/"));
  };
}

function formAction(op) {
  const [key, arg] = op.split(":");
  const j = job(params.id);
  switch (key) {
    case "netEdit":
      return child("network", "Multi-Network · " + j.name, { id: j.id });
    case "netSave":
      return saveNetwork();
    case "links":
      return editLinks();
    case "advanced":
      return advanced();
    case "checkAll":
      return checkBatch(true);
    case "uncheck":
      return checkBatch(false);
    case "editBatch":
      return editBatch();
    case "tab":
      setPane(+arg);
      if (page === "progress" && tab === 3) progressUpdate();
      if (page === "network") networkUpdate();
      break;
    case "close":
      send("close", { cancelled: true });
      break;
    case "browse":
      send("browse", { folder: val("folder") });
      break;
    case "saveSettings":
      saveOptions();
      break;
    case "guide":
      if (page === "guide") send("guide", { browser: true });
      else child("guide", t("help"), { topic: "browser" });
      break;
    case "new":
      queueNamePrompt((name) => send("createQueue", { name }));
      break;
    case "choose":
      selectedQueue = arg;
      fileSelection = "";
      scheduleForm();
      break;
    case "deleteQueue":
      ask(
        t("remove"),
        tr(
          "Remove this queue and move its entries to the main queue?",
          "صف حذف و فایل‌های آن به صف اصلی منتقل شوند؟",
        ),
        () => send("removeQueue", { id: selectedQueue }),
      );
      break;
    case "pickAfter":
      send("pickAfter");
      break;
    case "prior":
    case "lower":
      send(key === "prior" ? "qUp" : "qDown", { ids: [fileSelection] });
      break;
    case "qremove":
      send("assign", { ids: [fileSelection], id: "" });
      break;
    case "qhelp":
      child("guide", t("help"), { topic: "helpQ" });
      break;
    case "apply":
      saveQueue(false);
      break;
    case "startNow":
      saveQueue(true);
      break;
    case "stopNow":
      send("toggle", { id: selectedQueue, on: false });
      break;
    case "hide":
      showParts = !showParts;
      send("resize", { w: 714, h: showParts ? 537 : 332, title: j.name });
      progressUpdate();
      break;
    case "change":
      if (j.state === "finished") {
        send("reveal", { id: j.id });
        break;
      }
      send(["running", "queued"].includes(j.state) ? "pause" : "resume", { ids: [j.id] });
      break;
    case "abort":
      if (["running", "queued"].includes(j.state)) send("pause", { ids: [j.id] });
      closeForm();
      break;
    case "openFile":
    case "openWith":
    case "reveal":
      if (j) send(key, { id: j.id });
      break;
    case "hideTab":
      setPane(0);
      display({ [arg === "1" ? "hideSpeed" : "hideAfter"]: true });
      break;
  }
}
function formMessage(reply) {
  if (!started) {
    root.onclick = (e) => {
      const button = e.target.closest("[data-do]");
      if (button) formAction(button.dataset.do);
      const row = e.target.closest("[data-file]");
      if (row) {
        fileSelection = row.dataset.file;
        queueFiles();
      }
    };
    window.onkeydown = (e) => {
      if ($("prompt").open) return;
      if (e.key === "Escape") formAction("close");
      if (e.key === "Enter" && page === "settings" && !e.target.matches("button,textarea,select"))
        saveOptions();
    };
    if (params.kind === "category") categoryForm();
    if (params.kind === "network") networkForm();
    if (params.kind === "properties") propertiesForm();
    if (params.kind === "guide") guideForm();
    if (params.kind === "donate") donationForm();
    if (params.kind === "limiter") limiterForm();
    if (params.kind === "customTools") toolbarForm();
    if (params.kind === "columns") columnsForm();
    if (params.kind === "pattern") patternForm();
    if (params.kind === "clipboardError") clipboardError();
    if (params.kind === "export") exportForm();
    if (params.kind === "drop") dropTarget();
    if (params.kind === "add") {
      if (params.directFile) {
        entry = { urls: params.text };
        send("resize", { w: 666, h: 256, title: t("fileInfo") });
        fileForm(false);
      } else addressForm();
    }
    if (params.kind === "batch") fileForm(true);
    if (params.kind === "settings") settingsForm();
    if (params.kind.startsWith("opt")) optionForm();
    if (params.kind === "schedule") {
      selectedQueue = params.id || "main";
      scheduleForm();
    }
    if (params.kind === "progress") progressForm();
    if (params.kind === "complete") completionForm();
  }
  if (page === "complete") {
    if (reply?.ok === "openFile" || reply?.ok === "reveal") return closeForm();
    if (reply?.error && $("skipCompletion")) $("skipCompletion").checked = lib.settings.display.options?.showComplete === false;
  }
  if (page === "network") networkUpdate(reply);
  if (reply?.ok === "networkSave" && ["file", "batch"].includes(page)) {
    entry.network = reply.network;
    requestPreview();
  }
  if ((page === "settings" || page === "option") && reply) optionsReply(reply);
  if (reply?.ok === "categorySave") {
    if (page === "category") closeForm();
    else if (page === "file") {
      $("category").innerHTML = opts(categories(), reply.id);
      $("category").onchange();
    }
  }
  if (reply?.ok === "updateFile") closeForm();
  if (reply?.ok === "typeName" && reply.text) $("propType").textContent = reply.text;
  if (reply?.ok === "donations") renderDonations(reply.addresses);
  if (reply?.ok === "copyText") notice(tr("Copied", "کپی شد"));
  if (reply?.ok === "guideImage") renderGuideImage(reply);
  if (reply?.ok === "export" && reply.saved) closeForm();
  if (reply?.error) savePending = false;
  if (reply?.ok === "savePath" && reply.path) {
    manualName = true;
    if (page === "properties") $("propPath").value = reply.path;
    else setPath(reply.path);
  }
  if (reply?.ok === "browse" && reply.folder) $("folder").value = reply.folder;
  if (reply?.ok === "add" && savePending) {
    savePending = false;
    if (!entry.later && lib.settings.progress && entry.urls.split(/\r?\n/).length === 1)
      showDownload(lib.jobs.at(-1), true);
    closeForm();
  }
  if (reply?.ok === "settings" && savePending) closeForm();
  if (page === "schedule") {
    if (reply?.ok === "createQueue") {
      selectedQueue = reply.id;
      tab = 1;
      scheduleForm();
    } else if (reply?.ok === "pickAfter" && reply.path) {
      $("afterPath").value = reply.path;
      root.querySelector("[data-do=apply]").disabled = false;
    } else if (reply?.ok === "quota") {
      scheduleForm();
    } else if (reply?.ok === "schedule") {
      selectedQueue = reply.id;
      if (afterSave === "start") send("toggle", { id: selectedQueue, on: true });
      afterSave = "";
      scheduleForm();
      notice(tr("Schedule saved", "زمان‌بندی ذخیره شد"));
    } else if (reply?.ok === "removeQueue") {
      selectedQueue = "main";
      scheduleForm();
    } else if (reply?.ok === "toggle") scheduleForm();
    else queueFiles();
  }
  if (page === "progress") {
    progressUpdate();
  }
}
