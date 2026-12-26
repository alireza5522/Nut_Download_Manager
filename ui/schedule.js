"use strict";
function completionControls(c = {}, queue = false) {
  return `<div class="afterSettings">
 ${
   queue
     ? `${tick("openAfter", tr("Open the following file when done:", "پس از اتمام، این فایل را باز کن"), !!c.file)}
 <div class="line">${input("afterPath", c.file, "class=wide dir=ltr required")}${btn("pickAfter", "…")}</div>`
     : ""
 }
 ${tick("disconnect", tr("Hang up modem when done", "قطع اتصال مودم پس از اتمام"), c.hang)}
 ${tick("exitAfter", tr("Exit Nut Download Manager when done", "خروج از Nut پس از اتمام"), c.exit)}
 <div class="powerLine">${tick("turnOff", tr("Turn off computer when done", "خاموش کردن رایانه پس از اتمام"), !!c.power)}
 ${select(
   "power",
   [
     ["shutdown", tr("Shut down", "خاموش کردن")],
     ["sleep", tr("Sleep", "خواب")],
     ["restart", tr("Restart", "راه‌اندازی مجدد")],
   ],
   c.power || "sleep",
 )}</div>
 ${tick("force", tr("Force processes to terminate", "بستن اجباری برنامه‌ها"), c.force)}
 </div>`;
}
function syncCompletion() {
  const locked = $("completeDialog") && checked("completeDialog");
  for (const id of ["disconnect", "exitAfter", "turnOff"]) $(id).disabled = !!locked;
  $("power").disabled = !!locked || !checked("turnOff");
  if (!windowsHost) $("disconnect").disabled = true;
  $("force").disabled = !windowsHost || $("power").disabled || val("power") === "sleep";
  if ($("openAfter")) {
    $("afterPath").disabled = !checked("openAfter");
    root.querySelector("[data-do=pickAfter]").disabled = !checked("openAfter");
  }
}
function completionData() {
  if ($("completeDialog") && checked("completeDialog")) return { dialog: true };
  return {
    exit: checked("exitAfter"),
    hang: checked("disconnect"),
    power: checked("turnOff") ? val("power") : "",
    force: !$("force").disabled && checked("force"),
    file: $("openAfter") && checked("openAfter") ? val("afterPath") : "",
  };
}
function scheduleForm() {
  page = "schedule";
  const isLimits = selectedQueue === "limits",
    q = lib.queues.find((v) => v.id === selectedQueue) || lib.queues[0];
  if (!isLimits) selectedQueue = q.id;
  const daily = !!q.days.length || !q.start,
    sync = q.id === "sync",
    quota = lib.quota;
  const days = ["Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"],
    faDays = ["یکشنبه", "دوشنبه", "سه‌شنبه", "چهارشنبه", "پنجشنبه", "جمعه", "شنبه"];
  const num = (id, v, max, min = 1) => input(id, v, `class=num type=number min=${min} max=${max} required`);
  const radio = (id, name, label, on, off = false) =>
    `<label class="check"><input type="radio" name="${name}" id="${id}" ${on ? "checked" : ""} ${disabled(off)}>${esc(label)}</label>`;
  const title = tr("Download limits", "محدودیت‌های دانلود");
  const list = [...lib.queues, { id: "limits", name: title }]
    .map(
      (item) =>
        `<button data-do="choose:${item.id}" class="${selectedQueue === item.id ? "current" : ""}"><span class="qmark ${item.id === "limits" ? "limit" : item.id === "sync" ? "sync" : ""}">${picture("queues")}</span><bdi class="ell">${esc(qname(item))}</bdi></button>`,
    )
    .join("");
  const side = `<div class="qside"><div class="section"><span class="schedIcon">${picture("all")}${icon("schedule", 24, "#a76704")}</span><span>${t("queues")}</span></div><div class="list">${list}</div>
 <div class="controls">${btn("new", tr("New queue", "صف جدید"))}${btn("deleteQueue", t("remove"), disabled(isLimits || ["main", "sync"].includes(q.id)))}</div></div>`;
  const controls = `<div class="controls">${btn("startNow", tr("Start now", "شروع اکنون"), disabled(isLimits))}${btn("stopNow", t("pause"), disabled(isLimits || !q.enabled))}${btn("qhelp", t("help"))}${btn("apply", t("apply"), "disabled")}${btn("close")}</div>`;
  const limits = `<section class="quotaForm">${tick("quotaOn", title, quota.enabled)}
 <div class="line"><span>${tr("Download no more than", "حداکثر دانلود")}</span>${num("quotaMb", quota.mb, 10000000)} MBytes</div>
 <div class="line"><span>${tr("every", "هر")}</span>${num("quotaHours", quota.hours, 8760)} ${tr("hours", "ساعت")}</div>
 ${tick("quotaWarn", tr("Show warning before stopping downloads", "هشدار پیش از توقف دانلودها"), quota.warn)}
 <p id="quotaUsage"></p></section>`;
  const fileList = `<section data-pane="1"><div class="line">${tr("Download", "دانلود")} ${num("qparallel", q.parallel, 6)} ${tr("files at the same time", "فایل هم‌زمان")}</div>
 <div class="qfiles" id="qfiles"></div><div class="qButtons">${btn("lower", "⬇", `title="${t("down")}"`)}${btn("prior", "⬆", `title="${t("up")}"`)}${btn("qremove", "✕", `title="${tr("Delete from queue", "حذف از صف")}"`)}</div></section>`;
  const config = `<div class="qtitle"><bdi>${esc(qname(q))}</bdi></div>
 ${tabs([tr("Schedule", "زمان‌بندی"), tr("Files in the queue", "فایل‌های صف")])}
 <div class="tabbody"><section data-pane="0">
 <div class="modeLine">${radio("one", "mode", tr("One-time downloading", "دانلود یک‌باره"), !sync, sync)}${radio("periodic", "mode", tr("Periodic synchronization", "همگام‌سازی دوره‌ای"), sync, !sync)}</div>
 <hr>${tick("startup", tr("Start download on NDM startup", "شروع دانلود هنگام اجرای NDM"), q.startup)}
 <hr><div class="line indent">${tick("begin", tr("Start download at", "شروع دانلود در"), !!q.start)}${input("start", q.start ? stamp(q.start) : "23:00", "type=time step=1 required")}</div>
 <div class="calendar">
 ${sync ? `<div class="line">${tick("repeat", tr("Start again every", "شروع دوباره هر"), !!q.every)}${num("repeatHours", Math.floor((q.every || 120) / 60), 24, 0)} ${tr("hours", "ساعت")} ${num("repeatMin", q.every % 60, 59, 0)} ${tr("min", "دقیقه")}</div>` : `<div class="line">${radio("once", "frequency", tr("Once at", "یک‌بار در تاریخ"), !daily)}${input("date", stamp(q.start, false), "type=date required")}</div>`}
 <div class="dayLine">${radio("daily", "frequency", tr("Daily", "روزهای هفته"), daily || sync)}
 <div class="days">${[0, 3, 6, 1, 4, 2, 5].map((i) => tick("day" + i, tr(days[i], faDays[i]), !q.days.length || q.days.includes(i))).join("")}</div></div></div>
 <hr><div class="line indent">${tick("end", tr("Stop download at", "توقف دانلود در"), !!q.stop)}${input("stop", q.stop ? stamp(q.stop) : "07:30", "type=time step=1 required")}</div>
 <div class="line retryLine">${tick("retry", tr("Number of retries for each file if downloading failed", "تعداد تلاش مجدد برای هر دانلود ناموفق"), q.retries > 0)}${num("retries", q.retries || 10, 20)}</div>
 <hr>${completionControls({ ...q.completion, exit: q.exit || q.completion.exit }, true)}
 </section>${fileList}</div>`;
  root.innerHTML = `<div class="panel schedule">${side}<div class="qmain">${isLimits ? limits : config}${controls}</div></div>`;
  const refresh = () => {
    if (isLimits) {
      for (const id of ["quotaMb", "quotaHours", "quotaWarn"]) $(id).disabled = !checked("quotaOn");
      return;
    }
    const begin = checked("begin");
    $("start").disabled = !begin;
    $("stop").disabled = !checked("end");
    $("retries").disabled = !checked("retry");
    $("daily").disabled = !begin;
    if (sync) {
      $("repeat").disabled = !begin;
      $("repeatHours").disabled = $("repeatMin").disabled = !begin || !checked("repeat");
    } else {
      $("once").disabled = !begin;
      $("date").disabled = !begin || !checked("once");
    }
    for (let i = 0; i < 7; i++) $("day" + i).disabled = !begin || !checked("daily");
    syncCompletion();
  };
  root.querySelector(".qmain").oninput = () => {
    root.querySelector("[data-do=apply]").disabled = false;
    refresh();
  };
  refresh();
  if (!isLimits) setPane(tab);
  queueFiles();
}
function queueFiles() {
  if (!$("qfiles")) {
    if ($("quotaUsage"))
      $("quotaUsage").textContent = lib.quota.enabled
        ? bytes(lib.quota.used) + " / " + lib.quota.mb + " MB"
        : "";
    return;
  }
  const rows = lib.jobs.filter((j) => j.queue === selectedQueue && j.state !== "finished");
  replace(
    $("qfiles"),
    `<table><thead><tr><th>${t("name")}</th><th style="width:82px">${t("total")}</th><th style="width:72px">${t("state")}</th><th style="width:81px">${t("eta")}</th></tr></thead><tbody>${rows.map((j) => `<tr data-file="${j.id}" class="${j.id === fileSelection ? "chosen" : ""}"><td>${esc(j.name)}</td><td>${bytes(j.total)}</td><td>${esc(t(j.state))}</td><td>${time(eta(j))}</td></tr>`).join("")}</tbody></table>`,
  );
  const pos = rows.findIndex((j) => j.id === fileSelection);
  for (const [k, off] of Object.entries({
    prior: pos <= 0,
    lower: pos < 0 || pos === rows.length - 1,
    qremove: pos < 0 || rows[pos].state === "running",
  }))
    root.querySelector(`[data-do="${k}"]`).disabled = off;
}
function saveQueue(run = false) {
  const invalid = [...root.querySelectorAll("input")].find((el) => !el.checkValidity());
  if (invalid) {
    if ($("qfiles")) setPane(invalid.id === "qparallel" ? 1 : 0);
    invalid.reportValidity();
    return;
  }
  if (selectedQueue === "limits") {
    send("quota", {
      data: {
        enabled: checked("quotaOn"),
        mb: +val("quotaMb"),
        hours: +val("quotaHours"),
        warn: checked("quotaWarn"),
      },
    });
    return;
  }
  const q = lib.queues.find((q) => q.id === selectedQueue);
  const days = checked("daily") ? [0, 1, 2, 3, 4, 5, 6].filter((i) => checked("day" + i)) : [];
  if (checked("daily") && !days.length) return notice(tr("Select a day.", "یک روز انتخاب کنید."));
  const next = (time, after, restrict) => {
    const d = new Date(after);
    const [h, m, s] = time.split(":").map(Number);
    d.setHours(h, m, s || 0, 0);
    for (let i = 0; i < 9; i++) {
      if (+d > after && (!restrict || days.includes(d.getDay()))) return +d;
      d.setDate(d.getDate() + 1);
    }
    return NaN;
  };
  const start = checked("begin")
    ? days.length
      ? next(val("start"), Date.now(), true)
      : +new Date(val("date") + "T" + val("start"))
    : 0;
  const stop = checked("end") ? next(val("stop"), start || Date.now(), !start && days.length) : 0;
  if ((checked("begin") && !(start > Date.now())) || (checked("end") && !(stop > (start || Date.now()))))
    return notice(t("invalidTime"));
  const repeat = start && $("repeat") && checked("repeat"),
    every = repeat ? +val("repeatHours") * 60 + Number(val("repeatMin")) : 0;
  if (repeat && (every < 1 || every > 1440)) return notice(t("invalidTime"));
  afterSave = run ? "start" : "";
  const completion = completionData();
  send("schedule", {
    data: {
      ...q,
      start,
      stop,
      days,
      every,
      repeat_at: 0,
      overnight: !!(start && stop && new Date(stop).getDay() !== new Date(start).getDay()),
      retries: checked("retry") ? +val("retries") : 0,
      parallel: +val("qparallel"),
      startup: checked("startup"),
      exit: completion.exit,
      completion: { ...completion, exit: false },
    },
  });
}
