"use strict";
let version = 0,
  items = [],
  picked = -1,
  categoryChanged = false;
const categoryFolder = (k) => lib.settings.display.paths?.[k] || lib.settings.folder;
const joinFile = (folder, name) => folder.replace(/[\\/]+$/, "") + (windowsHost ? "\\" : "/") + name;
const leaf = (path) => path.split(/[\\/]/).at(-1);
const parentDir = (path) => path.slice(0, path.length - leaf(path).length);
const safeGuess = (url) =>
  guess(url).replace(/[<>:"/\\|?*\x00-\x1f\u202a-\u202e\u2066-\u2069]/g, "_") || "download.bin";
function source(url) {
  const name = safeGuess(url);
  return { url, name, category: categoryOf(name, url), checked: false, hidden: false };
}
function requestPreview(start = 0) {
  send("preview", {
    items: items.slice(start).map(({ url }, index) => ({ url, index: index + start })),
    append: start > 0,
    early: page === "file" && lib.settings.display.options?.early === true,
    version: start ? version : ++version,
    proxy: entry.proxy,
    network: entry.network,
    login: entry.login,
    password: entry.password,
  });
}
function applyPreview(data) {
  if (data.version !== version) return;
  const item = items[data.index];
  if (!item) return;
  if (data.name) data.category = categoryOf(data.name, item.url);
  if (item.manual) {
    data.name = item.name;
    data.category = item.category;
  }
  if (sequence) {
    item.original = data.name;
    if (val("mask") && !item.manual) {
      data.name = val("mask").replaceAll("*", sequence.list[data.index].value);
      data.category = categoryOf(data.name, item.url);
    }
    if (!item.touched) item.checked = [200, 206].includes(data.status);
  }
  Object.assign(item, data);
  if (page === "batch") {
    paintBatchRow(data.index);
    batchControls();
    if (checked("noHTML")) filterBatch();
  } else if (page === "file") {
    $("size").textContent = bytes(item.size) || tr("Unknown", "نامشخص");
    if (!manualName) {
      if (!categoryChanged) {
        $("category").value = item.category;
        changeCategory();
      }
      setPath(joinFile(categoryFolder(val("category")), item.name));
    }
  }
}
function advanced() {
  const routes = [
    ["default", routeName(lib.settings.proxy)],
    ["direct", routeName({ mode: "direct" })],
  ];
  if (params.proxy) routes.unshift(["browser", tr("Browser", "مرورگر") + " · " + routeName(params.proxy)]);
  promptBox(
    t("settings"),
    `<div class="line">${t("queue")} ${select("queue", qitems(), entry.queue, "class=wide")}</div><div class="line">${t("proxy")} ${select("route", routes, entry.route, "class=wide")}</div>
     <div class="line"><button type="button" id="netDraft">Multi-Network…</button></div>`,
    () => {
      entry.queue = val("queue");
      if (entry.route !== val("route")) {
        entry.route = val("route");
        entry.proxy =
          entry.route === "browser"
            ? params.proxy
            : entry.route === "direct"
              ? { mode: "direct", address: "" }
              : null;
        requestPreview();
      }
    },
  );
  $("netDraft").onclick = () => {
    const proxy = val("route") === "browser" ? params.proxy : val("route") === "direct" ? { mode: "direct", address: "" } : null;
    child("network", "Multi-Network", { draft: true, network: entry.network, proxy, url: items[0]?.url });
  };
}
function commit(destinations, later, queueConfirmed = false, choice = "") {
  const prefs = lib.settings.display.options || {};
  if (savePending || !destinations.length) return;
  if (!queueConfirmed && later && (page === "file" ? prefs.laterQueue : prefs.batchQueue)) {
    promptBox(t("queue"), select("laterQueueChoice", qitems(), entry.queue, "class=full"), () => {
      entry.queue = val("laterQueueChoice");
      commit(destinations, later, true);
    });
    return;
  }
  const current = destinations[0];
  const existing = page === "file" && lib.jobs.findLast((j) => j.url === current.url);
  if (existing) {
    const action = choice || prefs.duplicate || "ask";
    if (action === "ask") {
      promptBox(
        tr("Duplicate download link", "لینک تکراری"),
        `<p dir="auto">${esc(existing.name)}</p>${select("duplicateAction", [["number", tr("Add with a numbered file name", "افزودن با نام شماره‌گذاری‌شده")], ["resume", existing.state === "finished" ? tr("Show completed file", "نمایش فایل کامل") : t("resume")], ...(existing.state === "finished" ? [["replace", tr("Replace the existing file", "جایگزینی فایل موجود")]] : [])], "number", "class=full")}`,
        () => commit(destinations, later, true, val("duplicateAction")),
      );
      return;
    }
    if (action === "resume") {
      if (existing.state === "finished") {
        ask(
          t("complete"),
          tr("Show the completed file in its folder?", "فایل دانلودشده در پوشه نمایش داده شود؟"),
          () => {
            send("reveal", { id: existing.id });
            closeForm();
          },
        );
        return;
      }
      if (existing.state !== "running") send("resume", { ids: [existing.id] });
      if (lib.settings.progress) showDownload(existing, true);
      closeForm();
      return;
    }
    if (action === "replace" && existing.state === "finished") {
      if (!choice) {
        ask(
          t("again"),
          tr("Replace this file after download?", "پس از دانلود این فایل جایگزین شود؟") +
            "\n" +
            joinFile(existing.folder, existing.name),
          () => commit(destinations, later, true, "replace"),
        );
        return;
      }
      current.name = existing.name;
      current.folder = existing.folder;
      entry.overwrite = true;
    }
  }
  submitDownload(destinations, later);
}
function submitDownload(destinations, later) {
  if (savePending || !destinations.length) return;
  entry.urls = destinations.map((d) => d.url).join("\n");
  entry.later = later;
  entry.description = page === "file" ? val("desc") : params.grab ? "[Grab] " : "";
  entry.folder = destinations[0].folder;
  entry.remember = page === "file" && checked("remember");
  savePending = true;
  send("add", { ...entry, destinations, parent: params.parent || "", referers: params.referers || {} });
}
function setPath(path) {
  $("saveAs").value = path;
  $("saveAs").title = path;
  requestAnimationFrame(() => {
    if ($("saveAs") && document.activeElement !== $("saveAs"))
      $("saveAs").scrollLeft = $("saveAs").scrollWidth;
  });
  $("folder").value = parentDir(path);
  $("largeIcon").innerHTML = fileIcon(leaf(path), 32);
}
function changeCategory() {
  const cat = val("category");
  $("remember").checked = rules()[cat]?.remember ?? true;
  $("remember").nextElementSibling.textContent = tr(
    `Remember this path for "${labelCategory(cat)}" category`,
    `این مسیر برای دستهٔ «${labelCategory(cat)}» ذخیره شود`,
  );
  setPath(joinFile(categoryFolder(cat), leaf(val("saveAs"))));
}
function fileForm(multi) {
  entry.queue = params.queue || "main";
  entry.route = params.proxy ? "browser" : "default";
  entry.proxy = params.proxy || null;
  if (multi) return batchForm();
  page = "file";
  const item = source(entry.urls);
  items = [item];
  const saved = Array.from(
    new Set([
      lib.settings.folder,
      ...Object.values(lib.settings.display.paths || {}),
      ...lib.jobs.slice(-10).map((j) => j.folder),
    ]),
  );
  root.innerHTML = `<form id="fileForm" class="fileInfo">
 <label for="urls">URL</label>${input("urls", item.url, "readonly dir=ltr")}
 <label for="category">${tr("Category", "دسته‌بندی")}</label>
 <div class="pickCategory">${select("category", categories(), item.category)}${btn("newCategory", "+", "id=newCategory")}</div>
 <label for="saveAs">${tr("Save As", "ذخیره با نام")}</label>
 <div class="pickFile">${input("saveAs", item.name, "class=wide dir=ltr list=recent required spellcheck=false autocomplete=off")}<datalist id="recent">${saved.map((dir) => `<option value="${esc(joinFile(dir, item.name))}"></option>`).join("")}</datalist>${btn("chooseFile", "…", "id=chooseFile")}</div>
 <fieldset><legend>${tick("remember", "", true)}</legend>${input("folder", "", "dir=ltr required spellcheck=false class=full")}</fieldset>
 <label for="desc">${t("description")}</label>${input("desc", "", "dir=auto maxlength=500")}
 <div class="filePreview"><div id="largeIcon"></div><div id="size">…</div></div>
 <div class="extra">${btn("advanced", t("settings"))}</div><div class="infoButtons">
 <button value="later" type="submit">${t("later")}</button><button type="submit" class="default" value="now">${t("now")}</button>${btn("close", t("cancel"))}</div></form>`;
  changeCategory();
  $("category").onchange = () => {
    categoryChanged = true;
    changeCategory();
  };
  $("newCategory").onclick = () => editCategory();
  $("chooseFile").onclick = () => send("savePath", { path: val("saveAs") });
  $("saveAs").oninput = () => {
    manualName = true;
    $("folder").value = parentDir(val("saveAs")) || categoryFolder(val("category"));
  };
  $("saveAs").onchange = () => {
    $("largeIcon").innerHTML = fileIcon(leaf(val("saveAs")), 32);
  };
  $("folder").oninput = () => {
    manualName = true;
    $("saveAs").value = joinFile(val("folder"), leaf(val("saveAs")));
  };
  $("saveAs").onblur = () => {
    $("saveAs").title = val("saveAs");
    $("saveAs").scrollLeft = $("saveAs").scrollWidth;
  };
  $("fileForm").onkeydown = (e) => {
    if (e.key === "Enter" && !e.target.matches("button,select")) {
      e.preventDefault();
      $("fileForm").querySelector(".default").click();
    }
  };
  $("fileForm").onsubmit = (e) => {
    e.preventDefault();
    const name = leaf(val("saveAs"));
    if (!name || /[<>:"|?*]/.test(name))
      return notice(tr("Enter a valid file name", "نام فایل معتبر وارد کنید"));
    commit(
      [
        {
          url: item.url,
          folder: val("folder"),
          size: item.size,
          name: manualName || item.version ? name : "",
          category: val("category"),
        },
      ],
      e.submitter?.value === "later",
    );
  };
  $("fileForm").querySelector(".default").focus();
  requestPreview();
  const options = lib.settings.display.options;
  if (options?.showStart === false)
    $("fileForm").requestSubmit(
      $("fileForm").querySelector(options.onlyQueue ? "[value=later]" : ".default"),
    );
}

function batchForm() {
  page = "batch";
  const radio = (id, text, on = false) =>
    `<label class="check"><input type="radio" name="saveMode" id="${id}" ${on ? "checked" : ""}><bdi>${text}</bdi></label>`;
  root.innerHTML = `<form id="batchForm">
 <div class="batchHeader"><div>${tr("Please check the links you want to add to the download list of Nut, and click OK.", "لینک‌های موردنظر را انتخاب کنید و تأیید را بزنید.")}<br>${tr("You may wait until Nut checks and fills all file types.", "می‌توانید صبر کنید تا نوع و حجم فایل‌ها بررسی شود.")}</div>
 ${btn("links", tr("Links…", "لینک‌ها…"))}${btn("advanced", t("settings"))}</div>
 <div id="batchGrid"><div id="batchSheet"><div class="gridrow" id="batchHead">${[t("name"), tr("File Type", "نوع فایل"), tr("Size", "حجم"), tr("Download from", "دانلود از")].map((x) => `<div>${x}</div>`).join("")}</div><div id="batchRows"></div><div class="gridrow" id="filler"><div></div><div></div><div></div><div></div></div></div></div>
 <div class="batchBottom"><fieldset id="destination"><legend>${tr("Save To", "ذخیره در")}</legend>
 ${radio("each", tr("Every file to the directory according to the category of the file", "هر فایل در پوشهٔ دسته‌بندی خودش"), true)}
 ${radio("one", tr("All files to one category", "همهٔ فایل‌ها در یک دسته"))}
 ${select("category", categories(), "other", "disabled")}
 ${radio("single", tr("All files to one directory", "همهٔ فایل‌ها در یک پوشه"))}
 <div class="pickFile">${input("folder", lib.settings.folder, "dir=ltr class=wide disabled required")}${btn("browse", tr("Browse...", "انتخاب…"), "disabled")}</div></fieldset>
 <div class="batchActions"><div>${btn("checkAll", tr("Check All", "انتخاب همه"))}${btn("uncheck", tr("Uncheck All", "لغو انتخاب همه"))}${btn("editBatch", tr("Edit...", "ویرایش…"), "disabled")}</div>
 ${tick("noHTML", tr("Hide HTML files", "پنهان کردن فایل‌های HTML"))}
 ${tick("unique", tr("Hide repeated files", "پنهان کردن موارد تکراری"), true)}
 <div class="batchOk"><button class="default" type="submit" disabled>${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div></div></div>
 </form>`;
  if (sequence) {
    $("destination").querySelector("legend").textContent = tr(
      "Save to directory/category",
      "ذخیره در پوشه یا دسته",
    );
    root.querySelector(".batchHeader [data-do=links]").hidden = true;
    const actions = root.querySelector(".batchActions");
    actions.firstElementChild.hidden = true;
    for (const id of ["noHTML", "unique"]) $(id).parentElement.hidden = true;
    const label = document.createElement("label");
    label.className = "maskLabel";
    label.textContent = tr(
      "Replace file names using asterisk wildcard for the file name pattern.",
      "برای جایگزینی نام فایل‌ها در الگوی نام، از * استفاده کنید.",
    );
    label.insertAdjacentHTML(
      "beforeend",
      input("mask", sequence.mask, "class=full dir=ltr spellcheck=false"),
    );
    actions.prepend(label);
    $("mask").oninput = updateMask;
  }
  $("destination").onchange = () => {
    $("category").disabled = !checked("one");
    $("folder").disabled = root.querySelector("[data-do=browse]").disabled = !checked("single");
  };
  $("batchRows").onclick = (e) => {
    const row = e.target.closest("[data-index]");
    if (!row) return;
    pick(+row.dataset.index);
    if (e.target.matches("input")) {
      items[picked].touched = true;
      items[picked].checked = e.target.checked;
    }
    batchControls();
  };
  $("batchRows").ondblclick = (e) => {
    if (picked >= 0 && !e.target.matches("input")) editBatch();
  };
  $("noHTML").onchange = $("unique").onchange = filterBatch;
  $("batchForm").onsubmit = (e) => {
    e.preventDefault();
    const destinations = items
      .filter((it) => it.checked && !it.hidden)
      .map((it) => {
        const category = checked("one") ? val("category") : it.category;
        return {
          url: it.url,
          category,
          folder: checked("single") ? val("folder") : categoryFolder(category),
          size: it.size,
          name: it.manual || it.version || sequence ? it.name : "",
        };
      });
    if (sequence && val("mask") && (!val("mask").includes("*") || /[<>:"/\\|?]/.test(val("mask"))))
      return notice(tr("Use * in the file name pattern.", "در الگوی نام فایل از * استفاده کنید."));
    commit(destinations, true);
  };
  setLinks(params.text || "");
  if (!items.length) editLinks();
}
function editLinks() {
  promptBox(
    t("links"),
    `<textarea id="rawLinks" required spellcheck="false" dir="ltr" placeholder="https://…">${esc(items.map((it) => it.url).join("\n"))}</textarea>`,
    () => setLinks(val("rawLinks")),
  );
}
function setLinks(raw, append = false) {
  const urls = raw
    .trim()
    .split(/\r?\n/)
    .map((x) => x.trim())
    .filter(Boolean);
  if ((append ? items.length : 0) + urls.length > 500 || urls.some((s) => !/^https?:\/\/\S+$/i.test(s)))
    return notice(t("invalid"));
  const start = append ? items.length : 0;
  if (!append) {
    picked = -1;
    items = [];
    $("batchRows").replaceChildren();
  }
  const added = urls.map(source);
  items.push(...added);
  $("batchRows").insertAdjacentHTML(
    "beforeend",
    added
      .map(
        (it, i) =>
          `<div class="gridrow" data-index="${start + i}"><div><input type="checkbox" aria-label="${start + i + 1}"><span class="mini"></span><span class="ell" dir="auto"></span></div><div></div><div></div><div></div></div>`,
      )
      .join(""),
  );
  added.forEach((it, i) => paintBatchRow(start + i));
  filterBatch();
  requestPreview(start);
  if (append) {
    $("batchRows").lastElementChild?.scrollIntoView({ block: "nearest" });
    if ($("prompt").open && $("rawLinks")) $("rawLinks").value += "\n" + raw;
  }
}
function pick(index) {
  if (picked >= 0) $("batchRows").children[picked].classList.remove("selected");
  picked = index;
  if (index >= 0) $("batchRows").children[index].classList.add("selected");
}
function paintBatchRow(i) {
  const it = items[i],
    cells = $("batchRows").children[i].children;
  cells[0].querySelector("input").checked = it.checked;
  cells[0].querySelector(".mini").innerHTML = fileIcon(it.name);
  cells[0].lastElementChild.textContent = it.name;
  cells[0].title = it.name;
  const ext = it.name.match(/\.([a-z0-9]{1,16})$/i)?.[1];
  cells[1].textContent = ext?.toUpperCase() || it.mime?.split(";")[0] || "";
  if (it.status != null && ![200, 206].includes(it.status))
    cells[1].textContent =
      it.status === 404 || it.status === 410
        ? tr("Not Found", "یافت نشد")
        : it.status
          ? "HTTP " + it.status
          : tr("Unknown", "نامشخص");
  else if (ext && it.mime && !it.mime.startsWith("application/octet-stream"))
    cells[1].textContent += " - " + it.mime.split(";")[0];
  cells[1].title = cells[1].textContent;
  cells[2].textContent = bytes(it.size);
  cells[3].title = cells[3].textContent = it.url;
}
function filterBatch() {
  const seen = new Set(),
    noHTML = checked("noHTML"),
    unique = checked("unique");
  items.forEach((it, i) => {
    const html = /\.html?$/i.test(it.name) || /^text\/html/i.test(it.mime || "");
    it.hidden = (noHTML && html) || (unique && seen.has(it.url));
    seen.add(it.url);
    $("batchRows").children[i].hidden = it.hidden;
    if (it.hidden && picked === i) pick(-1);
  });
  batchControls();
}
function batchControls() {
  root.querySelector("[data-do=editBatch]").disabled = picked < 0;
  root.querySelector(".batchOk button.default").disabled = !items.some((it) => it.checked && !it.hidden);
}
function checkBatch(on) {
  items.forEach((it, i) => {
    if (!it.hidden) it.touched = true;
    if (!it.hidden) it.checked = $("batchRows").children[i].querySelector("input").checked = on;
  });
  batchControls();
}
function editBatch() {
  const i = picked,
    it = items[i];
  if (!it) return;
  promptBox(
    t("fileInfo"),
    `<label>URL${input("editUrl", it.url, "dir=ltr required type=url")}</label><label>${t("name")}${input("editName", it.name, "dir=auto required")}</label>`,
    () => {
      const url = val("editUrl"),
        name = val("editName");
      if (!/^https?:\/\/\S+$/i.test(url) || !name || /[<>:"/\\|?*]/.test(name)) return notice(t("invalid"));
      const changed = it.url !== url;
      if (changed) {
        it.size = null;
        it.mime = null;
      }
      Object.assign(it, { url, name, category: categoryOf(name, url), manual: true });
      paintBatchRow(i);
      filterBatch();
      if (changed) requestPreview();
    },
  );
}
