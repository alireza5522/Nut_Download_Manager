"use strict";
const typeDefaults = {
  archive: "zip 7z rar gz xz bz2 tar iso zst tgz",
  document: "doc pdf ppt pps docx pptx odt txt rtf epub xlsx csv xls md",
  music: "mp3 aac flac m4a ogg opus wav wma",
  video: "mp4 avi webm mkv mov wmv m4v ts flv",
  program: "exe msi msix apk dmg deb rpm",
  image: "png jpg jpeg bmp gif webp avif svg heic",
};
const rules = () => lib.settings.display.rules || {};
function categoryOf(name, url = "") {
  const ext = name.split(".").at(-1).toLowerCase();
  let host = "";
  try {
    host = new URL(url).hostname.toLowerCase();
  } catch {}
  const custom = Object.entries(rules()).sort(
    (a, b) => Number(b[1].restricted) - Number(a[1].restricted) || b[1].edited - a[1].edited,
  );
  for (const [k, v] of [
    ...custom,
    ...Object.keys(typeDefaults)
      .filter((k) => !rules()[k])
      .map((k) => [k, { types: typeDefaults[k] }]),
  ]) {
    const types = v.types.split(/\s+/).filter(Boolean);
    if (!types.includes(ext) && !(v.restricted && !types.length)) continue;
    if (
      !v.restricted ||
      v.sites.split(/\s+/).some(
        (s) =>
          s &&
          new RegExp(
            "^" +
              s
                .split("*")
                .map((piece) => piece.replace(/[.*+?^\x24{}()|[\]\\]/g, "\\$&"))
                .join(".*") +
              "$",
            "i",
          ).test(host),
      )
    )
      return k;
  }
  return "other";
}
function editCategory(key = "") {
  child(
    "category",
    key
      ? tr("Editing category properties", "ویرایش ویژگی‌های دسته")
      : tr("Adding a category to NDM categories list", "افزودن دسته به فهرست NDM"),
    { category: key, source: page },
  );
}
function categoryForm() {
  page = "category";
  const key = params.category,
    rule = rules()[key] || {};
  root.innerHTML = `<form id="categoryEditor">
 <div><label>${tr("Category name", "نام دسته")}${input("catName", key ? labelCategory(key) : "", "dir=auto maxlength=40 required")}</label>
 <label>${tr("Automatically put in this category the following file types:", "پسوندهایی که خودکار در این دسته قرار می‌گیرند")}${input("catTypes", rule.types ?? typeDefaults[key] ?? "", "dir=ltr")}</label>
 <div>${tr("Note: type file extensions separated by space (e.g. avi mpg mpeg)", "پسوندها را با فاصله جدا کنید، مانند avi mpg mpeg")}</div></div>
 <div class="catButtons"><button class="default">${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div>
 <section><hr>${tick("siteOnly", tr("Automatically put in this category the files from the following sites only:", "فقط فایل‌های سایت‌های زیر را در این دسته قرار بده"), rule.restricted)}
 ${input("catSites", rule.sites, "dir=ltr required")}<span>${tr("Separate sites by spaces. You may use asterisk as a wildcard pattern", "دامنه‌ها را با فاصله جدا کنید. برای الگو از ستاره استفاده کنید.")}</span>
 <hr><label class="catFolder">${tr("Save future downloads of this category to the following folder:", "دانلودهای بعدی این دسته در این پوشه ذخیره شوند")}${input("folder", categoryFolder(key), "dir=ltr required")}</label>
 <div class="line">${tick("rememberPath", tr("Remember last save path", "آخرین مسیر ذخیره را به خاطر بسپار"), !!rule.remember)}${btn("browse", t("browse") + "...")}</div></section></form>`;
  $("siteOnly").onchange = () => {
    $("catSites").disabled = !checked("siteOnly");
  };
  $("siteOnly").onchange();
  $("catName").focus();
  $("catName").select();
  $("categoryEditor").onsubmit = (e) => {
    e.preventDefault();
    const name = val("catName"),
      id = key || "@" + name;
    if (
      !name ||
      name.includes(":") ||
      categories().some(([k, n]) => k !== key && (k === id || n.toLowerCase() === name.toLowerCase()))
    )
      return notice(tr("Choose a unique category name.", "نام غیرتکراری وارد کنید."));
    const types = val("catTypes")
      .toLowerCase()
      .split(/[\s,;]+/)
      .map((x) => x.replace(/^\*?\./, ""))
      .join(" ");
    const sites = val("catSites")
      .toLowerCase()
      .split(/\s+/)
      .map((x) => x.replace(/^https?:\/\//, "").split("/")[0])
      .join(" ");
    if (checked("siteOnly") && !sites.trim()) return notice(t("invalid"));
    send("categorySave", {
      id,
      folder: val("folder"),
      rule: {
        name: key && !rule.name && name === labelCategory(key) ? "" : name,
        types,
        sites,
        restricted: checked("siteOnly"),
        remember: checked("rememberPath"),
        edited: Date.now(),
      },
    });
  };
}
function queueNamePrompt(ok) {
  const next = lib.queues.length + 1;
  promptBox(
    tr("Enter queue name", "نام صف"),
    `<p dir="auto">${tr("Enter a name for the new queue that will be displayed in the list of queues", "نامی را وارد کنید که در فهرست صف‌ها نمایش داده شود.")}</p>${input("qname", tr("Queue #", "صف شمارهٔ ") + next, "required maxlength=80 dir=auto class=full")}`,
    () => {
      if (val("qname")) ok(val("qname"));
    },
  );
  $("qname").select();
}
function reorderColumn(e) {
  const source = e.target.closest("[data-sort]");
  if (!source || e.target.dataset.col || e.button !== 0) return;
  const head = $("head"),
    grid = $("grid"),
    origin = e.clientX;
  let active = false,
    over;
  const clean = () => {
    head.classList.remove("dragging");
    for (const b of head.children) b.classList.remove("origin", "insert");
    head.onpointermove = head.onpointerup = head.onpointercancel = null;
  };
  if (e.isTrusted) source.setPointerCapture(e.pointerId);
  head.onpointermove = (ev) => {
    if (!active && Math.abs(ev.clientX - origin) < 5) return;
    if (!active) {
      if (ev.isTrusted) head.setPointerCapture(ev.pointerId);
      active = true;
      head.classList.add("dragging");
      source.classList.add("origin");
    }
    const r = grid.getBoundingClientRect();
    if (ev.clientX > r.right - 22) grid.scrollLeft += 22;
    if (ev.clientX < r.left + 22) grid.scrollLeft -= 22;
    over?.classList.remove("insert");
    over =
      [...head.querySelectorAll("button")].find((b) => ev.clientX < b.getBoundingClientRect().right) ||
      head.lastElementChild.previousElementSibling;
    over.classList.add("insert");
  };
  head.onpointercancel = clean;
  head.onpointerup = () => {
    clean();
    if (!active || !over || over === source) return;
    const order = orderedHeads().map(([k]) => k),
      i = order.indexOf(source.dataset.sort),
      j = order.indexOf(over.dataset.sort);
    if (i >= 0 && j >= 0) {
      order.splice(j, 0, ...order.splice(i, 1));
      display({ order, hidden: [...hiddenColumns()] });
    }
  };
}
function propertiesForm() {
  page = "properties";
  const j = job(params.id);
  if (!j) return closeForm();
  const path = joinFile(j.folder, j.name),
    ext = j.name.split(".").at(-1).toUpperCase();
  const locked = ["queued", "running"].includes(j.state),
    done = j.state === "finished";
  const pair = (title, value) => `<label>${esc(title)}</label><div class="ell" dir="auto">${value}</div>`;
  root.innerHTML = `<form id="propertiesForm">
 <div class="propHeading">${fileIcon(j.name, 32)}<bdi class="ell" title="${esc(j.name)}">${esc(j.name)}</bdi></div><hr>
 <div class="propGrid">${pair(tr("Type", "نوع"), '<span id="propType">' + esc(ext) + "</span>")}
 ${pair(t("state"), esc(j.total ? percent(j).toFixed(2) + "% " + t("complete") : t(j.state)))}
 ${pair(t("total"), j.total == null ? "—" : esc(bytes(j.total) + "  (" + j.total + " Bytes)"))}
 <label>${t("folder")}</label><div class="line">${input("propPath", path, "required dir=ltr class=wide " + disabled(locked))}${btn("propBrowse", t("browse") + "...", disabled(locked))}</div>
 <label>${t("address")}</label>${input("propURL", j.url, "type=url required dir=ltr " + disabled(locked))}
 <label>${t("description")}</label>${input("propDesc", j.description, "dir=auto maxlength=500")}</div>
 <hr>${tr("The web page from which this file was obtained:", "صفحهٔ مبدأ فایل")}<p class="ell" dir=ltr>${esc(j.parent || tr("Unknown", "نامشخص"))}</p>
 <hr><div class="propGrid authGrid"><label>${t("referer")}</label>${input("propRef", j.referer, "dir=ltr " + disabled(locked))}
 <label>${t("login")}</label>${input("propLogin", "", "autocomplete=off " + disabled(locked))}
 <label>${t("password")}</label>${input("propPass", "", "type=password autocomplete=new-password " + disabled(locked))}</div>
 <hr>${t("tried")} &nbsp; ${esc(fmtDate(j.tried) || "—")}<p>${tr("Result", "نتیجه")}<br><span class="ell">${esc(j.error || t(j.state))}</span></p>
 <div class="controls">${btn("openFile", tr("Open", "باز کردن"), disabled(!done))}<button class="default">${tr("OK", "تأیید")}</button></div></form>`;
  root.querySelector("[data-do=propBrowse]").onclick = () => send("savePath", { path: val("propPath") });
  root.querySelector("[data-do=openFile]").onclick = () => send("openFile", { id: j.id });
  send("typeName", { id: j.id });
  const field = $(params.focus === "url" ? "propURL" : "propPath");
  field.focus();
  field.select();
  $("propertiesForm").onsubmit = (e) => {
    e.preventDefault();
    const next = val("propURL");
    const save = () =>
      send("updateFile", {
        id: j.id,
        path: val("propPath"),
        url: next,
        description: val("propDesc"),
        referer: val("propRef"),
        login: val("propLogin"),
        password: $("propPass").value,
      });
    if (j.done && !done && j.url !== next)
      ask(
        t("address"),
        tr(
          "Changing the URL restarts this partial download. Continue?",
          "با تغییر نشانی، بخش‌های نیمه‌کاره از ابتدا دریافت می‌شوند. ادامه می‌دهید؟",
        ),
        save,
      );
    else save();
  };
}
