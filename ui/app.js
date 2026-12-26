"use strict";
const heads = [
  ["name", 398],
  ["queueCol", 25],
  ["total", 94],
  ["state", 81],
  ["eta", 94],
  ["rate", 119],
  ["tried", 81],
  ["description", 112],
  ["added", 104],
  ["folder", 165],
  ["url", 215],
  ["referer", 210],
  ["parent", 210],
];
const cats = ["archive", "document", "music", "program", "video"];
let filter = "all",
  opened = new Set(["all"]),
  selected = new Set(),
  visible = [],
  anchor = "",
  sort = "",
  order = 1,
  query = "",
  bar = "",
  cache = "",
  expanded = 0,
  searchIdx = -1;
const chosen = () => lib.jobs.filter((j) => selected.has(j.id));
const qitems = () => lib.queues.map((q) => [q.id, qname(q)]);
function initMain() {
  $("root").className = "main";
  $("root").innerHTML = `<nav id="bar"></nav><div id="tools"></div><div id="workspace">
 <aside id="sidebar"><div class="top"><span id="categories"></span><button data-do="sidebar">×</button></div><div id="tree" class="tree" role="tree" aria-labelledby="categories"></div></aside><div id="splitter"></div>
 <div id="grid" tabindex="0"><div id="sheet"><div id="head" class="gridrow"></div><div id="rows"></div><div id="filler" class="gridrow"></div></div></div></div>`;
  $("head").onpointerdown = reorderColumn;
  $("tree").onkeydown = treeKeys;
  $("grid").onscroll = hideMenus;
  $("grid").onpointerdown = startRowSelection;
  $("workspace").onpointerdown = (e) => {
    const col = e.target.dataset.col,
      side = e.target === $("splitter");
    if (!col && !side) return;
    const origin = e.clientX,
      width = side ? $("sidebar").offsetWidth : e.target.parentElement.offsetWidth;
    const widths = { ...lib.settings.display.widths };
    let size = width;
    document.onpointermove = (ev) => {
      size = Math.min(side ? 460 : 1100, Math.max(side ? 120 : 24, width + ev.clientX - origin));
      if (side) $("sidebar").style.width = size + "px";
      else {
        widths[col] = size;
        columns(widths);
      }
    };
    document.onpointerup = () => {
      document.onpointermove = document.onpointerup = null;
      display(side ? { side: size } : { widths });
    };
  };
}
function columns(widths = lib.settings.display.widths || {}) {
  const hidden = hiddenColumns();
  const cols = orderedHeads().filter(([k]) => !hidden.has(k));
  $("sheet").style.setProperty(
    "--cols",
    cols.map(([k, w]) => (widths[k] || w) + "px").join(" ") + " minmax(0,1fr)",
  );
  replace(
    $("head"),
    cols
      .map(
        ([k]) =>
          `<button data-sort="${k}" title="${t(k)}"><span class="ell">${t(k)}</span>${sort === k ? `<b>${order > 0 ? "▲" : "▼"}</b>` : ""}<i data-col="${k}"></i></button>`,
      )
      .join("") + "<div></div>",
  );
  replace($("filler"), cols.map(() => "<div></div>").join("") + "<div></div>");
  return cols;
}
const matches = (j, k) =>
  k === "all" ||
  (k === "pending" && j.state !== "finished") ||
  (k === "finished" && j.state === "finished") ||
  (k === "queues" && !!j.queue && j.state !== "finished") ||
  (k === "grab" && j.description.startsWith("[Grab]")) ||
  (k.startsWith("q:") && j.queue === k.slice(2) && j.state !== "finished");
