(function () {
  "use strict";

  const $ = (id) => document.getElementById(id);
  const send = (cmd, extra) =>
    window.ipc.postMessage(JSON.stringify(Object.assign({ cmd }, extra || {})));

  const state = {
    config: null,
    profiles: [],
    selected: new Set(),
    running: false,
    statuses: {}, // dir -> {status, note}
    times: [],
  };

  const COLORS = ["#6b6f8f", "#4f86b8", "#8a6bb8", "#4e9a78", "#b8923f", "#b8587a", "#4e98a8"];
  const STATUS_TEXT = { pending: "antri", running: "jalan", ok: "terkirim", skip: "lewat", fail: "gagal" };

  // ---------- config <-> form ----------
  function readForm() {
    const num = (id, d) => {
      const v = parseInt($(id).value, 10);
      return Number.isFinite(v) ? v : d;
    };
    return Object.assign({}, state.config, {
      browser: $("browser").value,
      message: $("message").value,
      url: $("url").value.trim() || "https://claude.ai/new",
      load_wait: num("loadWait", 6),
      check_gap: num("checkGap", 3),
      max_tries: num("maxTries", 15),
      save_wait: num("saveWait", 3),
      gap_between: num("gapBetween", 2),
      close_mode: $("closeMode").value,
      hide_on_run: $("hideOnRun").checked,
      close_logged_out: $("closeLoggedOut").checked,
      selected: Array.from(state.selected),
      schedule_enabled: $("schedOn").checked,
      schedule_times: state.times.slice(),
      autostart: $("autostart").checked,
    });
  }

  function fillForm(c) {
    $("browser").value = c.browser;
    $("message").value = c.message;
    $("url").value = c.url;
    $("loadWait").value = c.load_wait;
    $("checkGap").value = c.check_gap;
    $("maxTries").value = c.max_tries;
    $("saveWait").value = c.save_wait;
    $("gapBetween").value = c.gap_between;
    $("closeMode").value = c.close_mode === "none" ? "none" : "tab";
    $("hideOnRun").checked = c.hide_on_run;
    $("closeLoggedOut").checked = c.close_logged_out !== false;
    state.selected = new Set(c.selected || []);
    $("schedOn").checked = !!c.schedule_enabled;
    $("autostart").checked = !!c.autostart;
    state.times = (c.schedule_times || []).slice();
    renderTimes();
  }

  // ---------- jadwal ----------
  const pad = (n) => String(n).padStart(2, "0");

  function renderTimes() {
    const box = $("schedList");
    box.innerHTML = "";
    state.times.forEach((t, i) => {
      const chip = document.createElement("div");
      chip.className = "chip";
      const inp = document.createElement("input");
      inp.type = "time";
      inp.value = t;
      inp.disabled = state.running;
      inp.addEventListener("change", () => {
        if (!inp.value) { inp.value = state.times[i]; return; }
        state.times[i] = inp.value;
        saveSchedule();
      });
      const x = document.createElement("button");
      x.className = "x";
      x.type = "button";
      x.title = "Hapus jam";
      x.textContent = "×";
      x.disabled = state.running;
      x.addEventListener("click", () => {
        state.times.splice(i, 1);
        saveSchedule();
      });
      chip.append(inp, x);
      box.appendChild(chip);
    });
    if (!state.times.length) {
      const e = document.createElement("span");
      e.className = "muted";
      e.textContent = "Belum ada jam.";
      box.appendChild(e);
    }
    $("schedBody").classList.toggle("off", !$("schedOn").checked);
    updateNext();
  }

  function saveSchedule() {
    state.times = Array.from(new Set(state.times)).sort();
    renderTimes();
    send("save", { config: readForm() });
  }

  function updateNext() {
    const el = $("nextRun");
    if (!$("schedOn").checked) { el.textContent = "Jadwal mati."; return; }
    if (!state.times.length) { el.textContent = "Belum ada jam."; return; }
    const now = new Date();
    let best = null;
    for (const t of state.times) {
      const [h, m] = t.split(":").map(Number);
      const d = new Date(now.getFullYear(), now.getMonth(), now.getDate(), h, m, 0, 0);
      if (d <= now) d.setDate(d.getDate() + 1);
      if (!best || d < best) best = d;
    }
    const mins = Math.round((best - now) / 60000);
    const hh = Math.floor(mins / 60), mm = mins % 60;
    const when = best.getDate() === now.getDate() ? "hari ini" : "besok";
    el.textContent = "Berikutnya: " + when + " " + pad(best.getHours()) + ":" + pad(best.getMinutes()) +
      " (" + (hh ? hh + "j " : "") + mm + "m lagi)";
  }

  // ---------- profiles ----------
  function colorFor(s) {
    let h = 0;
    for (const ch of s) h = (h * 31 + ch.charCodeAt(0)) >>> 0;
    return COLORS[h % COLORS.length];
  }

  function renderProfiles(error) {
    const box = $("profileList");
    box.innerHTML = "";
    if (error) {
      box.innerHTML = '<div class="empty err"></div>';
      box.firstChild.textContent = error;
      updateCount();
      return;
    }
    if (!state.profiles.length) {
      box.innerHTML = '<div class="empty">Tidak ada profile.</div>';
      updateCount();
      return;
    }
    for (const p of state.profiles) {
      const row = document.createElement("div");
      row.className = "p" + (state.selected.has(p.dir) ? " on" : "");
      row.dataset.dir = p.dir;

      const cb = document.createElement("input");
      cb.type = "checkbox";
      cb.checked = state.selected.has(p.dir);

      const av = document.createElement("div");
      av.className = "avatar";
      av.style.background = colorFor(p.dir + p.name);
      av.textContent = (p.name || p.dir).trim().charAt(0).toUpperCase() || "?";

      const info = document.createElement("div");
      info.className = "pinfo";
      const nm = document.createElement("div");
      nm.className = "pname";
      nm.textContent = p.name || p.dir;
      const ml = document.createElement("div");
      ml.className = "pmail" + (p.email ? "" : " none");
      ml.textContent = p.email || "tanpa email";
      info.append(nm, ml);

      const badge = document.createElement("span");
      badge.className = "badge";
      badge.dataset.badge = p.dir;

      row.append(cb, av, info, badge);
      row.addEventListener("click", (e) => {
        if (state.running) return;
        if (e.target !== cb) cb.checked = !cb.checked;
        if (cb.checked) state.selected.add(p.dir);
        else state.selected.delete(p.dir);
        row.classList.toggle("on", cb.checked);
        updateCount();
        send("save", { config: readForm() });
      });
      box.appendChild(row);
      applyBadge(p.dir);
    }
    updateCount();
  }

  function applyBadge(dir) {
    const el = document.querySelector('[data-badge="' + CSS.escape(dir) + '"]');
    if (!el) return;
    const st = state.statuses[dir];
    if (!st) { el.className = "badge"; el.textContent = ""; el.title = ""; return; }
    el.className = "badge " + st.status;
    el.textContent = st.note && st.status === "running" ? st.note : STATUS_TEXT[st.status] || st.status;
    el.title = st.note || "";
  }

  function updateCount() {
    const n = state.selected.size;
    $("selCount").textContent = n + " dipilih";
    const total = state.profiles.length;
    $("chkAll").checked = total > 0 && state.profiles.every((p) => state.selected.has(p.dir));
    $("btnStart").disabled = state.running || n === 0;
  }

  // ---------- run state ----------
  function setRunning(on) {
    state.running = on;
    $("btnStart").disabled = on || state.selected.size === 0;
    $("btnStop").disabled = !on;
    $("btnScan").disabled = on;
    $("chkAll").disabled = on;
    document.querySelectorAll("input, select").forEach((el) => {
      if (el.id !== "chkAll") el.disabled = on;
    });
    $("btnStop").disabled = !on;
    $("btnAddTime").disabled = on;
    renderTimes();
    const pill = $("pill");
    if (on) {
      pill.className = "pill run";
      pill.textContent = "Jalan";
      $("runTitle").textContent = "Sedang jalan…";
      $("runSub").textContent = "Jangan sentuh keyboard dan mouse.";
    }
  }

  function setProgress(index, total) {
    const pct = total ? Math.round((index / total) * 100) : 0;
    $("barFill").style.width = pct + "%";
    if (state.running) $("runSub").textContent = "Profile " + Math.min(index + 1, total) + " dari " + total;
  }

  function showDone(m) {
    const pill = $("pill");
    pill.className = "pill done";
    pill.textContent = m.stopped ? "Dihentikan" : "Selesai";
    $("runTitle").textContent = m.stopped ? "Dihentikan" : "Selesai";
    $("runSub").textContent = "Siap jalan lagi.";
    const s = $("summary");
    s.innerHTML = "";
    [["s-ok", m.ok + " terkirim"], ["s-skip", m.skip + " lewat"], ["s-fail", m.fail + " gagal"]].forEach(([cls, txt]) => {
      const sp = document.createElement("span");
      sp.className = cls;
      sp.textContent = txt;
      s.appendChild(sp);
    });
    if (!m.stopped) $("barFill").style.width = "100%";
  }

  // ---------- log ----------
  function addLog(level, text) {
    const box = $("logBox");
    const ln = document.createElement("div");
    ln.className = "ln " + (level || "info");
    const t = document.createElement("span");
    t.className = "t";
    t.textContent = new Date().toLocaleTimeString("id-ID", { hour12: false });
    const msg = document.createElement("span");
    msg.textContent = text;
    ln.append(t, msg);
    box.appendChild(ln);
    while (box.childElementCount > 500) box.removeChild(box.firstChild);
    box.scrollTop = box.scrollHeight;
  }

  // ---------- pesan dari Rust ----------
  window.onBackend = function (m) {
    switch (m.type) {
      case "update":
        onUpdate(m);
        break;
      case "config":
        state.config = m.config;
        fillForm(m.config);
        break;
      case "profiles":
        state.profiles = m.list || [];
        renderProfiles(m.error);
        if (m.error) addLog("error", m.error);
        else addLog("info", state.profiles.length + " profile ketemu.");
        break;
      case "state":
        setRunning(m.running);
        if (!m.running) updateCount();
        break;
      case "progress":
        setProgress(m.index, m.total);
        break;
      case "profile_status":
        state.statuses[m.dir] = { status: m.status, note: m.note };
        applyBadge(m.dir);
        break;
      case "log":
        addLog(m.level, m.text);
        break;
      case "done":
        showDone(m);
        break;
    }
  };

  // ---------- events ----------
  $("btnScan").addEventListener("click", () => {
    state.selected = new Set(); // pilih ulang otomatis (yang punya email)
    state.statuses = {};
    const cfg = readForm();
    cfg.selected = [];
    send("scan", { config: cfg });
  });

  $("browser").addEventListener("change", () => $("btnScan").click());

  $("chkAll").addEventListener("change", (e) => {
    state.selected = e.target.checked ? new Set(state.profiles.map((p) => p.dir)) : new Set();
    renderProfiles();
    send("save", { config: readForm() });
  });

  $("btnStart").addEventListener("click", () => {
    if (!state.selected.size) return;
    state.statuses = {};
    state.profiles.forEach((p) => applyBadge(p.dir));
    $("summary").innerHTML = "";
    $("barFill").style.width = "0%";
    send("start", { config: readForm() });
  });

  $("btnStop").addEventListener("click", () => {
    send("stop");
    $("runSub").textContent = "Menghentikan…";
  });

  // ----- pembaruan di dalam app -----
  let updBusy = false;
  let toastedVer = "";

  // markdown sederhana jadi teks biasa
  function cleanNotes(md) {
    return String(md || "")
      .replace(/^#{2,}\s*/gm, "")
      .replace(/^[-*]\s+/gm, "• ")
      .replace(/\*\*(.+?)\*\*/g, "$1")
      .replace(/`([^`]+)`/g, "$1")
      .trim()
      .slice(0, 1200);
  }

  // notifikasi: muncul sekali per versi baru, berisi catatan versi itu
  function showUpdateToast(ver, notes) {
    if (toastedVer === ver) return;
    toastedVer = ver;
    $("tVer").textContent = "v" + ver;
    $("tNotes").textContent = notes || "Buka Pengaturan untuk memasang.";
    $("updToast").hidden = false;
  }
  $("tLater").addEventListener("click", () => ($("updToast").hidden = true));
  $("tOpen").addEventListener("click", () => {
    $("updToast").hidden = true;
    showView("settings");
  });
  function onUpdate(m) {
    const txt = $("updText"), chk = $("btnUpdCheck"), ins = $("btnUpdInstall");
    const row = $("updProgRow"), bar = $("updProg"), dot = $("navUpdDot");
    if (m.current) $("verText").textContent = "OpenCLD v" + m.current;
    updBusy = false;
    chk.disabled = false;
    ins.disabled = false;
    row.hidden = true;
    if (m.state !== "available" && m.state !== "downloading" && m.state !== "installing") $("updNotesRow").hidden = true;
    switch (m.state) {
      case "idle":
        txt.textContent = m.repo ? "Belum dicek." : "Update otomatis tidak aktif di build ini.";
        chk.hidden = !m.repo;
        ins.hidden = true;
        if (m.repo) setTimeout(() => send("update_check", { silent: true }), 3000);
        break;
      case "norepo":
        txt.textContent = "Update otomatis tidak aktif di build ini.";
        break;
      case "checking":
        updBusy = true;
        chk.disabled = true;
        txt.textContent = "Memeriksa…";
        break;
      case "latest":
        txt.textContent = "Sudah versi terbaru.";
        ins.hidden = true;
        dot.hidden = true;
        break;
      case "available":
        txt.textContent = "Versi baru v" + m.latest + " tersedia." + (m.size ? " (" + (m.size / 1048576).toFixed(1) + " MB)" : "");
        ins.hidden = false;
        dot.hidden = false;
        {
          const notes = cleanNotes(m.notes);
          $("updNotesTitle").textContent = "Yang baru di v" + m.latest;
          $("updNotes").textContent = notes;
          $("updNotesRow").hidden = !notes;
          showUpdateToast(m.latest, notes);
        }
        addLog("info", "Versi baru v" + m.latest + " tersedia. Buka Pengaturan untuk memasang.");
        break;
      case "downloading":
        updBusy = true;
        chk.disabled = true;
        ins.disabled = true;
        row.hidden = false;
        bar.style.width = (m.pct || 0) + "%";
        txt.textContent = "Mengunduh… " + (m.pct || 0) + "%";
        break;
      case "installing":
        updBusy = true;
        chk.disabled = true;
        ins.disabled = true;
        row.hidden = false;
        bar.style.width = "100%";
        txt.textContent = "Memasang. OpenCLD akan jalan ulang sendiri…";
        break;
      case "error":
        txt.textContent = m.text || "Gagal memeriksa pembaruan.";
        break;
    }
  }
  $("btnUpdCheck").addEventListener("click", () => {
    if (!updBusy) send("update_check", { silent: false });
  });
  $("btnUpdInstall").addEventListener("click", () => {
    if (!updBusy) send("update_install");
  });

  // ----- top bar: tarik jendela, min / max / tutup ke tray -----
  (function () {
    const bar = $("topbar");
    let down = null;
    bar.addEventListener("mousedown", (e) => {
      if (e.button !== 0 || e.target.closest("[data-no-drag]")) return;
      down = { x: e.clientX, y: e.clientY };
    });
    window.addEventListener("mousemove", (e) => {
      if (!down) return;
      if (Math.hypot(e.clientX - down.x, e.clientY - down.y) > 5) {
        down = null;
        send("drag");
      }
    });
    window.addEventListener("mouseup", () => (down = null));
    bar.addEventListener("dblclick", (e) => {
      if (!e.target.closest("[data-no-drag]")) send("maximize");
    });
    $("wcMin").addEventListener("click", () => send("minimize"));
    $("wcMax").addEventListener("click", () => send("maximize"));
    $("wcClose").addEventListener("click", () => send("hide"));
  })();

  $("btnHide").addEventListener("click", () => send("hide"));
  $("btnQuit").addEventListener("click", () => send("quit"));
  $("btnClear").addEventListener("click", () => ($("logBox").innerHTML = ""));

  $("btnAddTime").addEventListener("click", () => {
    let h = (new Date().getHours() + 1) % 24;
    let t = pad(h) + ":00";
    while (state.times.includes(t)) { h = (h + 1) % 24; t = pad(h) + ":00"; }
    state.times.push(t);
    saveSchedule();
  });

  $("schedOn").addEventListener("change", () => {
    $("schedBody").classList.toggle("off", !$("schedOn").checked);
    updateNext();
    send("save", { config: readForm() });
  });

  setInterval(updateNext, 30000);

  // simpan otomatis saat pengaturan diubah
  document
    .querySelectorAll(".view input[type=text], .view input[type=number], #closeMode, #hideOnRun, #closeLoggedOut, #autostart")
    .forEach((el) => el.addEventListener("change", () => send("save", { config: readForm() })));

  // ---------- navigasi (sidebar + tombol 1-4) ----------
  const TITLES = { profiles: "Profile", sched: "Jadwal", settings: "Pengaturan", log: "Log" };
  function showView(v) {
    document.querySelectorAll(".view").forEach((el) => el.classList.toggle("active", el.id === "view-" + v));
    document.querySelectorAll(".nav-item[data-view]").forEach((el) => el.classList.toggle("active", el.dataset.view === v));
    $("viewTitle").textContent = TITLES[v];
  }
  document.querySelectorAll(".nav-item[data-view]").forEach((el) =>
    el.addEventListener("click", () => showView(el.dataset.view)));
  document.addEventListener("keydown", (e) => {
    if (e.ctrlKey || e.metaKey || e.altKey) return;
    if (/^(INPUT|SELECT|TEXTAREA)$/.test((e.target.tagName || ""))) return;
    const v = { "1": "profiles", "2": "sched", "3": "settings", "4": "log" }[e.key];
    if (v) showView(v);
  });

  // ---------- command palette (Ctrl+K) ----------
  const cmdEl = $("cmd"), cmdIn = $("cmdInput"), cmdList = $("cmdList");
  const COMMANDS = [
    { t: "Mulai kirim", k: "", run: () => $("btnStart").click() },
    { t: "Berhenti", k: "", run: () => $("btnStop").click() },
    { t: "Ke Profile", k: "1", run: () => showView("profiles") },
    { t: "Ke Jadwal", k: "2", run: () => showView("sched") },
    { t: "Ke Pengaturan", k: "3", run: () => showView("settings") },
    { t: "Ke Log", k: "4", run: () => showView("log") },
    { t: "Scan ulang profile", k: "", run: () => $("btnScan").click() },
    { t: "Pilih semua profile", k: "", run: () => { const c = $("chkAll"); if (!c.checked) c.click(); } },
    { t: "Sembunyikan ke tray", k: "", run: () => $("btnHide").click() },
    { t: "Bersihkan log", k: "", run: () => $("btnClear").click() },
  ];
  let cmdSel = 0, cmdShown = [];
  function cmdRender() {
    const q = cmdIn.value.trim().toLowerCase();
    cmdShown = COMMANDS.filter((c) => c.t.toLowerCase().includes(q));
    cmdSel = Math.min(cmdSel, Math.max(0, cmdShown.length - 1));
    cmdList.innerHTML = "";
    if (!cmdShown.length) { cmdList.innerHTML = '<div class="empty">Tidak ada hasil.</div>'; return; }
    cmdShown.forEach((c, i) => {
      const r = document.createElement("div");
      r.className = "cmd-item" + (i === cmdSel ? " sel" : "");
      const s = document.createElement("span"); s.textContent = c.t;
      r.appendChild(s);
      if (c.k) { const k = document.createElement("kbd"); k.textContent = c.k; r.appendChild(k); }
      r.addEventListener("mousemove", () => { if (cmdSel !== i) { cmdSel = i; cmdRender(); } });
      r.addEventListener("click", () => cmdRun(c));
      cmdList.appendChild(r);
    });
  }
  function cmdOpen() { cmdEl.hidden = false; cmdIn.value = ""; cmdSel = 0; cmdRender(); cmdIn.focus(); }
  function cmdClose() { cmdEl.hidden = true; }
  function cmdRun(c) { cmdClose(); c.run(); }
  cmdIn.addEventListener("input", () => { cmdSel = 0; cmdRender(); });
  cmdIn.addEventListener("keydown", (e) => {
    if (e.key === "ArrowDown") { e.preventDefault(); cmdSel = (cmdSel + 1) % Math.max(1, cmdShown.length); cmdRender(); }
    else if (e.key === "ArrowUp") { e.preventDefault(); cmdSel = (cmdSel - 1 + cmdShown.length) % Math.max(1, cmdShown.length); cmdRender(); }
    else if (e.key === "Enter") { e.preventDefault(); if (cmdShown[cmdSel]) cmdRun(cmdShown[cmdSel]); }
  });
  cmdEl.addEventListener("mousedown", (e) => { if (e.target === cmdEl) cmdClose(); });
  $("btnCmd").addEventListener("click", cmdOpen);
  document.addEventListener("keydown", (e) => {
    if ((e.ctrlKey || e.metaKey) && e.key.toLowerCase() === "k") { e.preventDefault(); cmdEl.hidden ? cmdOpen() : cmdClose(); }
    else if (e.key === "Escape" && !cmdEl.hidden) cmdClose();
  });

  addLog("info", "Siap.");
  send("init");
})();
