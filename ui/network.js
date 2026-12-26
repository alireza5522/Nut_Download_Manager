"use strict";

let netConfig, netAdapters = [], netListKey = "", netScoped, netTimer;
const netTests = new Map();
const netModes = () => [
  ["smart", tr("Smart Balance", "تقسیم هوشمند"), tr("Faster networks receive more work as speeds change.", "با تغییر سرعت، سهم بیشتری به شبکهٔ سریع‌تر می‌رسد.")],
  ["maximum", tr("Maximum Speed", "حداکثر سرعت"), tr("Keep all selected networks busy within the file’s connection limit.", "تا سقف اتصال‌های فایل از همهٔ شبکه‌های انتخابی هم‌زمان استفاده می‌شود.")],
  ["equal", tr("Equal Balance", "تقسیم مساوی"), tr("Distribute approximately the same number of bytes to each network.", "حجم فایل تا حد امکان به‌طور مساوی تقسیم می‌شود.")],
  ["manual", tr("Manual Balance", "تقسیم دستی"), tr("Set relative weights. For example, 3 and 1 give shares of 75% and 25%.", "وزن نسبی تعیین کنید. مثلاً وزن‌های ۳ و ۱ یعنی سهم ۷۵ و ۲۵ درصد.")],
  ["backup", tr("Backup Connection", "اتصال پشتیبان"), tr("Use the primary network first and switch on failure.", "هنگام قطعی شبکهٔ اصلی از اتصال پشتیبان استفاده می‌شود.")],
];

function networkForm() {
  page = "network";
  const j = job(params.id);
  netScoped = !!(params.id || params.draft);
  const own = params.draft ? params.network : j?.network;
  netConfig = structuredClone(own || lib.settings.network);
  const inherit = netScoped && !own;
  root.className = "netRoot";
  root.innerHTML = `<div class="panel netPanel">
    <div class="line netHeader">${icon("network", 26, "var(--accent)")}
      ${tick("netEnable", tr("Enable Multi-Network", "فعال‌سازی Multi-Network"), netConfig.enabled)}
      <span class="wide"></span>
      ${netScoped ? tick("netInherit", tr("Use global settings", "استفاده از تنظیمات سراسری"), inherit) : ""}
    </div>
    ${tabs([tr("Connections", "اتصال‌ها"), tr("Statistics", "آمار و نمودار")])}
    <div class="tabbody">
      <section data-pane="0">
        <div class="line">
          ${tick("netAuto", tr("Automatically select active networks", "انتخاب خودکار شبکه‌های فعال"), netConfig.automatic)}
          <span class="wide"></span><button id="netRefresh">${tr("Refresh", "بازخوانی")}</button>
        </div>
        <div class="netTable">
          <table><thead><tr>
            <th>${tr("Network", "شبکه")}</th>
            <th>${tr("Status / test", "وضعیت و تست")}</th>
            <th>${tr("Limit (KiB/s)", "سقف (KiB/s)")}</th>
            <th id="netShare">${tr("Weight", "وزن")}</th>
            <th></th>
          </tr></thead><tbody id="netRows"></tbody></table>
        </div>
        <div class="line netModeLine"><label for="netMode">${tr("Distribution", "تقسیم دانلود")}</label>
          ${select("netMode", netModes(), netConfig.mode)}
          <span id="netBackup">${tr("Primary", "اصلی")} <select id="netPrimary"></select></span>
        </div>
        <div class="netHint" dir="auto" id="netHelp"></div>
        <div dir="auto" class="netHint">${netScoped ? tr("Speed limits are shared across downloads. Edit them in the toolbar.", "سقف سرعت بین همهٔ دانلودها مشترک است و از نوار ابزار تغییر می‌کند.") : tr("0 means unlimited. Each speed limit is shared across downloads.", "صفر یعنی نامحدود. سقف سرعت هر شبکه بین همهٔ دانلودها مشترک است.")}</div>
        <div dir="auto" class="netHint">${tr("Your proxy settings still apply. Selecting a physical network can change your public IP when using a VPN.", "تنظیمات پراکسی حفظ می‌شود. در صورت استفاده از VPN انتخاب شبکهٔ فیزیکی ممکن است IP عمومی شما را تغییر دهد.")}</div>
      </section>
      <section data-pane="1">
        <div class="line"><strong id="netRate" class="wide"></strong><span>${tr("Last 60 seconds", "۶۰ ثانیهٔ اخیر")}</span></div>
        <div id="netGraphs"></div>
        <div class="netHint" dir="auto">${tr("Traffic and shares count Multi-Network transfers for downloads still in the list, including retries.", "حجم و سهم شبکه‌ها برای دانلودهای موجود در فهرست محاسبه می‌شود و شامل تلاش‌های مجدد است.")}</div>
      </section>
    </div>
    <div class="line netFooter"><span class="wide" dir="auto">${tr("Route changes take effect on start or resume.", "تغییر مسیرها با شروع یا ادامهٔ دانلود اعمال می‌شود.")}</span>
    ${btn("netSave", tr("Save", "ذخیره"), 'class="default" disabled')}${btn("close", t("cancel"))}</div></div>`;
  $("netRefresh").onclick = () => send("networkList");
  $("netRows").onclick = (e) => {
    const id = e.target.closest("[data-test]")?.dataset.test;
    if (id) testNetwork(id);
  };
  root.onchange = (e) => {
    collectNetwork();
    if (e.target.id === "netPrimary") netConfig.primary = val("netPrimary");
    syncNetwork();
  };
  setPane(0);
  syncNetwork();
  send("networkList");
  netTimer = setInterval(() => {
    if (tab === 0 && !$("prompt").open) send("networkList");
    if (tab === 1) networkUpdate();
  }, 4000);
}

