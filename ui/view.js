"use strict";
const toolColors = {
  add: "#97cecb",
  resume: "#8cb6d4",
  pause: "#d2939c",
  pauseAll: "#bd8aa9",
  remove: "#ce818b",
  clear: "#c182aa",
  settings: "#9387cf",
  schedule: "#c3938f",
  start: "#87bdc0",
  stop: "#ac8ab9",
  network: "#54a9ca",
  tell: "#98a8d7",
  grab: "#bc87c7",
};
const standardTools = Object.keys(toolColors).filter((k) => k !== "grab");
paths.network = "M2 3h7v5H2zM15 3h7v5h-7zM5.5 8v3l6.5 3 6.5-3V8M12 14v8m-4-4 4 4 4-4";
paths.grab = "M15 13a7 7 0 1 0-5 4 M2 10h14 M9 3c-4 3-4 11 0 14M9 3c3 2 4 6 3 9 M17 12v9m-4-4 4 4 4-4";
const toolLabel = (k) =>
  k === "separator" ? tr("Separator", "جداکننده") : k === "grab" ? tr("Grabber", "دریافت لینک") : t(k);
const toolbarItems = () => {
  const { toolbar, networkToolbar } = lib.settings.display;
  const items = (toolbar || standardTools).filter(
    (k) => Object.hasOwn(toolColors, k) || k === "separator",
  );
  if (toolbar && (!networkToolbar || items.includes("network")) && !lib.settings.display.networkPositioned) {
    if (items.includes("network")) items.splice(items.indexOf("network"), 1);
    items.splice(items.includes("tell") ? items.indexOf("tell") : items.length, 0, "network");
  }
  return items;
};
function toolMarkup(k, i) {
  if (k === "separator") return '<span class="toolSeparator" role="separator"></span>';
  const prefs = lib.settings.display;
  const palette = prefs.themes?.[prefs.theme]?.colors;
  const color = palette?.[i % palette.length] || toolColors[k];
  const text = toolLabel(k);
  const arrow = ["start", "stop"].includes(k)
    ? `<button data-sub="${k}Menu" class="arrow" title="${t("queues")}"></button>`
    : "";
  return `<button class="tool" data-do="${k}" title="${text}" style="--tint:${esc(color)}">${icon(k, 35, esc(color))}<span class="ell">${text}</span></button>${arrow}`;
}
function themeResults(themes) {
  const title = tr("Look for new toolbars", "جستجوی نوار ابزار جدید");
  const msg = themes.length
    ? tr("Available toolbar colors", "رنگ‌های موجود نوار ابزار")
    : tr(
        "No additional toolbars found. Place a JSON palette in the Toolbars folder and search again.",
        "نوار ابزار جدیدی پیدا نشد. پروندهٔ JSON رنگ‌ها را در پوشهٔ Toolbars بگذارید و دوباره جستجو کنید.",
      );
  promptBox(
    title,
    `<p dir="auto">${msg}</p>${
      themes.length
        ? select(
            "palette",
            themes.map((x, i) => [i, x.name]),
            0,
            "class=full",
          )
        : ""
    }<p><button id="openThemes" type="button">${tr("Open Toolbars folder", "باز کردن پوشهٔ نوار ابزار")}</button></p>`,
    themes.length ? () => display({ themes, theme: val("palette"), noTools: false }) : null,
  );
  $("openThemes").onclick = () => send("toolsFolder");
}
function limiterForm() {
  page = "limiter";
  const { kib, startup } = lib.settings.limiter;
  root.innerHTML = `<form id="limiterForm">
 <div class="line"><label for="maxSpeed">${tr("Maximum download speed for one file", "حداکثر سرعت دانلود برای هر فایل")}</label>${input("maxSpeed", kib, "type=number required min=1 max=1000000 step=1")} <span>KBytes/sec</span></div>
 <p dir="auto">${tr("Note: Some servers close the connection at very low speeds. Use Speed Limiter with care on servers that do not support resuming downloads.", "توجه کنید که بعضی سرورها در سرعت خیلی پایین اتصال را قطع می‌کنند. اگر سرور از ادامهٔ دانلود پشتیبانی نمی‌کند، سرعت را با احتیاط محدود کنید.")}</p>
 ${tick("limitStartup", tr("Always turn on Speed Limiter on NDM startup", "محدودکنندهٔ سرعت هنگام اجرای NDM روشن شود"), startup)}
 <div class="controls"><button type="submit" class="default">${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div></form>`;
  $("limiterForm").onsubmit = (e) => {
    e.preventDefault();
    savePending = true;
    saveSettings({
      limiter: { ...lib.settings.limiter, kib: +val("maxSpeed"), startup: checked("limitStartup") },
    });
  };
  $("maxSpeed").select();
}
function toolbarForm() {
  page = "customTools";
  let current = toolbarItems(),
    available = [],
    left = 0,
    right = -1;
  root.innerHTML = `<div class="toolEditor">
 <section><label>${tr("Available toolbar buttons:", "دکمه‌های موجود")}</label><div class="toolList" id="availableTools"></div></section>
 <div class="transferButtons"><button id="insertTool">${tr("Add ->", "افزودن ←")}</button><button id="removeTool">${tr("<- Remove", "حذف →")}</button></div>
 <section><label>${tr("Current toolbar buttons:", "دکمه‌های فعلی")}</label><div class="toolList" id="currentTools"></div></section>
 <div class="toolActions">${btn("close", t("close"), 'class="default"')}<button id="resetTools">${tr("Reset", "بازنشانی")}</button><button id="toolUp">${tr("Move Up", "انتقال به بالا")}</button><button id="toolDown">${tr("Move Down", "انتقال به پایین")}</button></div></div>`;
  const highlight = () => {
    for (const [id, index] of [
      ["availableTools", left],
      ["currentTools", right],
    ]) {
      const rows = $(id).children;
      for (let i = 0; i < rows.length; i++) rows[i].classList.toggle("picked", i === index);
      rows[index]?.scrollIntoView({ block: "nearest" });
    }
    $("insertTool").disabled = left < 0 || current.length >= 30;
    $("removeTool").disabled = right < 0;
    $("toolUp").disabled = right <= 0;
    $("toolDown").disabled = right < 0 || right === current.length - 1;
  };
  const draw = (save = true) => {
    available = ["separator", ...Object.keys(toolColors).filter((k) => !current.includes(k))];
    left = Math.min(available.length - 1, left);
    right = Math.min(current.length - 1, right);
    for (const [id, keys] of [
      ["availableTools", available],
      ["currentTools", current],
    ]) {
      $(id).innerHTML = keys
        .map(
          (k, i) =>
            `<button type="button" data-index="${i}">${k === "separator" ? "<span></span>" : icon(k, 36, toolColors[k])}${toolLabel(k)}</button>`,
        )
        .join("");
      $(id).onclick = (e) => {
        const b = e.target.closest("button");
        if (!b) return;
        if (id === "availableTools") left = +b.dataset.index;
        else right = +b.dataset.index;
        highlight();
      };
      $(id).ondblclick = (e) => {
        if (e.target.closest("button")) $(id === "availableTools" ? "insertTool" : "removeTool").click();
      };
    }
    highlight();
    if (save) display({ toolbar: current, networkToolbar: true, networkPositioned: true, noTools: false });
  };
  $("insertTool").onclick = () => {
    if (right < 0) right = current.length;
    current.splice(right, 0, available[left]);
    draw();
  };
  $("removeTool").onclick = () => {
    const [key] = current.splice(right, 1);
    draw();
    left = available.indexOf(key);
    highlight();
  };
  $("resetTools").onclick = () => {
    current = [...standardTools];
    right = -1;
    left = 0;
    draw();
  };
  for (const [id, step] of [
    ["toolUp", -1],
    ["toolDown", 1],
  ])
    $(id).onclick = () => {
      const [item] = current.splice(right, 1);
      right += step;
      current.splice(right, 0, item);
      draw();
    };
  draw(false);
}
const defaultHidden = ["added", "folder", "url", "referer", "parent"];
function orderedHeads() {
  const map = new Map(heads);
  const keys = new Set([...(lib.settings.display.order || []), ...map.keys()]);
  return Array.from(keys)
    .filter((k) => map.has(k))
    .map((k) => [k, map.get(k)]);
}
function hiddenColumns() {
  const d = lib.settings.display;
  return new Set(d.hidden ? [...d.hidden, ...(!d.order ? ["referer", "parent"] : [])] : defaultHidden);
}
function columnsForm() {
  page = "columns";
  let list = orderedHeads(),
    hidden = hiddenColumns(),
    widths = { ...lib.settings.display.widths },
    at = 0;
  root.innerHTML = `<form id="columnsForm"><p dir="auto">${tr("Check the columns that you would like to see in this list. Use the Move Up and Move Down buttons to reorder the columns however you like.", "ستون‌های قابل نمایش را تیک بزنید و با دکمه‌های بالا و پایین جای آن‌ها را تغییر دهید.")}</p>
 <div class="columnBody"><div id="columnList"></div><div class="columnActions">
 ${[
   ["colUp", tr("Move Up", "انتقال به بالا")],
   ["colDown", tr("Move Down", "انتقال به پایین")],
   ["colShow", tr("Show", "نمایش")],
   ["colHide", tr("Hide", "پنهان")],
   ["colReset", tr("Reset", "بازنشانی")],
 ]
   .map(([k, v]) => `<button type="button" id="${k}">${v}</button>`)
   .join("")}</div></div>
 <div class="line">${tr("The selected column should be", "عرض ستون انتخابی")} ${input("colWidth", "", "type=number min=24 max=1100 required")} ${tr("pixels wide", "پیکسل")}</div>
 <div class="controls"><button class="default" type="submit">${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div></form>`;
  const selectColumn = (index) => {
    at = index;
    const [key, w] = list[at];
    const rows = $("columnList").children;
    for (let i = 0; i < rows.length; i++) {
      rows[i].classList.toggle("picked", i === at);
      rows[i].querySelector("input").checked = !hidden.has(list[i][0]);
    }
    rows[at].scrollIntoView({ block: "nearest" });
    $("colWidth").value = widths[key] || w;
    $("colUp").disabled = !at;
    $("colDown").disabled = at === list.length - 1;
    $("colShow").disabled = !hidden.has(key);
    $("colHide").disabled = hidden.has(key) || hidden.size >= list.length - 1;
  };
  const toggle = (index, on) => {
    const key = list[index][0];
    if (on) hidden.delete(key);
    else if (hidden.size < list.length - 1) hidden.add(key);
    selectColumn(index);
  };
  function draw() {
    $("columnList").innerHTML = list
      .map(
        ([k], i) =>
          `<div data-index="${i}"><input type="checkbox" aria-label="${t(k)}"><span>${k === "queueCol" ? t("queue") : t(k)}</span></div>`,
      )
      .join("");
    selectColumn(at);
  }
  $("columnList").onclick = (e) => {
    const row = e.target.closest("[data-index]");
    if (!row) return;
    const idx = +row.dataset.index;
    if (e.target.matches("input")) toggle(idx, e.target.checked);
    else selectColumn(idx);
  };
  $("colWidth").oninput = () => {
    if ($("colWidth").checkValidity()) widths[list[at][0]] = +val("colWidth");
  };
  $("colShow").onclick = () => toggle(at, true);
  $("colHide").onclick = () => toggle(at, false);
  $("colReset").onclick = () => {
    at = 0;
    list = [...heads];
    hidden = new Set(defaultHidden);
    widths = {};
    draw();
  };
  for (const [id, step] of [
    ["colUp", -1],
    ["colDown", 1],
  ])
    $(id).onclick = () => {
      const [item] = list.splice(at, 1);
      at += step;
      list.splice(at, 0, item);
      draw();
    };
  $("columnsForm").onsubmit = (e) => {
    e.preventDefault();
    savePending = true;
    display({ order: list.map(([key]) => key), hidden: [...hidden], widths });
  };
  draw();
}