function mainView() {
  const prefs = lib.settings.display;
  if (cache !== JSON.stringify(lib.settings)) {
    cache = JSON.stringify(lib.settings);
    $("bar").innerHTML = ["tasks", "file", "downloads", "view", "help", "registration"]
      .map((k) => `<button data-bar="${k}" title="${esc(t(k))}"><bdi>${esc(t(k))}</bdi></button>`)
      .join("");

    $("sidebar").style.width = (prefs.side || 166) + "px";
    $("categories").textContent = t("category");
    $("tools").classList.toggle("compact", !!prefs.compact);
    $("tools").hidden = !!prefs.noTools;
    $("grid").style.fontFamily = prefs.fontFamily
      ? JSON.stringify(prefs.fontFamily) + ', "Segoe UI", Tahoma, sans-serif'
      : "";
    $("grid").style.fontStyle = prefs.italic ? "italic" : "";
    $("grid").style.fontWeight = prefs.fontWeight || 400;
    $("grid").style.setProperty("--font", (prefs.font || 13) + "px");
    $("grid").style.setProperty("--row", Math.max(21, (prefs.font || 13) + 8) + "px");
  }
  $("sidebar").hidden = $("splitter").hidden = lib.settings.categories === false;
  categoryTree();
  visible = lib.jobs.filter((j) =>
    filter.startsWith("q:")
      ? matches(j, filter)
      : matches(j, filter.split(":")[0]) &&
        (!filter.includes(":") || j.category === filter.slice(filter.indexOf(":") + 1)),
  );
  const key = (j) => (sort === "eta" ? eta(j) : sort === "queueCol" ? j.queue : j[sort]);
  if (sort)
    visible.sort((a, b) => {
      const x = key(a),
        y = key(b);
      return order * (typeof x === "string" ? x.localeCompare(y) : (x || 0) - (y || 0));
    });
  const ids = new Set(visible.map((j) => j.id));
  selected = new Set([...selected].filter((id) => ids.has(id)));
  const cols = columns();
  const rows = $("rows"),
    layout = cols.map(([k]) => k).join();
  if (rows.dataset.layout !== layout) {
    rows.replaceChildren();
    rows.dataset.layout = layout;
  }
  const existing = new Map(Array.from(rows.children, (r) => [r.dataset.id, r]));
  for (const [i, j] of visible.entries()) {
    const q = lib.queues.find((q) => q.id === j.queue);
    let row = existing.get(j.id);
    if (!row) {
      row = document.createElement("div");
      row.className = "gridrow";
      row.dataset.id = j.id;
      row.innerHTML =
        cols.map(() => '<div><span class="ell" dir="auto"></span></div>').join("") + "<div></div>";
    }
    existing.delete(j.id);
    if (rows.children[i] !== row) rows.insertBefore(row, rows.children[i] || null);
    row.classList.toggle("selected", selected.has(j.id));
    const previous = row._data;
    if (
      previous &&
      row._budget === limited(j) &&
      row._lang === language &&
      row._queueName === q?.name &&
      [
        "name",
        "url",
        "folder",
        "total",
        "done",
        "rate",
        "state",
        "phase",
        "tried",
        "added",
        "description",
        "referer",
        "parent",
        "error",
        "queue",
      ].every((k) => previous[k] === j[k])
    )
      continue;
    row._budget = limited(j);
    row._data = j;
    row._queueName = q?.name;
    row._lang = language;
    const cells = {
      name: j.name,
      total: bytes(j.total),
      state: limited(j)
        ? limitText()
        : j.state === "finished"
          ? t("complete")
          : j.state === "running" && !j.phase
            ? j.total
              ? percent(j).toFixed(2) + " %"
              : t("running")
            : t(j.phase || j.state),
      eta: time(eta(j)),
      rate: j.rate ? bytes(j.rate) + "/sec" : "",
      tried: fmtDate(j.tried),
      description: j.description,
      added: fmtDate(j.added),
      folder: j.folder,
      url: j.url,
      referer: j.referer,
      parent: j.parent,
    };
    for (const [n, [k]] of cols.entries()) {
      const cell = row.children[n];
      if (k === "queueCol") {
        cell.className = "queueCell";
        const hint = q ? qname(q) : "";
        if (cell.title !== hint) cell.title = hint;
        replace(cell, j.state !== "finished" && q ? picture("queue") : "");
        continue;
      }
      const value = String(cells[k] ?? ""),
        hint = k === "state" && j.error ? j.error : value;
      if (cell.title !== hint) cell.title = hint;
      if (k === "name" && cell._file !== value) {
        cell.querySelector(".shellIcon")?.remove();
        cell.insertAdjacentHTML("afterbegin", fileIcon(value));
        cell._file = value;
      }
      if (cell.lastElementChild.textContent !== value) cell.lastElementChild.textContent = value;
    }
  }
  for (const row of existing.values()) row.remove();
  const selectedJobs = chosen();
  const canStop = selectedJobs.some((j) => ["running", "queued"].includes(j.state)),
    canStart = selectedJobs.some((j) => !["running", "finished"].includes(j.state)),
    running = selectedJobs.some((j) => j.state === "running");
  const inactive = {
    tell: !params.repository,
    resume: !canStart,
    pause: !canStop,
    pauseAll: !lib.jobs.some((j) => ["running", "queued"].includes(j.state)),
    remove: !selectedJobs.length || running,
    clear: !lib.jobs.some((j) => j.state === "finished"),
    again: !selectedJobs.length || running,
  };
  const buttons = toolbarItems();
  const tools = buttons.map((k, i) => toolMarkup(k, i)).join("");
  $("tools").style.setProperty(
    "--button-count",
    Math.max(1, buttons.filter((k) => k !== "separator").length),
  );
  $("tools").style.setProperty(
    "--extra-width",
    buttons.reduce((n, k) => n + (k === "separator" ? 9 : ["start", "stop"].includes(k) ? 20 : 0), 0) +
      2 +
      "px",
  );
  $("tools").classList.toggle("depth", prefs.theme === "3d");
  replace($("tools"), tools);
  for (const b of $("tools").querySelectorAll(".tool")) {
    const off = !!inactive[b.dataset.do];
    if (b.disabled !== off) b.disabled = off;
  }
  return inactive;
}
function startRowSelection(e) {
  if (e.button !== 0 || e.pointerType !== "mouse" || !visible.length) return;
  const grid = e.currentTarget, rows = $("rows");
  const first = e.target.closest("[data-id]")?.dataset.id;
  if (!first && !e.target.closest("#filler")) return;
  const origin = e.shiftKey && visible.some((j) => j.id === anchor) ? anchor : first;
  const previous = (e.ctrlKey || (!windowsHost && e.metaKey)) ? [...selected] : [];
  const startY = e.clientY + grid.scrollTop;
  let box, last, frame, x = e.clientX, y = e.clientY;

  function update() {
    frame = 0;
    const top = $("head").getBoundingClientRect().bottom;
    const bounds = grid.getBoundingClientRect();
    const bottom = bounds.top + grid.clientTop + grid.clientHeight;
    const height = rows.firstElementChild?.getBoundingClientRect().height;
    if (!height) return;
    const before = grid.scrollTop;
    if (y < top || y > bottom) grid.scrollTop += (y < top ? -1 : 1) * height / 2;
    if (grid.scrollTop !== before) frame = requestAnimationFrame(update);
    const left = bounds.left + grid.clientLeft;
    const right = left + grid.clientWidth;
    const endX = Math.max(left, Math.min(right, x));
    const fromY = Math.max(top, Math.min(bottom, startY - grid.scrollTop));
    const endY = Math.max(top, Math.min(bottom, y));
    Object.assign(box.style, {
      left: Math.min(e.clientX, endX) + "px",
      top: Math.min(fromY, endY) + "px",
      width: Math.abs(endX - e.clientX) + "px",
      height: Math.abs(endY - fromY) + "px",
    });
    const pos = Math.min(bottom - 1, endY) - rows.getBoundingClientRect().top;
    const end = Math.max(0, Math.min(visible.length - 1, Math.floor(pos / height)));
    if (!origin && pos >= rows.offsetHeight && last === undefined) return;
    if (visible[end]?.id === last) return;
    last = visible[end].id;
    const start = origin ? visible.findIndex((j) => j.id === origin) : visible.length - 1;
    if (start < 0) return;
    anchor = visible[start].id;
    selected = new Set(previous);
    for (let i = Math.min(start, end); i <= Math.max(start, end); i++) selected.add(visible[i].id);
    mainView();
  }
  function move(ev) {
    if (ev.pointerId !== e.pointerId) return;
    if (!box) {
      if (Math.hypot(ev.clientX - e.clientX, ev.clientY - e.clientY) < 4) return;
      grid.setPointerCapture(e.pointerId);
      box = document.createElement("div");
      box.className = "selection-box";
      document.body.append(box);
      hideMenus();
    }
    x = ev.clientX;
    y = ev.clientY;
    if (!frame) update();
  }
  function finish(ev) {
    if (ev.pointerId != null && ev.pointerId !== e.pointerId) return;
    cancelAnimationFrame(frame);
    box?.remove();
    window.removeEventListener("pointermove", move);
    window.removeEventListener("pointerup", finish);
    window.removeEventListener("pointercancel", finish);
    window.removeEventListener("blur", finish);
  }
  window.addEventListener("pointermove", move);
  window.addEventListener("pointerup", finish);
  window.addEventListener("pointercancel", finish);
  window.addEventListener("blur", finish);
}
function selectRow(id, multi = false, shift = false) {
  const a = visible.findIndex((j) => j.id === anchor),
    b = visible.findIndex((j) => j.id === id);
  if (shift && a >= 0 && b >= 0)
    selected = new Set(visible.slice(Math.min(a, b), Math.max(a, b) + 1).map((j) => j.id));
  else {
    if (!multi) selected.clear();
    if (multi && selected.has(id)) selected.delete(id);
    else selected.add(id);
    anchor = id;
  }
  mainView();
}
function menuItems(k) {
  const choices = chosen(),
    busy = choices.some((j) => j.state === "running"),
    one = choices.length === 1,
    prefs = lib.settings.display;
  const dis = (x) =>
    ({
      pause: !choices.some((j) => ["running", "queued"].includes(j.state)),
      pauseAll: !lib.jobs.some((j) => ["running", "queued"].includes(j.state)),
      remove: !choices.length || busy,
      again: !choices.length || busy,
      resume: !choices.some((j) => !["running", "finished"].includes(j.state)),
      clear: !lib.jobs.some((j) => j.state === "finished"),
    })[x];
  const m = (id, title = t(id), off = false, sub = false, mark = false) => ({ id, title, off, sub, mark }),
    sub = (id, title) => m(id, title, false, true);
  const commands = {
    tasks: [
      m("add", tr("Add new download", "افزودن دانلود جدید")),
      m("batch"),
      m("batchClipboard", tr("Add batch download from clipboard", "افزودن گروهی از کلیپ‌بورد")),
      m("grab", tr("Run site grabber", "دریافت لینک‌های صفحه")),
      0,
      m("drop", tr("Show drop target", "نمایش محل رها کردن لینک")),
      0,
      sub("exportMenu", tr("Export", "خروجی")),
      sub("importMenu", tr("Import", "ورودی")),
      0,
      m("quit", tr("Exit", "خروج")),
    ],
    file: [
      m("pause", tr("Stop Download", "توقف دانلود"), dis("pause")),
      m("remove", tr("Remove", "حذف"), dis("remove")),
      m("resume", tr("Download Now", "دانلود اکنون"), dis("resume")),
      m("again", t("again"), dis("again")),
    ],
    downloads: [
      m("pauseAll", tr("Pause All", "مکث همه"), dis("pauseAll")),
      m("pauseAll", t("pauseAll"), dis("pauseAll")),
      0,
      m("clear", tr("Delete All Completed", "پاک کردن همهٔ کامل‌ها"), dis("clear")),
      0,
      m("find", tr("Find (Ctrl-F)", "جستجو (Ctrl-F)")),
      m("next", tr("Find Next (F3)", "جستجوی بعدی (F3)")),
      0,
      m("schedule"),
      sub("startMenu", t("start")),
      sub("stopMenu", t("stop")),
      0,
      sub("limitMenu", t("speed")),
      0,
      m("settings"),
    ],
    view: [
      m(
        "sidebar",
        lib.settings.categories
          ? tr("Hide categories", "پنهان کردن دسته‌ها")
          : tr("Show categories", "نمایش دسته‌ها"),
      ),
      sub("arrange", tr("Arrange files", "مرتب‌سازی")),
      sub("toolbar", tr("Toolbar", "نوار ابزار")),
      sub("tray", tr("NDM tray icon", "نماد NDM کنار ساعت")),
      m("columns", tr("Customize URL List...", "ستون‌های فهرست…")),
      m("dark", tr("Dark Mode support", "حالت تیره"), false, false, lib.settings.dark),
      sub("font", tr("Font", "قلم")),
      0,
      sub("lang", tr("Language", "زبان")),
    ],
    help: [
      m("help", tr("Help contents", "محتوای راهنما")),
      m("tutorial", tr("Tutorials", "آموزش")),
      m("helpQ", tr("Scheduler and queues", "صف و زمان‌بندی")),
      m("helpGrab", tr("Grabber Help", "راهنمای دریافت لینک")),
      0,
      m("tip", tr("Tip of the Day...", "نکتهٔ روز")),
      0,
      m("home", tr("NDM Home Page", "صفحهٔ اصلی NDM"), !params.repository),
      m("support", tr("Contact NDM Support", "تماس با پشتیبانی NDM"), !params.repository),
      0,
      m("updates", tr("Check for updates...", "بررسی به‌روزرسانی…"), !params.repository),
      0,
      m("about", tr("About NDM", "دربارهٔ NDM")),
      m("tell", tr("Tell a friend", "معرفی به دوست"), !params.repository),
    ],
    registration: [
      m("license", tr("Registration information", "اطلاعات ثبت")),
      m("license", tr("Nut is free to use", "استفاده از Nut رایگان است")),
    ],
    context: [
      m("openFile", tr("Open", "باز کردن"), !one || choices[0].state !== "finished"),
      m("openWith", tr("Open with...", "باز کردن با…"), !one || choices[0].state !== "finished"),
      m("reveal", tr("Open folder", "باز کردن پوشه"), !one || choices[0].state !== "finished"),
      0,
      m(
        "rename",
        tr("Move/Rename (Ctrl-M)", "انتقال یا تغییر نام (Ctrl-M)"),
        !one || busy || choices[0].state === "queued",
      ),
      0,
      m("again", t("again"), busy || choices.some((j) => j.state !== "finished")),
      0,
      m("resume", tr("Resume Download", "ادامه دانلود"), dis("resume")),
      m("pause", tr("Stop Download", "توقف دانلود"), dis("pause")),
      0,
      m(
        "refreshURL",
        tr("Refresh download address", "به‌روزرسانی آدرس دانلود"),
        !one || busy || choices[0].state === "queued",
      ),
      0,
      m("remove", tr("Remove", "حذف"), dis("remove")),
      0,
      sub("assignMenu", tr("Move to queue", "انتقال به صف")),
      m("detach", tr("Delete from queue", "حذف از صف"), busy || !choices.some((j) => j.queue)),
      0,
      sub("double", tr("On Double click", "هنگام دوبار کلیک")),
      0,
      m("jobNetwork", "Multi-Network…", !one),
      m("info", t("info"), !one),
    ],
    double: [
      m("double:open", tr("Open", "باز کردن"), false, false, prefs.double !== "info"),
      m("double:info", t("info"), false, false, prefs.double === "info"),
    ],
    exportMenu: [
      m("export:ef2", tr("To NDM export file...", "فایل خروجی NDM…")),
      m("export:txt", tr("To text file...", "فایل متنی…")),
    ],
    importMenu: [
      m("import:ef2", tr("From NDM export file...", "از فایل خروجی NDM…")),
      m("import:txt", tr("From text file...", "از فایل متنی…")),
    ],
    limitMenu: [
      m("limit:on", tr("Turn on", "روشن"), false, false, lib.settings.limiter.enabled),
      m("limit:off", tr("Turn off", "خاموش"), false, false, !lib.settings.limiter.enabled),
      0,
      m("speed", tr("Settings...", "تنظیمات…")),
    ],
    lang: languages.map(([code, name]) => m(code, name, false, false, language === code)),
    arrange: [
      m("sort:", tr("Queue order", "ترتیب صف"), false, false, !sort),
      ...heads.map(([key]) => m("sort:" + key, t(key), false, false, sort === key)),
    ],
    font: [
      m("chooseFont", tr("Choose font...", "انتخاب قلم…")),
      m("resetFont", tr("Reset to default font", "بازگشت به قلم پیش‌فرض")),
    ],
    toolbar: [
      m("customTools", tr("Customize...", "سفارشی‌سازی…")),
      0,
      m("buttons:large", tr("Large Buttons", "دکمه‌های بزرگ"), false, false, !prefs.compact),
      m("buttons:small", tr("Small Buttons", "دکمه‌های کوچک"), false, false, !!prefs.compact),
      0,
      m("lookTools", tr("Look for new toolbars", "جستجوی نوار ابزار جدید")),
      0,
      m("theme:neon", "Neon", false, false, !prefs.theme || prefs.theme === "neon"),
      m("theme:3d", tr("3D Style", "سبک سه‌بعدی"), false, false, prefs.theme === "3d"),
      ...(prefs.themes || []).map((theme, i) =>
        m("theme:" + i, theme.name, false, false, prefs.theme === String(i)),
      ),
    ],
    tray: [
      m("tray:3d", tr("3D style", "سبک سه‌بعدی"), false, false, prefs.trayStyle !== "classic"),
      m("tray:classic", tr("Classic style", "سبک کلاسیک"), false, false, prefs.trayStyle === "classic"),
    ],
  };
  if (k === "assignMenu")
    return [
      ...lib.queues
        .filter((q) => !choices.every((j) => j.queue === q.id))
        .map((q) => m("assignMenu:" + q.id, qname(q), busy)),
      m("createQueue", tr("Create new queue", "ساخت صف جدید"), busy),
    ];
  if (["startMenu", "stopMenu"].includes(k)) {
    const prefix = k === "startMenu" ? tr("Start ", "شروع ") : tr("Stop ", "توقف ");
    return lib.queues.map((q) => m(k + ":" + q.id, prefix + qname(q)));
  }
  return commands[k] || [];
}
function hideMenus() {
  $("menus").replaceChildren();
  bar = "";
  document.querySelectorAll("#bar .active").forEach((el) => el.classList.remove("active"));
}
function menu(k, x, y, sub = false) {
  if (!sub) hideMenus();
  else $("sub")?.remove();
  const box = document.createElement("div");
  box.className = "menu";
  box.dataset.menu = k;
  box.id = sub ? "sub" : "topMenu";
  box.style.minWidth =
    {
      context: 287,
      assignMenu: 258,
      double: 227,
      tasks: 357,
      file: 215,
      downloads: 256,
      view: 247,
      help: 256,
      registration: 229,
      lang: 246,
    }[k] + "px";
  box.innerHTML = menuItems(k)
    .map((a) =>
      a
        ? `<button ${a.sub ? "data-sub" : "data-do"}="${esc(a.id)}" ${disabled(a.off)}><span class="mark">${a.mark ? (["toolbar", "tray", "lang", "double"].includes(k) ? "•" : "✓") : ""}</span><bdi>${esc(a.title)}</bdi>${a.sub ? '<span class="arr">›</span>' : ""}</button>`
        : "<hr>",
    )
    .join("");
  $("menus").append(box);
  if (sub && x + box.offsetWidth > innerWidth)
    x = $("topMenu").getBoundingClientRect().left - box.offsetWidth + 3;
  box.style.left = Math.max(0, Math.min(x, innerWidth - box.offsetWidth)) + "px";
  if (k === "lang") {
    const current = box.querySelector(".mark:not(:empty)");
    if (current) box.scrollTop = Math.max(0, current.parentNode.offsetTop - box.clientHeight / 2);
  }
  box.style.top = Math.max(0, Math.min(y, innerHeight - box.offsetHeight)) + "px";
}
function openBar(b) {
  const r = b.getBoundingClientRect();
  menu(b.dataset.bar, r.left, r.bottom);
  bar = b.dataset.bar;
  b.classList.add("active");
}
function sortBy(k) {
  if (k === sort && order === -1) {
    sort = "";
    order = 1;
  } else {
    order = k === sort ? -1 : 1;
    sort = k;
  }
  mainView();
}
function showDownload(j, automatic = false) {
  if (j?.state === "finished") {
    if (!automatic) child("complete", tr("Download complete", "پایان دانلود"), { id: j.id });
    return;
  }
  if (j)
    child("progress", j.name, {
      id: j.id,
      start: automatic ? lib.settings.display.options?.progress?.start : "normal",
    });
}
function openAdd(text = "", proxy = null, batch = false) {
  child(batch ? "batch" : "add", batch ? t("batch") : t("newAddress"), { text, proxy });
}
function findNext() {
  if (!query) return command("find");
  const i = visible.findIndex(
    (j, n) => n > searchIdx && [j.url, j.name, j.description].some((s) => s.toLowerCase().includes(query)),
  );
  if (i === -1) {
    searchIdx = -1;
    return notice(tr("No more matches", "مورد دیگری پیدا نشد"));
  }
  searchIdx = i;
  selectRow(visible[i].id);
  document.querySelector(".gridrow.selected")?.scrollIntoView({ block: "center" });
}