function collectNetwork() {
  for (const [i, rule] of netConfig.links.entries()) {
    if (!$("netPick" + i)) continue;
    if (!netConfig.automatic) rule.selected = checked("netPick" + i);
    if (!netScoped) rule.kib = +val("netCap" + i);
    rule.weight = +val("netWeight" + i);
  }
  netConfig.automatic = checked("netAuto");
  netConfig.enabled = checked("netEnable");
  netConfig.mode = val("netMode");
}

function renderNetworks(list) {
  collectNetwork();
  for (const a of list) {
    const saved = netConfig.links.find((r) => r.id === a.id);
    if (saved) saved.name = a.name;
    else netConfig.links.push({id:a.id, name:a.name, selected:false, kib:0, weight:1});
  }
  netAdapters = list;
  const rows = netConfig.links.map((r, i) => {
    const a = list.find((v) => v.id === r.id);
    const kind = ({6:"Ethernet",71:"Wi-Fi",23:"PPP",131:"Tunnel",243:"Mobile",244:"Mobile"})[a?.kind];
    const desc = a ? [a.vpn ? "VPN" : kind, ...a.ips].filter(Boolean).join(" · ") : tr("Disconnected", "قطع شده");
    const cap = netScoped ? lib.settings.network.links.find((v) => v.id === r.id)?.kib || 0 : r.kib;
    return `<tr>
      <td title="${esc(desc)}">${tick("netPick" + i, r.name, r.selected)}<small dir="ltr">${esc(desc)}</small></td>
      <td id="netState${i}"></td>
      <td>${input("netCap" + i, cap, 'type="number" min="0" max="1000000" required aria-label="KiB/s"')}</td>
      <td class="netWeight">${input("netWeight" + i, r.weight || 1, 'type="number" min="1" max="100" required aria-label="Weight"')}<span id="netPct${i}"></span></td>
      <td><button data-test="${esc(r.id)}" id="netTest${i}">${tr("Test", "تست")}</button></td>
    </tr>`;
  });
  $("netRows").innerHTML = rows.join("") || `<tr><td colspan="5">${tr("No active networks", "شبکهٔ فعالی پیدا نشد")}</td></tr>`;
  syncNetwork();
}

