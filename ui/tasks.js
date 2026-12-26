"use strict";
let sequence = null;
function generate(pattern, from, to, width, letters) {
  if (!/^https?:\/\/[^\s]+$/i.test(pattern) || !pattern.includes("*")) return null;
  const char = /^[a-z]$/i;
  if (letters && (!char.test(from) || !char.test(to))) return null;
  if (!letters && (!/^\d+$/.test(from) || !/^\d+$/.test(to))) return null;
  const a = letters ? from.toUpperCase().charCodeAt(0) : Number(from);
  const b = letters ? to.toUpperCase().charCodeAt(0) : Number(to);
  if (
    !Number.isSafeInteger(a) ||
    !Number.isSafeInteger(b) ||
    Math.abs(b - a) >= 500 ||
    !Number.isInteger(width) ||
    width < 1 ||
    width > 12
  )
    return null;
  return Array.from({ length: Math.abs(b - a) + 1 }, (_, i) => {
    const num = a + (b < a ? -i : i);
    const value = letters
      ? String.fromCharCode(num + (from === from.toLowerCase() ? 32 : 0)).repeat(width)
      : String(num).padStart(width, "0");
    return { value, url: pattern.replaceAll("*", value) };
  });
}
function patternForm() {
  page = "pattern";
  const radio = (id, text, on) =>
    `<label class="check"><input type="radio" name="type" id="${id}" ${on ? "checked" : ""}>${text}</label>`;
  root.innerHTML = `<form id="patternForm"><div class="explain" dir="auto">${tr("Download a sequence of files such as img001.jpg, img002.jpg and img003.jpg. Put an asterisk (*) where the number or letter changes.", "برای ساخت لینک‌های متوالی، در جای عدد یا حرف متغیر آدرس یک ستاره (*) بگذارید.")}<br><bdi dir="ltr">https://example.com/pictures/img*.jpg</bdi></div>
 <div class="line"><label for="pattern">${t("address")}</label>${input("pattern", "", "class=wide dir=ltr required spellcheck=false list=recent")}<datalist id="recent">${lib.jobs
   .slice(-12)
   .reverse()
   .map((j) => `<option value="${esc(j.url)}"></option>`)
   .join("")}</datalist></div>
 <fieldset><legend>${tr("Replace asterisk to", "جایگزینی ستاره با")}</legend>
 <div class="line types">${radio("numbers", tr("Numbers", "اعداد"), true)}${radio("letters", tr("Letters", "حروف"))}</div>
 <div class="series">${tr("From", "از")}${input("first", "0", "type=number min=0 required")} ${tr("To", "تا")}${input("last", "10", "type=number min=0 required")} ${tr("Wildcard size", "تعداد کاراکتر")}${input("digits", "1", "type=number min=1 max=12 required")}</div></fieldset>
 <fieldset><legend>${tick("auth", t("auth"))}</legend><div class="line credentials">${t("login")}${input("login", "", "disabled required autocomplete=off")} ${t("password")}${input("password", "", "type=password disabled autocomplete=off")}</div></fieldset>
 <div class="examples">${[tr("First file", "اولین فایل"), tr("Second file", "دومین فایل"), "...", tr("Last file", "آخرین فایل")].map((s, i) => `<span>${s}</span>${i === 2 ? "<span></span>" : input("sample" + i, "", "readonly dir=ltr")}`).join("")}</div>
 <div class="controls"><button type="submit" class="default">${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div></form>`;
  const preview = () => {
    const list = generate(val("pattern"), val("first"), val("last"), +val("digits"), checked("letters"));
    const star = val("pattern").indexOf("*");
    for (const [id, it] of [
      [0, list?.[0]],
      [1, list?.[1]],
      [3, list?.at(-1)],
    ]) {
      const field = $("sample" + id);
      field.title = field.value = it?.url || "";
      field.scrollLeft = Math.max(0, star * 6 - 260);
    }
    return list;
  };
  $("patternForm").oninput = preview;
  $("numbers").onchange = $("letters").onchange = () => {
    const chars = checked("letters");
    for (const k of ["first", "last"]) $(k).type = chars ? "text" : "number";
    $("first").value = chars ? "a" : "0";
    $("last").value = chars ? "z" : "10";
    preview();
  };
  $("auth").onchange = () => {
    $("login").disabled = $("password").disabled = !checked("auth");
  };
  $("patternForm").onsubmit = (e) => {
    e.preventDefault();
    const list = preview();
    if (!list)
      return notice(
        tr(
          "Use * in the address and a range of up to 500 numbers or letters.",
          "در آدرس * بگذارید و حداکثر ۵۰۰ عدد یا حرف را انتخاب کنید.",
        ),
      );
    if (checked("auth") && !/^https:\/\//i.test(val("pattern")))
      return notice(tr("Authorization requires HTTPS", "ورود فقط با HTTPS امکان‌پذیر است"));
    entry = {
      login: checked("auth") ? val("login") : "",
      password: checked("auth") ? $("password").value : "",
    };
    sequence = {
      list,
      mask: safeGuess(val("pattern").replaceAll("*", "NUTWILDCARD")).replaceAll("NUTWILDCARD", "*"),
    };
    if (!sequence.mask.includes("*")) sequence.mask = "";
    params.text = list.map((it) => it.url).join("\n");
    document.documentElement.classList.toggle("light", !lib.settings.dark);
    send("resize", { w: 930, h: 670, title: tr("Batch download", "دانلود گروهی"), batch: true });
    fileForm(true);
  };
  $("pattern").focus();
}
function updateMask() {
  const mask = val("mask");
  items.forEach((it, i) => {
    if (it.manual) return;
    it.name = mask ? mask.replaceAll("*", sequence.list[i].value) : it.original || safeGuess(it.url);
    it.category = categoryOf(it.name, it.url);
    paintBatchRow(i);
  });
  filterBatch();
}
function exportForm() {
  page = "export";
  const choice = (k, label, available) =>
    `<label class="check"><input type="radio" value="${k}" name="scope" ${disabled(!available)}>${label}</label>`;
  root.innerHTML = `<form id="exportForm"><div>${choice(
    "queue",
    tr("Export download queue", "خروجی صف دانلود"),
    lib.jobs.some((j) => j.queue === params.queue && j.state !== "finished"),
  )}
 ${choice("selected", tr("Export selected files", "خروجی فایل‌های انتخابی"), params.ids.length)}
 ${choice("all", tr("Export all files", "خروجی تمام فایل‌ها"), lib.jobs.length)}</div><div><button type="submit" class="default">${tr("OK", "تأیید")}</button>${btn("close", t("cancel"))}</div></form>`;
  const first = root.querySelector("input:enabled");
  if (first) first.checked = true;
  else root.querySelector(".default").disabled = true;
  $("exportForm").onsubmit = (e) => {
    e.preventDefault();
    send("export", {
      format: params.format,
      scope: root.querySelector("input:checked").value,
      queue: params.queue,
      ids: params.ids,
    });
  };
}
function clipboardError() {
  page = "clipboardError";
  root.innerHTML = `<div class="emptyClipboard"><div>${tr("Cannot find any web address in the clipboard!", "هیچ آدرس وبی در کلیپ‌بورد پیدا نشد!")}</div><div class="controls">${btn("close", tr("OK", "تأیید"), 'class="default"')}</div></div>`;
  root.querySelector("button").focus();
}
function dropTarget() {
  page = "drop";
  root.innerHTML = `<div class="miniTarget"><div id="moveTarget">N…${btn("close", "×")}</div><div class="cart"><svg width="40" height="31" viewBox="0 0 42 32"><path fill="#ffe698" stroke="#996425" d="M7 6l12-5 15 4v14H8z"/><path d="M8 6l15 3 11-4M23 9v9" fill="none" stroke="#af7942"/><path fill="#a5ecff99" stroke="#09586d" stroke-width="1.7" d="M1 3h4l5 19h25l4-13-31 2m4 0 3 11m6-11 1 11m9-12-2 12M9 16h27"/><circle cx="15" cy="27" r="3.3"/><circle cx="31" cy="27" r="3.3"/></svg></div></div>`;
  $("moveTarget").onmousedown = (e) => {
    if (e.button === 0 && !e.target.closest("button")) {
      e.preventDefault();
      send("moveDrop");
    }
  };
  window.ondragover = (e) => {
    e.preventDefault();
    e.dataTransfer.dropEffect = "copy";
    root.classList.add("over");
  };
  window.ondragleave = () => root.classList.remove("over");
  window.ondrop = (e) => {
    e.preventDefault();
    root.classList.remove("over");
    const text = dropLinks(e.dataTransfer);
    if (text) send("dropped", { text });
  };
}
function dropLinks(transfer) {
  return (transfer.getData("text/uri-list") || transfer.getData("text/plain"))
    .split(/\s+/)
    .filter((s) => /^https?:\/\/\S+$/i.test(s))
    .slice(0, 500)
    .join("\n");
}