function command(op) {
  const items = chosen(),
    j = items[0],
    ids = [...selected],
    prefs = lib.settings.display;
  const [key, arg] = op.split(":");
  if (languages.some(([code]) => code === key)) return saveSettings({ lang: key });
  switch (key) {
    case "network":
      child("network", "Multi-Network");
      break;
    case "jobNetwork":
      if (j) child("network", "Multi-Network · " + j.name, { id: j.id });
      break;
    case "add":
      child("add", t("newAddress"), { prefill: true });
      break;
    case "batchClipboard":
      send("clipboard", { batch: true });
      break;
    case "batch":
      child("pattern", tr("Batch download", "دانلود گروهی"));
      break;
    case "export":
      child("export", tr("Export download list", "خروجی فهرست دانلود"), {
        format: arg,
        ids,
        queue: filter.startsWith("q:") ? filter.slice(2) : "main",
      });
      break;
    case "import":
      send("import", { format: arg });
      break;
    case "settings":
      child("settings", t("config"));
      break;
    case "schedule":
      child("schedule", t("schedule"), { id: filter.startsWith("q:") ? filter.slice(2) : "main" });
      break;
    case "progress":
      showDownload(j);
      break;
    case "start":
    case "stop":
    case "startMenu":
    case "stopMenu":
      send("toggle", {
        id: arg || (filter.startsWith("q:") ? filter.slice(2) : "main"),
        on: key.startsWith("start"),
      });
      break;
    case "assignMenu":
      send("assign", { ids, id: arg });
      break;
    case "remove":
      if (j && !items.some((x) => x.state === "running"))
        ask(t("remove"), t("removeHint"), () => send("remove", { ids }));
      break;
    case "clear":
      ask(t("clear"), t("clearHint"), () => send("clear"));
      break;
    case "again":
      ask(
        t("again"),
        tr(
          "Restart the selected items from the beginning? Existing completed files are kept.",
          "دانلود موارد انتخابی از ابتدا شروع شود؟ فایل‌های کامل حفظ می‌شوند.",
        ),
        () => send("again", { ids }),
      );
      break;
    case "resume":
    case "pause":
    case "up":
    case "down":
    case "pauseAll":
    case "later":
      send(key, { ids });
      break;
    case "sort":
      sortBy(arg);
      break;
    case "double":
      display({ double: arg });
      break;
    case "createQueue":
      queueNamePrompt((name) => send("createQueue", { ids, name }));
      break;
    case "detach":
      send("assign", { ids, id: "" });
      break;
    case "openFile":
    case "openWith":
      if (j) send(key, { id: j.id });
      break;
    case "rename":
    case "refreshURL":
    case "info":
      if (j && items.length === 1)
        child("properties", tr("File Properties", "ویژگی‌های فایل"), {
          id: j.id,
          focus: key === "refreshURL" ? "url" : "path",
        });
      break;
    case "copy":
    case "reveal":
      if (j) send(key, { id: j.id });
      break;
    case "copyList":
      send("copyText", { text: (items.length ? items : visible).map((j) => j.url).join("\r\n") });
      break;
    case "sidebar":
      saveSettings({ categories: !lib.settings.categories });
      break;
    case "dark":
      saveSettings({ dark: !lib.settings.dark });
      break;
    case "resetFont":
      display({ font: 13, fontFamily: "", italic: false, fontWeight: 400 });
      break;
    case "chooseFont":
      send("chooseFont");
      break;
    case "buttons":
      display({ compact: arg === "small", noTools: false });
      break;
    case "theme":
      display({ theme: arg, noTools: false });
      break;
    case "tray":
      display({ trayStyle: arg });
      break;
    case "lookTools":
      send(key);
      break;
    case "limit":
      saveSettings({ limiter: { ...lib.settings.limiter, enabled: arg === "on" } });
      break;
    case "speed":
      child("limiter", tr("Speed Limiter settings", "تنظیمات محدودیت سرعت"));
      break;
    case "customTools":
      child("customTools", tr("Customize Toolbar", "سفارشی‌سازی نوار ابزار"));
      break;
    case "columns":
      child("columns", tr("Columns", "ستون‌ها"));
      break;
    case "find":
      promptBox(tr("Find", "جستجو"), input("query", query, 'dir="auto" required'), () => {
        query = val("query").toLowerCase();
        searchIdx = -1;
        findNext();
      });
      break;
    case "next":
      findNext();
      break;
    case "license":
      child("donate", t("registration"));
      break;
    case "about":
      showInfo(tr("About NDM", "دربارهٔ NDM"), `Nut Download Manager ${params.version}\n${params.platform || "Windows x64 · Rust · WebView2"}\nMIT License`);
      break;
    case "tip":
    case "helpQ":
    case "tutorial":
    case "help":
    case "helpGrab":
      child("guide", t("help") + " — Nut Download Manager", { topic: key });
      break;
    case "grab":
      showInfo(t("grab"), tr("This feature is not available in this program.", "این قابلیت توی این برنامه وجود نداره"));
      break;
    case "drop":
      child("drop", "Nut");
      break;
    default:
      send(op);
  }
}
function mainEvents() {
  // Ignore flyovers and transitions between the icon and label of one button.
  let pending;
  const tools = $("tools");
  tools.addEventListener("pointerover", (e) => {
    const b = e.target.closest("button");
    if (!b || b.contains(e.relatedTarget) || b.disabled ||
        !["add", "settings", "network", "schedule"].includes(b.dataset.do)) return;
    clearTimeout(pending);
    pending = setTimeout(() => send("warmDialog"), 28);
  });
  tools.addEventListener("pointerout", (e) => {
    if (!e.target.closest("button")?.contains(e.relatedTarget)) clearTimeout(pending);
  });
  tools.addEventListener("pointerdown", () => clearTimeout(pending));
  document.addEventListener("pointerover", (e) => {
    const b = e.target.closest("button");
    if (!b) return;
    if (bar && b.dataset.bar && b.dataset.bar !== bar) {
      openBar(b);
      return;
    }
    if (b.closest("#topMenu") && !b.contains(e.relatedTarget)) {
      $("sub")?.remove();
      document.querySelectorAll(".menu .active").forEach((el) => el.classList.remove("active"));
      if (b.dataset.sub) {
        b.classList.add("active");
        const r = b.getBoundingClientRect();
        menu(b.dataset.sub, r.right - 3, r.top, true);
      }
    }
  });
  document.addEventListener("click", (e) => {
    const b = e.target.closest("button"),
      d = b?.dataset || {},
      row = e.target.closest("[data-id]");
    if (d.bar) {
      if (bar === d.bar) hideMenus();
      else openBar(b);
      return;
    }
    if (d.sub) {
      const r = b.getBoundingClientRect();
      if (!b.closest(".menu")) menu(d.sub, r.left, r.bottom);
      else menu(d.sub, r.right - 3, r.top, true);
      return;
    }
    hideMenus();
    if (d.do) {
      if (d.do !== "dismiss") command(d.do);
    } else if (d.twist) {
      if (opened.has(d.twist)) {
        opened.delete(d.twist);
        if (filter.startsWith(d.twist + ":") || (d.twist === "queues" && filter.startsWith("q:"))) {
          filter = d.twist;
          selected.clear();
        }
      } else opened.add(d.twist);
      mainView();
    } else if (e.target.closest("[data-nav]")) {
      filter = e.target.closest("[data-nav]").dataset.nav;
      selected.clear();
      $("grid").scrollTop = 0;
      mainView();
      $("tree").querySelector(".current")?.focus({ preventScroll: true });
    } else if (d.sort && !e.target.dataset.col) sortBy(d.sort);
    else if (row) selectRow(row.dataset.id, e.ctrlKey || (!windowsHost && e.metaKey), e.shiftKey);
    else if (e.target.closest("#filler")) {
      selected.clear();
      mainView();
    }
  });
  $("root").ondblclick = (e) => {
    const row = e.target.closest("[data-id]"),
      node = e.target.closest("[data-nav]");
    if (row) {
      const j = job(row.dataset.id);
      if (lib.settings.display.double === "info") command("info");
      else if (j.state === "finished") send("openFile", { id: j.id });
      else showDownload(j);
    } else if (node) {
      const k = node.dataset.nav;
      if (k.startsWith("q:")) command("schedule");
      else if (k === "grab") command("grab");
      else if (k.includes(":")) editCategory(k.slice(k.indexOf(":") + 1));
      else {
        opened.has(k) ? opened.delete(k) : opened.add(k);
        mainView();
      }
    }
  };
  document.oncontextmenu = (e) => {
    e.preventDefault();
    const row = e.target.closest("[data-id]");
    if (row && !selected.has(row.dataset.id)) selectRow(row.dataset.id);
    menu(row ? "context" : e.target.closest("#head") ? "arrange" : "tasks", e.clientX, e.clientY);
  };
  window.onblur = hideMenus;
  window.onkeydown = (e) => {
    if ($("prompt").open) return;
    if (e.isComposing || e.altKey || (e.metaKey && windowsHost)) return;
    const shortcut = e.ctrlKey || e.metaKey;
    const k = /^Key[A-Z]$/.test(e.code) ? e.code.slice(3).toLowerCase() : e.key.toLowerCase();
    if (k === "escape") {
      hideMenus();
      return;
    }
    if (shortcut && k === "a") {
      hideMenus();
      e.preventDefault();
      selected = new Set(visible.map((j) => j.id));
      mainView();
      return;
    }
    const op = shortcut
      ? { n: "add", v: "clipboard", c: "copy", f: "find", m: "rename" }[k]
      : {
          f3: "next",
          delete: "remove",
          enter: "progress",
          " ": chosen().some((j) => j.state === "running") ? "pause" : "resume",
          insert: "add",
          f1: "help",
        }[k];
    if (op) {
      hideMenus();
      e.preventDefault();
      command(op);
    }
  };
  window.ondragover = (e) => e.preventDefault();
  window.ondrop = (e) => {
    e.preventDefault();
    $("prompt").close();
    const s = dropLinks(e.dataTransfer);
    if (/^https?:\/\//i.test(s)) openAdd(s, null, s.includes("\n"));
  };
}
let previousCount = null;
function mainMessage(reply, drafts) {
  if (previousCount !== null && lib.jobs.length > previousCount) {
    filter = "all";
    selected = new Set([lib.jobs.at(-1).id]);
  }
  previousCount = lib.jobs.length;
  if (!started) {
    initMain();
    mainEvents();
  }
  if (reply?.ok === "resume" && lib.settings.progress && selected.size === 1) showDownload(chosen()[0], true);
  if (reply?.ok === "add" || reply?.ok === "again") {
    selected.clear();
    filter = "all";
  }
  mainView();
  if (reply?.ok === "lookTools") themeResults(reply.themes);
  if (["copyText", "copy"].includes(reply?.ok)) notice(t("copied"));
  if (reply?.ok === "clipboard" || reply?.ok === "import") {
    if (reply.batch) {
      const title =
        reply.ok === "import"
          ? tr("Import links into Nut", "ورود لینک‌ها به Nut")
          : tr("Batch download from clipboard.", "دانلود گروهی از کلیپ‌بورد");
      if (!reply.text) {
        if (reply.ok === "clipboard") child("clipboardError", title);
        return;
      }
      child("batch", title, {
        text: reply.text || "",
        clipboard: true,
        referers: reply.referers || {},
      });
      return;
    }
    if (!reply.text) {
      if (reply.ok === "clipboard") openAdd();
      return;
    }
    openAdd(reply.text, null, reply.text.includes("\n"));
  }
  if (reply?.ok === "grab") {
    const links = new Set();
    for (const found of reply.html.matchAll(/\s(?:href|src)\s*=\s*(?:"([^"]+)"|'([^']+)'|([^\s>]+))/gi)) {
      try {
        const u = new URL((found[1] || found[2] || found[3]).replaceAll("&amp;", "&"), reply.url);
        if (!["https:", "http:"].includes(u.protocol) || u.username || u.password) continue;
        u.hash = "";
        if (autoAllowed(u.href)) links.add(u.href);
        if (links.size === 500) break;
      } catch {}
    }
    reply.text = [...links].join("\n");
    if (reply.text) child("batch", t("grab"), { text: reply.text, grab: true, parent: reply.url });
    else notice(tr("No links found", "لینکی پیدا نشد"));
  }
  for (const d of drafts) {
    const prefs = lib.settings.display.options || {};
    if (d.clipboard && !autoAllowed(d.url)) continue;
    const browserRoute = prefs.browserProxy !== false ? d.proxy : null;
    if (d.links?.length) child("batch", t("batch"), { text: d.links.join("\n"), proxy: browserRoute });
    else if (d.browser || d.clipboard)
      child("add", t("fileInfo"), {
        text: d.url,
        proxy: browserRoute,
        directFile: true,
        browser: d.browser,
        clipboard: d.clipboard,
      });
    else openAdd(d.url, d.proxy);
  }
}
document.addEventListener("click", (e) => {
  if (e.target.closest("[data-do=dismiss]")) $("prompt").close();
});
window.addEventListener("error", (e) => notice(e.message));
app.addEventListener("message", (e) => {
  if (e.data.standby) { clearInterval(retryInit); return; }
  if (e.data.networkTest) {
    if (page === "network") networkTestResult(e.data.networkTest, e.data.result);
    return;
  }
  if (e.data.trayCommand) {
    command(e.data.trayCommand);
    return;
  }
  if (e.data.quotaWarning) {
    notice(tr("90% of your download limit has been used.", "۹۰ درصد از سقف دانلود مصرف شد."));
    return;
  }
  if (e.data.dropped) {
    if (page === "batch") setLinks(e.data.dropped, true);
    return;
  }
  if (!e.data.library && !e.data.previews) return;
  if (e.data.previews) {
    for (const result of e.data.previews)
      if (result.icon) applyIcon(result);
      else applyPreview(result);
    return;
  }
  const { library, reply, drafts } = e.data;
  lib = library;
  params = e.data.params;
  if (Object.hasOwn(e.data, "dictionary")) dictionary = e.data.dictionary || {};
  if (language !== lib.settings.lang || !dateFormat) {
    language = lib.settings.lang;
    dateFormat = new Intl.DateTimeFormat(language, { dateStyle: "medium", timeStyle: "short" });
  }
  fa = language === "fa";
  document.documentElement.lang = lib.settings.lang;
  document.documentElement.classList.toggle(
    "light",
    !lib.settings.dark ||
      params.kind.startsWith("opt") ||
      [
        "category",
        "properties",
        "settings",
        "schedule",
        "columns",
        "customTools",
        "limiter",
        "pattern",
        "export",
        "drop",
      ].includes(params.kind),
  );
  if (reply?.error) notice(reply.error);
  if (params.kind === "main") mainMessage(reply, drafts);
  else formMessage(reply);
  if (!started) {
    started = true;
    clearInterval(retryInit);
    send("painted");
  }
});
const retryInit = setInterval(() => {
  if (!started) send("init");
}, 700);
send("init");