function syncNetwork() {
  const locked = !!$("netInherit")?.checked;
  const auto = checked("netAuto");
  const mode = val("netMode");
  for (const id of ["netEnable", "netAuto", "netMode", "netPrimary"]) $(id).disabled = locked;
  $("netBackup").hidden = mode !== "backup";
  $("netHelp").textContent = netModes().find(([k]) => k === mode)[2];
  $("netShare").hidden = mode !== "manual";
  const choices = [], weighted = [];
  let total = 0;
  netConfig.links.forEach((r, i) => {
    const pick = $("netPick" + i);
    if (!pick) return;
    const a = netAdapters.find((v) => v.id === r.id);
    pick.checked = auto ? !!(a?.automatic ?? a?.gateway) : r.selected;
    pick.disabled = auto || locked;
    $("netCap" + i).disabled = netScoped;
    $("netWeight" + i).closest("td").hidden = mode !== "manual";
    $("netWeight" + i).disabled = locked || !pick.checked || mode !== "manual";
    if (pick.checked) {
      choices.push([r.id, r.name]);
      if (a) {
        const w = +val("netWeight" + i);
        total += w;
        weighted[i] = w;
      }
    }
    const test = netTests.get(r.id);
    const cell = $("netState" + i);
    const status = !a ? tr("Offline","قطع") : !a.gateway ? tr("No gateway","بدون دروازه") : tr("Connected", "متصل");
    cell.title = test?.error || (test?.bytes ? bytes(test.bytes) : status);
    cell.textContent = !a ? status : test?.pending ? tr("Testing…","در حال تست…") : test?.error ? tr("Test failed","تست ناموفق") : test ? bytes(test.speed) + "/s · " + test.latency + " ms" : status;
    cell.className = test?.error ? "netFailed" : test?.speed && a ? "netPassed" : "";
    $("netTest" + i).disabled = !a || !!test?.pending;
  });
  netConfig.links.forEach((r,i) => {
    if ($("netPct" + i)) $("netPct" + i).textContent = weighted[i] && total ? Math.round(100 * weighted[i] / total) + "%" : "";
  });
  $("netPrimary").innerHTML = opts(choices, netConfig.primary);
}

function saveNetwork() {
  collectNetwork();
  const inherit = !!$("netInherit")?.checked;
  if (!inherit) {
    const bad = root.querySelector("input:invalid");
    if (bad) {
      setPane(0);
      bad.reportValidity();
      return;
    }
    if (netConfig.enabled && !netConfig.automatic && !netConfig.links.some((r) => r.selected)) {
      setPane(0);
      notice(tr("Select at least one network.", "حداقل یک شبکه را انتخاب کنید."));
      return;
    }
    netConfig.primary = val("netPrimary");
  }
  send("networkSave", { id: params.id, draft: params.draft, network: inherit ? null : netConfig });
}

function networkUpdate(reply) {
  if (reply?.ok === "networkSave") {
    clearInterval(netTimer);
    closeForm();
    return;
  }
  if (reply?.adapters) {
    const key = JSON.stringify(reply.adapters);
    if (key !== netListKey) {
      netListKey = key;
      renderNetworks(reply.adapters);
    }
    root.querySelector("[data-do=netSave]").disabled = false;
  }
  if (tab === 1) networkCharts(params.id ? [job(params.id)] : params.draft ? [] : lib.jobs);
}

function testNetwork(id) {
  const candidates = params.id ? [job(params.id)].filter(Boolean) : params.draft ? [] : lib.jobs.slice().reverse();
  const links = candidates.map((j) => [j.id, j.name]);
  links.push(["", tr("Enter a file URL", "وارد کردن لینک فایل")]);
  promptBox(tr("Test connection", "تست اتصال") + " · " + netAdapters.find(a => a.id === id).name,
    `<p dir="auto">${tr("Choose a file to measure response time and download speed. Nut reads up to 512 KiB without saving the sample.", "برای سنجش زمان پاسخ و سرعت دریافت، یک فایل انتخاب کنید. حداکثر ۵۱۲ کیلوبایت از آن بدون ذخیره روی دیسک خوانده می‌شود.")}</p>
    ${select("netSource", links, candidates[0]?.id || "", "class=full")}
    <div id="netUrlLine">${input("netUrl", params.url || "", 'class="full" type="url" required dir="ltr" placeholder="https://…"')}</div>
    <p id="netProxy" dir="auto"></p>`,
    () => {
      netTests.set(id,{pending:true});
      syncNetwork();
      send("networkTest",{adapter:id, job:val("netSource"), url:val("netUrl"), proxy:params.proxy});
    }, tr("Test", "تست"));
  $("netSource").onchange = () => {
    const j = job(val("netSource"));
    $("netUrlLine").hidden = $("netUrl").disabled = !!j;
    $("netProxy").textContent = t("proxy") + " · " + routeName(j?.proxy || params.proxy || lib.settings.proxy);
  };
  $("netSource").onchange();
}

