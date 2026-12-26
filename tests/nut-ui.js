// Only embedded by the ui-test build with NUT_UI_VERIFY set to a local port.
const qaWait = (n) => new Promise((r) => setTimeout(r, n));
const qaLog = (text, data = {}) => send("verify", { text, ...data });
const qaUntil = async (fn, label) => {
  for (let i = 0; i < 460; i++) {
    if (fn()) return;
    await qaWait(75);
  }
  throw Error("timeout: " + label);
};
const qaClick = (op) => {
  const b = document.querySelector('[data-do="' + op + '"]');
  if (!b || b.disabled) throw Error(op + " disabled");
  b.click();
};
const qaSnap = async (img) => {
  await qaWait(180);
  const masked = [];
  for (const field of document.querySelectorAll("input")) {
    if (field.value.includes("NutBuild")) {
      masked.push([field, field.value]);
      field.value = field.value
        .replace(/^.*NutBuild.*?\\files/, "C:\\Downloads")
        .replace(/^.*NutBuild.*?\\parts/, "C:\\Nut\\parts");
    }
  }
  if (img === "proxy") $("sys").textContent = "Windows";

  qaLog([img, innerWidth, innerHeight, root.scrollWidth, root.scrollHeight, root.textContent.length], {
    img,
  });
  await qaWait(270);
  for (const [field, value] of masked) field.value = value;
};
const qaSignals = new Set();
app.addEventListener("message", (e) => {
  if (e.data.signal) qaSignals.add(e.data.signal);
});
window.addEventListener("error", (e) => qaLog("ERROR " + e.message + " " + e.lineno));
(async () => {
  while (!started) await qaWait(30);
  const base = "http://127.0.0.1:" + qaPort + "/";
  const step = async (text) => {
    await qaUntil(() => qaSignals.has(text), text);
    await qaWait(450);
  };
  async function qaTray() {
    qaLog("hide", { hide: true });
    await qaWait(500);
    qaLog("restore", { restore: true });
    await qaWait(500);
    qaLog("PASS", { checkRestore: true, hide: true });
    await qaWait(500);
    qaLog("context menu", { trayExit: true });
    await qaWait(4000);
    qaLog("FAIL tray exit");
    send("quit");
  }
  switch (params.kind) {
    case "main":
      if (completionProbe) {
        for (const name of ["first.zip", "second.zip"]) {
          send("add", { urls: base + name, folder: lib.settings.folder, later: false });
          await qaUntil(() => lib.jobs.at(-1)?.name === name, name);
          const id = lib.jobs.at(-1).id;
          showDownload(job(id), true);
          await step("started " + name);
          await qaUntil(() => job(id).state === "finished", "finished " + name);
          if (name === "first.zip") await step("completion");
          await qaWait(600);
          qaLog("closed " + name, { checkFinished: id });
        }
        qaLog("PASS");
        send("quit");
        return;
      }
      if (idleProbe) {
        qaLog("idle");
        await qaWait(8000);
        qaLog("minimized", { hide: true });
        await qaWait(10000);
        send("quit");
        return;
      }
      if (trayOnly) {
        qaClick("stop");
        await qaUntil(() => !lib.queues[0].enabled, "stop queue");
        qaClick("start");
        await qaUntil(() => lib.queues[0].enabled, "start queue");
        send("warmDialog");
        await qaWait(450);
        qaClick("network");
        await step("warmed");
        return qaTray();
      }
      command("en");
      await qaUntil(() => !fa, "english");
      const submenu = (bar, sub) => {
        document.querySelector("[data-bar=" + bar + "]").click();
        document.querySelector("#topMenu [data-sub=" + sub + "]").click();
      };
      await qaSnap("overview");
      document.querySelector("[data-bar=help]").click();
      if (document.querySelector('#topMenu [data-do="home"]').disabled === params.repository)
        throw Error("repository link state");
      await qaSnap("helpMenu");
      qaClick("help");
      await step("manual");
      command("license");
      await step("donations");
      for (const [code] of languages) {
        command(code);
        await qaUntil(() => language === code, code);
        if (code !== "en" && code !== "fa" && t("add") === "Add URL") throw Error("No translation " + code);
        if ($("tree").children.length < 10 || $("sidebar").hidden) throw Error("missing categories " + code);
        if (code === "ja" || code === "de") await qaSnap(code);
      }
      command("en");
      await qaUntil(() => language === "en", "back");

      command("grab");
      if (!$("prompt").open || !$("prompt").textContent.includes("not available"))
        throw Error("missing unavailable grabber notice");
      await qaSnap("grab");
      $("prompt").close();
      if (menuItems("importMenu").length !== 2 || !menuItems("importMenu")[0].title.includes("NDM"))
        throw Error("import menu");
      if (menuItems("startMenu")[1].title !== "Start Synchronization queue") throw Error("sync menu");
      submenu("downloads", "startMenu");
      qaClick("startMenu:sync");
      await qaUntil(() => lib.queues.find((q) => q.id === "sync").enabled, "start sync");
      submenu("downloads", "stopMenu");
      qaClick("stopMenu:sync");
      await qaUntil(() => !lib.queues.find((q) => q.id === "sync").enabled, "stop sync");
      submenu("downloads", "limitMenu");
      await qaSnap("speedMenu");
      qaClick("speed");
      await step("limit");
      await qaUntil(() => lib.settings.limiter.kib === 29, "limit saved");
      command("limit:on");
      await qaUntil(() => lib.settings.limiter.enabled, "enabled");
      command("limit:off");
      await qaUntil(() => !lib.settings.limiter.enabled, "disabled");
      submenu("view", "toolbar");
      await qaSnap("toolbarMenu");
      qaClick("customTools");
      await step("toolbar");
      await qaUntil(() => !!root.querySelector("#tools [data-do=grab]"), "grab button");
      command("buttons:small");
      await qaUntil(() => $("tools").classList.contains("compact"), "small toolbar");
      command("buttons:large");
      await qaUntil(() => !$("tools").classList.contains("compact"), "large toolbar");
      command("theme:3d");
      await qaUntil(() => $("tools").classList.contains("depth"), "3D");
      await qaSnap("depth");
      command("theme:neon");
      await qaUntil(() => !$("tools").classList.contains("depth"), "neon");
      command("columns");
      await step("columns");
      await qaUntil(() => $("head").firstElementChild.dataset.sort === "queueCol", "reorder");
      if (!$("head").querySelector('[data-sort="folder"]') || lib.settings.display.widths.folder !== 231)
        throw Error("column width");
      command("tray:classic");
      await qaUntil(() => lib.settings.display.trayStyle === "classic", "classic");
      command("resetFont");
      await qaUntil(() => lib.settings.display.font === 13, "font reset");
      qaClick("settings");
      await step("options");
      qaClick("add");
      await step("progress");
      await qaUntil(() => lib.jobs[0]?.rate > 0, "rate");
      const row = $("rows").firstElementChild;
      await qaWait(460);
      if (!row || row !== $("rows").firstElementChild) throw Error("row replaced");
      await qaSnap("main");
      const ts = performance.now();
      qaClick("pause");
      await qaUntil(() => lib.jobs[0]?.state === "paused", "stop");
      qaLog("pause ms " + Math.round(performance.now() - ts));
      row.dispatchEvent(new MouseEvent("contextmenu", { bubbles: true, clientX: 245, clientY: 73 }));
      document.querySelector('[data-sub="assignMenu"]').click();
      await qaSnap("moveQueue");
      document.querySelector('[data-sub="double"]').click();
      await qaSnap("doubleClick");
      qaClick("double:info");
      await qaUntil(() => lib.settings.display.double === "info", "double");
      row.dispatchEvent(new MouseEvent("dblclick", { bubbles: true }));
      await step("properties");
      await qaUntil(() => lib.jobs[0]?.description === "QA", "properties saved");
      const drag = (a, b) => {
        const head = $("head"),
          source = head.children[a],
          dest = head.children[b],
          x = dest.getBoundingClientRect().left + 6;
        source.dispatchEvent(
          new PointerEvent("pointerdown", {
            clientX: source.getBoundingClientRect().left + 5,
            bubbles: true,
          }),
        );
        head.dispatchEvent(new PointerEvent("pointermove", { clientX: x, bubbles: true }));
        head.dispatchEvent(new PointerEvent("pointerup", { clientX: x, bubbles: true }));
      };
      const initial = $("head").children[0].dataset.sort;
      drag(0, 2);
      await qaUntil(() => $("head").children[2].dataset.sort === initial, "right drag");
      drag(2, 0);
      await qaUntil(() => $("head").children[0].dataset.sort === initial, "left drag");
      child("batch", "Batch download from clipboard.", {
        text: ["one.zip", "two.pdf", "three.mp4", "three.mp4", "four.html"].map((n) => base + n).join("\n"),
        clipboard: true,
      });
      await qaUntil(() => lib.jobs.length === 4, "batch commit");
      if (lib.jobs[1].name !== "edited.zip" || lib.jobs[1].state !== "waiting") throw Error("commit");
      await qaWait(450);
      const hotkey = (key, code) =>
        window.dispatchEvent(new KeyboardEvent("keydown", { key, code, ctrlKey: true, cancelable: true }));
      hotkey("ش", "KeyA");
      if (selected.size !== 4) throw Error("Persian Ctrl+A");
      hotkey("ب", "KeyF");
      if (!$("prompt").open) throw Error("Persian Ctrl+F");
      $("prompt").close();
      document.querySelector("[data-bar=tasks]").click();
      await qaSnap("tasks");
      qaClick("batch");
      await qaUntil(() => lib.jobs.length === 7, "wildcard commit");
      if (
        lib.jobs.at(-1).total !== 16777216 ||
        lib.jobs.at(-1).state !== "waiting" ||
        lib.jobs.at(-1).name !== "part03.zip"
      )
        throw Error("wildcard results");
      await qaWait(400);
      document.querySelector('[data-twist="queues"]').click();
      document.querySelector('[data-nav="all:archive"]').click();
      await qaSnap("categories");
      const docNode = document.querySelector('[data-nav="all:document"]');
      docNode.dispatchEvent(new MouseEvent("click", { bubbles: true, detail: 1 }));
      await qaWait(180);
      if (
        !docNode.isConnected ||
        !visible.length ||
        visible.some((j) => j.category !== "document") ||
        qaSignals.has("catEdit")
      )
        throw Error("category filter");
      docNode.dispatchEvent(new MouseEvent("dblclick", { bubbles: true, detail: 2 }));
      await step("catEdit");
      document.querySelector('[data-nav="all"]').click();
      command("schedule");
      await step("scheduleEn");
      command("export:ef2");
      await step("export");
      child("clipboardError", "Batch download from clipboard.");
      await step("clipboard");
      command("drop");
      await step("drop");
      document.querySelector("[data-bar=view]").click();
      document.querySelector("[data-sub=lang]").click();
      if ($("sub").children.length !== 39) throw Error("language count");
      await qaSnap("languages");
      qaClick("fa");
      await qaUntil(() => fa, "persian");
      command("helpQ");
      await step("manualFa");
      qaLog("resize", { shrink: true });
      await qaWait(500);
      await qaSnap("small");
      for (const id of ["grid", "sidebar"]) {
        const r = $(id).getBoundingClientRect();
        if (r.bottom > innerHeight || r.height < 50 || r.width < 50) throw Error(id + " out of bounds");
      }
      qaClick("settings");
      await step("faoptions");
      qaClick("add");
      await step("faFile");
      qaClick("schedule");
      await step("schedule");
      await qaTray();
      break;
    case "network":
      if (trayOnly) {
        await qaUntil(() => !root.querySelector("[data-do=netSave]").disabled, "network dialog");
        qaLog("warmed", {signal:true});
        qaClick("close");
      }
      break;
    case "guide":
      await qaUntil(() => $("guidePhoto")?.naturalWidth > 0, "help image");
      await qaSnap(fa ? "manualFa" : "manual");
      for (let i = chapterIndex + 1; i < chapters.length; i++) {
        $("next").click();
        await qaUntil(() => $("guidePhoto")?.naturalWidth > 0, "page " + i);
      }
      $("bookSearch").value = "proxy";
      guideList();
      if (!$("bookList").children.length) throw Error("help search");
      $("bookList").querySelector("button").click();
      await qaUntil(() => $("guidePhoto")?.naturalWidth > 0, "search result");
      $("illustration").click();
      if (!$("zoom").open) throw Error("zoom");
      $("zoom").close();
      qaLog(fa ? "manualFa" : "manual", { signal: true });
      qaClick("close");
      break;
    case "donate":
      await qaUntil(() => $("addresses")?.textContent.length > 0, "donation response");
      if (!$("addresses").children.length && $("addresses").textContent !== "No addresses configured")
        throw Error("missing empty donation state");
      renderDonations([{ label: "Example", value: "https://example.invalid/" }]);
      if (!$("addresses").querySelector("input").readOnly) throw Error("donation field");
      await qaSnap("donate");
      renderDonations(Array.from({ length: 75 }, (_, n) => ({ label: "Row " + n, value: "address " + n })));
      if ($("addresses").children.length !== 75 || $("addresses").scrollHeight <= $("addresses").clientHeight)
        throw Error("donation list");
      qaLog("donations", { signal: true });
      qaClick("close");
      break;
    case "limiter":
      await qaSnap("limiter");
      $("maxSpeed").value = "29";
      $("limitStartup").click();
      qaLog("limit", { signal: true });
      $("limiterForm").requestSubmit();
      break;
    case "customTools":
      $("availableTools").children[1].click();
      $("insertTool").click();
      $("toolUp").click();
      $("toolDown").click();
      $("removeTool").click();
      $("resetTools").click();
      $("insertTool").click();
      await qaSnap("tools");
      $("availableTools").children[1].click();
      $("insertTool").click();
      qaLog("toolbar", { signal: true });
      qaClick("close");
      break;
    case "columns":
      $("colDown").click();
      $("colUp").click();
      $("colHide").click();
      $("colShow").click();
      $("colReset").click();
      $("colDown").click();
      $("columnList").children[9].click();
      await qaSnap("columns");
      $("colShow").click();
      $("colWidth").value = "231";
      $("colWidth").dispatchEvent(new Event("input"));
      qaLog("columns", { signal: true });
      $("columnsForm").requestSubmit();
      break;
    case "export":
      await qaSnap("export");
      qaLog("export", { signal: true });
      qaClick("close");
      break;
    case "clipboardError":
      await qaSnap("error");
      qaLog("clipboard", { signal: true });
      qaClick("close");
      break;
    case "drop":
      await qaSnap("drop");
      const dropUrl = (url) => {
        const dataTransfer = new DataTransfer();
        dataTransfer.setData("text/uri-list", url);
        window.dispatchEvent(new DragEvent("drop", { dataTransfer, cancelable: true }));
      };
      dropUrl(base + "one.zip");
      await qaWait(750);
      qaLog("topmost", { checkDrop: true });
      dropUrl(base + "two.pdf");
      await qaWait(600);
      qaClick("close");
      break;
    case "pattern":
      $("pattern").value = base + "episode*.zip";
      $("digits").value = "2";
      $("last").value = "3";
      $("pattern").dispatchEvent(new Event("input", { bubbles: true }));
      if (
        !$("sample1").value.endsWith("01.zip") ||
        generate(base + "a*.txt", "a", "c", 1, true)[2].value !== "c"
      )
        throw Error("range");
      await qaSnap("pattern");
      $("patternForm").requestSubmit();
      await qaUntil(() => items.every((it) => it.version), "wildcard metadata");
      if (items[0].checked || items.filter((i) => i.checked).length !== 3) throw Error("missing entry");
      $("mask").value = "part*.zip";
      $("mask").dispatchEvent(new Event("input", { bubbles: true }));
      await qaSnap("generated");
      document.querySelector(".batchOk .default").click();
      break;
    case "schedule":
      await qaSnap(fa ? "schedule" : "scheduleEn");
      if (!fa) {
        qaClick("choose:sync");
        await qaSnap("sync");
        qaClick("choose:limits");
        await qaSnap("quota");
        qaClick("choose:main");
        qaClick("tab:1");
        const originalFirst = lib.jobs[0].id;
        root.querySelector("[data-file]").click();
        qaClick("lower");
        await qaUntil(() => lib.jobs[1].id === originalFirst, "queue down");
        qaClick("prior");
        await qaUntil(() => lib.jobs[0].id === originalFirst, "queue up");
        qaClick("new");
        await qaSnap("newQ");
        $("mini").requestSubmit();
        await qaUntil(() => lib.queues.length === 3 && selectedQueue === lib.queues[2].id, "created");
        qaClick("tab:0");
        $("begin").click();
        qaClick("apply");
        await qaUntil(() => lib.queues[2].start > 0, "apply schedule");
        qaClick("choose:limits");
        $("quotaOn").click();
        qaClick("apply");
        await qaUntil(() => lib.quota.enabled, "quota");
      }
      qaLog(fa ? "schedule" : "scheduleEn", { signal: true });
      qaClick("close");
      break;
    case "settings":
      if (!$("browserList")) throw Error("settings empty");
      await qaSnap(fa ? "faoptions" : "options");
      if (!fa) {
        const sub = async (name) => {
          const el = root.querySelector(`[data-opt="${name}"]`);
          if (!el || el.disabled) throw Error(name);
          el.click();
          await qaUntil(() => !optBack, name);
          await qaWait(190);
        };
        root.querySelector("[data-opt=browser]").click();
        await qaUntil(() => pref.browsers.at(-1)?.name === "browser.exe", "EXE picker");
        await sub("keys");
        await sub("menu");
        await sub("panels");
        for (const [i, n] of [
          "",
          "types",
          "saveTo",
          "preferences",
          "connection",
          "proxy",
          "sites",
          "dial",
          "sounds",
        ].entries()) {
          if (!i) continue;
          qaClick("tab:" + i);
          await qaSnap(n);
          if (i === 1) await sub("exceptions");
          if (i === 2) {
            for (const button of ["folder", "temp"]) {
              root.querySelector("[data-opt=" + button + "]").click();
              await qaUntil(() => !openingFile, button + " chooser");
            }
            root.querySelector("[data-opt=newCat]").click();
            await qaUntil(() => $("saveCat").value === "@QA Save", "new from Save To");
            await qaWait(300);
            root.querySelector("[data-opt=editCat]").click();
            await qaUntil(() => $("catPreview").value === "ndmfixture", "edit from Save To");
            await qaWait(300);
          }
          if (i === 3) {
            await sub("progress");
            await sub("virus");
          }
          if (i === 4) {
            await sub("serverNew");
            await sub("serverEdit");
          }
          if (i === 5) {
            $("manual").click();
            await sub("advancedProxy");
            $("system").click();
          }
          if (i === 6) {
            await sub("loginNew");
            await sub("loginEdit");
          }
          if (i === 8) {
            $("wav0").click();
            await qaUntil(() => pref.sounds[0].file.endsWith("bell.wav"), "WAV picker");
            if (!pref.sounds[0].on || !root.querySelector("[data-opt=wave]").disabled)
              throw Error("checkbox selected row");
            $("sounds").querySelector("td").click();
            if (root.querySelector("[data-opt=play]").disabled) throw Error("wav playback disabled");
            if (root.querySelector("[data-opt=wave]").disabled) throw Error("wav selection");
          }
        }
        qaLog("options", { signal: true });
        qaClick("saveSettings");
      } else {
        if (
          rules()["@QA Save"]?.types !== "ndmfixture" ||
          !pref.logins[0]?.secret ||
          pref.logins[0].password ||
          pref.servers[0].count !== 32 ||
          !pref.exceptions.list.includes("https://example.invalid/*")
        )
          throw Error("options persistence");
        qaLog("faoptions", { signal: true });
        closeForm();
      }
      break;
    case "optKeys":
    case "optMenu":
    case "optPanels":
    case "optExceptions":
    case "optAddress":
    case "optLogin":
    case "optProgress":
    case "optVirus":
    case "optConnection":
    case "optProxy": {
      await qaSnap(params.kind);
      if (params.kind === "optPanels") {
        qaClick("tab:1");
        await qaSnap("selectedPanels");
      }
      if (params.kind === "optMenu") qaClick("tab:1");
      if (params.kind === "optVirus") {
        root.querySelector("[data-opt=scan]").click();
        await qaUntil(() => $("scanner").value.endsWith("scanner.dat"), "any picker");
        $("scanner").value = "";
      }
      if (params.kind === "optExceptions") {
        root.querySelector("[data-opt=add]").click();
        await qaUntil(() => !optBack, "exception added");
        await qaWait(180);
      }
      if (params.kind === "optAddress") $("addressValue").value = "https://example.invalid/*";
      if (params.kind === "optConnection") {
        $("server").value = "*.example.invalid";
        $("count").value = "32";
      }
      if (params.kind === "optLogin") {
        $("server").value = "files.example.invalid";
        $("username").value = "test";
        $("pwd").value = "synthetic-QA-test-secret";
      }
      $("subForm").requestSubmit();
      break;
    }
    case "properties":
      await qaSnap("properties");
      qaLog("properties", { signal: true });
      $("propDesc").value = "QA";
      $("propertiesForm").requestSubmit();
      break;
    case "category":
      if (params.source === "settings") {
        $("catName").value = "QA Save";
        $("catTypes").value = params.category ? "ndmfixture" : "sample";
        $("categoryEditor").requestSubmit();
        break;
      }
      await qaSnap(params.category ? "editCat" : "addCat");
      if (params.category) {
        qaLog("catEdit", { signal: true });
        qaClick("close");
      } else {
        $("catName").value = "نسخه آزمایشی";
        $("catTypes").value = "abc";
        $("categoryEditor").requestSubmit();
      }
      break;
    case "add":
      if (params.prefill && $("url").value !== "https://example.invalid/test.zip") throw Error("prefill");
      await qaSnap(fa ? "add" : "addEn");
      $("url").value = base + "big.zip";
      $("entry").requestSubmit();
      await qaUntil(
        () => $("size")?.textContent.includes("MB") && $("largeIcon").querySelector("img"),
        "probe and Shell",
      );
      if (fa) {
        await qaSnap("faFile");
        qaClick("newCategory");
        await qaUntil(() => $("category").value === "@نسخه آزمایشی", "category");
        qaLog("faFile", { signal: true });
        qaClick("close");
        break;
      }
      await qaSnap("file");
      document.querySelector("#fileForm .default").click();
      break;
    case "complete": {
      const file = job(params.id);
      if (file.name !== "first.zip" || file.state !== "finished" ||
          $("completePath").value !== joinFile(file.folder, file.name) ||
          $("completeUrl").value !== file.url || !root.innerText.includes("32644 Bytes") ||
          root.scrollWidth > innerWidth || root.scrollHeight > innerHeight)
        throw Error("wrong completion window");
      for (const action of ["openFile", "openWith", "reveal", "close"])
        if (!root.querySelector('[data-do="' + action + '"]')) throw Error("missing " + action);
      qaLog("finished window", { checkFinished: file.id });
      await qaSnap("completion");
      $("skipCompletion").click();
      await qaUntil(() => lib.settings.display.options?.showComplete === false, "save preference");
      qaLog("completion", { signal: true });
      qaClick("close");
      break;
    }
    case "progress":
      if (completionProbe) {
        qaLog("started " + job(params.id).name, { signal: true });
        break;
      }
      await qaUntil(() => $("partRows")?.children.length >= 2 && job(params.id)?.rate > 0, "active segments");
      await qaSnap("progress");
      qaClick("tab:1");
      await qaSnap("fileSpeed");
      $("fileLimit").value = "256";
      $("useLimit").click();
      await qaUntil(() => job(params.id).limit === 256, "file speed");
      qaClick("hideTab:1");
      await qaUntil(() => root.querySelector('[data-do="tab:1"]').hidden, "hide tab");
      qaClick("tab:2");
      const folderLabel = root.querySelector('[data-pane="2"] .ell');
      folderLabel.textContent = "Save To: C:\\Downloads";
      await qaSnap("fileAfter");
      $("completeDialog").click();
      await qaUntil(() => job(params.id).completion.dialog === false, "file completion");
      root.querySelector("[data-frame=tray]").click();
      await qaWait(250);
      qaLog("files tray", { checkFileTray: true });
      qaLog("progress", { signal: true });
      break;
    case "batch":
      if (params.dropBatch) {
        $("batchRows").firstElementChild.querySelector("input").click();
        await qaUntil(() => items.length === 2, "append");
        if (!items[0].checked) throw Error("lost checkbox");
        await qaSnap("collected");
        qaLog("drop", { signal: true });
        qaClick("close");
        break;
      }
      await qaUntil(
        () => items.every((it) => it.version) && $("batchRows").querySelector("img"),
        "batch preview",
      );
      await qaSnap("batch");
      $("batchRows").firstElementChild.querySelector("input").click();
      qaClick("editBatch");
      $("editName").value = "edited.zip";
      $("mini").requestSubmit();
      qaClick("uncheck");
      $("noHTML").click();
      qaClick("checkAll");

      document.querySelector(".batchOk .default").click();
      break;
  }
})().catch((err) => {
  qaLog("FAIL " + err.message + " " + err.stack);
  send("quit");
});
