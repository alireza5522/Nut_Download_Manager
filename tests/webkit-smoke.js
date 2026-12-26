// Embedded only in a ui-test binary when NUT_SMOKE is set.
(() => {
  const fail = (message) => send("smoke", {result: String(message)});
  window.addEventListener("error", (e) => fail(e.message));
  const deadline = Date.now() + 40000;
  let entered = false, submitted = false;
  const timer = setInterval(() => {
    if (Date.now() > deadline) {
      clearInterval(timer);
      fail("Timed out in " + page);
      return;
    }
    if (!started) return;
    if (params.kind === "complete") {
      clearInterval(timer);
      if (job(params.id)?.state !== "finished" || !$("completePath")?.value.endsWith("/sample.zip") ||
          !$("completeUrl")?.value.startsWith("http://127.0.0.1:") || !document.querySelector('[data-do="openWith"]'))
        return fail("Invalid completion window");
      send("smoke", {result: "PASS"});
    }
    if (params.kind !== "add") return;
    if (!entered && $("entry") && $("url").value.startsWith("http://127.0.0.1:")) {
      entered = true;
      $("entry").requestSubmit();
    }
    if (!submitted && $("fileForm") && $("size")?.textContent.includes("MB")) {
      submitted = true;
      if (!$("saveAs").value.endsWith("/sample.zip")) return fail("Invalid Unix path");
      document.querySelector("#fileForm .default").click();
    }
  }, 100);
})();