function networkTestResult(id, result) {
  netTests.set(id, result);
  syncNetwork();
  if (result.error) notice(result.error);
}

let chartStamp = "";
function networkCharts(jobs) {
  const live = jobs.some(j => j?.state === "running" && j.network_stats);
  const now = Math.floor(Date.now()/1000);
  let end = live ? now - 1 : 0;
  if (!live) {
    for (const j of jobs) {
      for (const usage of Object.values(j?.network_stats || {})) {
        end = Math.max(end, usage.samples.at(-1)?.[0] || 0);
      }
    }
  }
  const stamp = end + "/" + jobs.length + "/" + live;
  if (chartStamp === stamp) return;
  chartStamp = stamp;
  const rows = new Map();
  let total = 0, speed = 0;
  for (const j of jobs) {
    for (const [id, usage] of Object.entries(j?.network_stats || {})) {
      if (!rows.has(id)) rows.set(id, {name:usage.name, sum:0, bins:Array(60).fill(0), peak:0});
      const row = rows.get(id);
      row.sum += usage.bytes;
      row.peak = Math.max(row.peak, usage.peak);
      total += usage.bytes;
      for (const [sec, n] of usage.samples) {
        const i = 59 - (end - sec);
        if (i>=0 && i<60) {
          row.bins[i] += n;
        if (live && i === 59) speed += n;
        }
      }
    }
  }
  $("netRate").textContent = tr("Combined speed", "سرعت مجموع") + "   " + bytes(speed) + "/s    ·    " + bytes(total);
  const html = Array.from(rows.values(), (r, i) => {
    const max = Math.max(...r.bins, 1);
    const points = r.bins.map((n,k) => (k * 4) + "," + (38 - 35 * n / max).toFixed(1)).join(" ");
    const color = ["var(--accent)", "var(--netGreen)", "var(--netGold)"][i%3];
    return `<div class="netChart">
      <div class="ell"><b title="${esc(r.name)}">${esc(r.name)}</b><small>${bytes(live ? r.bins[59] : 0)}/s</small></div>
      <svg viewBox="0 0 236 40" preserveAspectRatio="none" style="color:${color}" role="img" aria-label="${esc(r.name)} · 60 s">
        <path stroke="var(--line)" stroke-width=".6" d="M0 10H236M0 20H236M0 30H236 M59 0V40M118 0V40M177 0V40"/>
        <polygon points="0,40 ${points} 236,40" fill="currentColor" fill-opacity=".15"/>
        <polyline points="${points}" stroke="currentColor" stroke-width="1.7" fill="none"/>
        ${r.bins.map((v,k) => `<rect x="${4*k-2}" width="4" height="40" fill="transparent"><title>${new Date((end-59+k)*1000).toLocaleTimeString()} · ${bytes(v)}/s</title></rect>`).join("")}
      </svg>
      <div>${bytes(r.sum)} · ${(100*r.sum/Math.max(1,total)).toFixed(1)}%
        <small>${tr("Peak", "اوج")} · ${bytes(Math.max(r.peak,...r.bins))}/s</small>
      </div>
    </div>`;
  });
  replace($("netGraphs"), html.join("") || `<p dir="auto">${tr("Statistics will appear when a Multi-Network download starts.", "پس از شروع دانلود چندشبکه‌ای آمار اینجا نمایش داده می‌شود.")}</p>`);
}
