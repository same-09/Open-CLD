(function () {
  "use strict";
  const $ = (id) => document.getElementById(id);
  const send = (cmd, extra) =>
    window.ipc.postMessage(JSON.stringify(Object.assign({ cmd }, extra || {})));

  const STEPS = ["copy", "shortcut", "register"];
  let warns = [];
  let launchAfter = true;
  let doneCount = 0;

  function show(id) {
    document.querySelectorAll(".page").forEach((p) => p.classList.toggle("active", p.id === id));
  }

  function resetSteps() {
    doneCount = 0;
    warns = [];
    $("progFill").style.width = "0%";
    STEPS.forEach((s) => ($("st-" + s).className = "step"));
  }

  function setStep(id, state) {
    const el = $("st-" + id);
    if (!el) return;
    el.className = "step " + state;
    if (state === "ok") {
      doneCount += 1;
      $("progFill").style.width = Math.round((doneCount / STEPS.length) * 100) + "%";
    }
  }

  function finish() {
    const box = $("warnBox");
    if (warns.length) {
      box.hidden = false;
      box.textContent = warns.join(" ");
    } else {
      box.hidden = true;
    }
    $("btnLaunch").hidden = false;
    show("pg-done");
    if (launchAfter && !warns.length) setTimeout(() => send("launch"), 1100);
  }

  function fail(text) {
    $("failText").textContent = text || "Terjadi kesalahan.";
    show("pg-fail");
  }

  window.onBackend = function (m) {
    switch (m.type) {
      case "info":
        $("dirText").textContent = m.dir;
        $("ver").textContent = "v" + m.version;
        if (m.update) {
          $("ttl").textContent = "Perbarui OpenCLD";
          $("lead").textContent = "OpenCLD sudah terpasang. Tekan Perbarui untuk menimpa dengan versi ini.";
          $("btnInstall").textContent = "Perbarui";
        }
        break;
      case "step":
        setStep(m.id, m.state);
        break;
      case "warn":
        warns.push(m.text);
        break;
      case "done":
        setTimeout(finish, 350);
        break;
      case "error":
        fail(m.text);
        break;
    }
  };

  function install() {
    launchAfter = $("optLaunch").checked;
    resetSteps();
    show("pg-run");
    send("install", {
      opts: {
        desktop: $("optDesktop").checked,
        menu: $("optMenu").checked,
        autostart: $("optAuto").checked,
      },
    });
  }

  $("btnInstall").addEventListener("click", install);
  $("btnRetry").addEventListener("click", install);
  $("btnPortable").addEventListener("click", () => send("portable"));
  $("btnLaunch").addEventListener("click", () => send("launch"));
  $("btnClose").addEventListener("click", () => send("close"));
  $("btnFailClose").addEventListener("click", () => send("close"));

  // top bar: tarik jendela, minimize, tutup
  (function () {
    let down = null;
    $("dragstrip").addEventListener("mousedown", (e) => {
      if (e.button === 0) down = { x: e.clientX, y: e.clientY };
    });
    window.addEventListener("mousemove", (e) => {
      if (!down) return;
      if (Math.hypot(e.clientX - down.x, e.clientY - down.y) > 5) {
        down = null;
        send("drag");
      }
    });
    window.addEventListener("mouseup", () => (down = null));
    $("wcMin").addEventListener("click", () => send("minimize"));
    $("wcClose").addEventListener("click", () => send("close"));
  })();

  send("init");
})();
