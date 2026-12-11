/* Overlay de capture — logique adaptée de la maquette, câblée aux commandes Tauri. */
(function () {
  const invoke = window.__TAURI__.core.invoke;

  const overlay = document.getElementById("overlay");
  const veil = document.getElementById("veil");
  const sel = document.getElementById("selection");
  const sizeTag = document.getElementById("sizeTag");
  const toolbar = document.getElementById("toolbar");
  const hint = document.getElementById("hint");
  const flash = document.getElementById("flash");
  const okMsg = document.getElementById("capturedMsg");
  const winPanel = document.getElementById("winPanel");
  const winList = document.getElementById("winList");
  const lastShot = document.getElementById("lastShot");

  let mode = "selection";
  let detect = true;
  let rect = null;
  let dragging = null;
  let windows = []; // fenêtres réelles (list_windows) : {id,title,app,bounds}
  let targetedWindowId = null;

  const dashSvg = document.createElementNS("http://www.w3.org/2000/svg", "svg");
  dashSvg.id = "dashSvg";
  const dashRect = document.createElementNS("http://www.w3.org/2000/svg", "rect");
  dashRect.setAttribute("fill", "none");
  dashRect.setAttribute("stroke", "#1c1c1e");
  dashRect.setAttribute("stroke-width", "1.5");
  dashRect.setAttribute("stroke-dasharray", "14 10");
  dashSvg.appendChild(dashRect);
  overlay.appendChild(dashSvg);

  function clampRect(r) {
    r.w = Math.max(20, r.w); r.h = Math.max(20, r.h);
    r.x = Math.max(0, Math.min(r.x, overlay.clientWidth - r.w));
    r.y = Math.max(0, Math.min(r.y, overlay.clientHeight - r.h));
  }

  function render() {
    if (!rect) { hideAll(); return; }
    const { x, y, w, h } = rect;
    veil.style.left = x + "px"; veil.style.top = y + "px";
    veil.style.width = w + "px"; veil.style.height = h + "px";
    sel.style.display = "block";
    sel.style.left = x + "px"; sel.style.top = y + "px";
    sel.style.width = w + "px"; sel.style.height = h + "px";
    dashRect.setAttribute("x", x); dashRect.setAttribute("y", y);
    dashRect.setAttribute("width", w); dashRect.setAttribute("height", h);

    sizeTag.style.display = "block";
    sizeTag.textContent = Math.round(w) + " × " + Math.round(h) + " px";
    const tagW = sizeTag.offsetWidth;
    let tagX = x + w / 2 - tagW / 2;
    tagX = Math.max(8, Math.min(tagX, overlay.clientWidth - tagW - 8));
    let tagY = y + h + 44;
    if (tagY + 24 > overlay.clientHeight) tagY = y - 30;
    sizeTag.style.left = tagX + "px"; sizeTag.style.top = tagY + "px";

    const tbW = toolbar.offsetWidth || 480;
    let tbX = x + w / 2 - tbW / 2;
    tbX = Math.max(8, Math.min(tbX, overlay.clientWidth - tbW - 8));
    let tbY = y + h + 10;
    if (tbY + 40 > overlay.clientHeight) tbY = y - 44;
    toolbar.style.display = "flex";
    toolbar.style.left = tbX + "px"; toolbar.style.top = tbY + "px";
    hint.style.display = "none";
  }

  function hideAll() {
    sel.style.display = "none";
    toolbar.style.display = "none";
    sizeTag.style.display = "none";
    dashRect.setAttribute("width", 0); dashRect.setAttribute("height", 0);
    veil.style.width = "0"; veil.style.height = "0";
    hint.style.display = "block";
  }

  const SNAP = 14;
  function windowRects() {
    return windows
      .map((w) => {
        const b = w.bounds;
        return {
          x: Math.max(0, b.x), y: Math.max(0, b.y),
          w: Math.min(b.width, overlay.clientWidth), h: Math.min(b.height, overlay.clientHeight),
        };
      })
      .filter((t) => t.w > 0 && t.h > 0);
  }
  function snap(v, targets) {
    if (!detect) return v;
    let best = v, d = SNAP + 1;
    targets.forEach((t) => { const dd = Math.abs(t - v); if (dd < d) { d = dd; best = t; } });
    return d <= SNAP ? best : v;
  }
  function snapRect(r) {
    if (!detect) return r;
    const ts = windowRects();
    const xs = [0, overlay.clientWidth], ys = [0, overlay.clientHeight];
    ts.forEach((t) => { xs.push(t.x, t.x + t.w); ys.push(t.y, t.y + t.h); });
    const x1 = snap(r.x, xs), y1 = snap(r.y, ys);
    const x2 = snap(r.x + r.w, xs), y2 = snap(r.y + r.h, ys);
    return { x: x1, y: y1, w: Math.max(20, x2 - x1), h: Math.max(20, y2 - y1) };
  }

  function pos(e) {
    const r = overlay.getBoundingClientRect();
    return { x: e.clientX - r.left, y: e.clientY - r.top };
  }

  function down(e) {
    if (mode !== "selection") return;
    if (e.target.closest("#toolbar") || e.target.closest("#winPanel")) return;
    const p = pos(e);
    dragging = { kind: "new", sx: p.x, sy: p.y };
    rect = { x: p.x, y: p.y, w: 0, h: 0 };
    render();
  }

  function move(e) {
    if (!dragging || !rect) return;
    const p = pos(e);
    if (dragging.kind === "new") {
      rect.x = Math.min(dragging.sx, p.x); rect.y = Math.min(dragging.sy, p.y);
      rect.w = Math.abs(p.x - dragging.sx); rect.h = Math.abs(p.y - dragging.sy);
      if (rect.w > 8 && rect.h > 8) rect = snapRect(rect);
      if (rect.w > 4 || rect.h > 4) render();
    } else if (dragging.kind === "move") {
      rect.x = p.x - dragging.dx; rect.y = p.y - dragging.dy;
      clampRect(rect); render();
    } else if (dragging.kind === "resize") {
      const hd = dragging.hd;
      let x1 = rect.x, y1 = rect.y, x2 = rect.x + rect.w, y2 = rect.y + rect.h;
      if (hd.includes("w")) x1 = p.x;
      if (hd.includes("e")) x2 = p.x;
      if (hd.includes("n")) y1 = p.y;
      if (hd.includes("s")) y2 = p.y;
      rect = { x: Math.min(x1, x2), y: Math.min(y1, y2), w: Math.abs(x2 - x1), h: Math.abs(y2 - y1) };
      rect = snapRect(rect);
      clampRect(rect); render();
    }
  }

  function up() {
    if (dragging && dragging.kind === "new" && rect && rect.w < 8 && rect.h < 8) {
      rect = null; hideAll();
    }
    dragging = null;
  }

  overlay.addEventListener("mousedown", down);
  window.addEventListener("mousemove", move);
  window.addEventListener("mouseup", up);

  sel.addEventListener("mousedown", (e) => {
    if (mode !== "selection" || !rect) return;
    const p = pos(e);
    dragging = { kind: "move", dx: p.x - rect.x, dy: p.y - rect.y };
  });

  overlay.addEventListener("mousedown", (e) => {
    if (mode !== "selection" || !rect) return;
    if (e.target.closest("#toolbar") || e.target.closest("#selection") || e.target.closest("#winPanel")) return;
    const p = pos(e);
    const nearX = p.x >= rect.x - 12 && p.x <= rect.x + rect.w + 12;
    const nearY = p.y >= rect.y - 12 && p.y <= rect.y + rect.h + 12;
    const onBorder = nearX && nearY &&
      (p.x <= rect.x + 12 || p.x >= rect.x + rect.w - 12 || p.y <= rect.y + 12 || p.y >= rect.y + rect.h - 12);
    if (onBorder) {
      let hd = "";
      if (p.x <= rect.x + 12) hd += "w"; else if (p.x >= rect.x + rect.w - 12) hd += "e";
      if (p.y <= rect.y + 12) hd += "n"; else if (p.y >= rect.y + rect.h - 12) hd += "s";
      e.stopPropagation();
      dragging = { kind: "resize", hd };
    }
  }, true);

  const btnSel = document.getElementById("modeSel");
  const btnWin = document.getElementById("modeWin");
  const btnFull = document.getElementById("modeFull");

  function setMode(m) {
    mode = m;
    targetedWindowId = null;
    btnSel.classList.toggle("active", m === "selection");
    btnWin.classList.toggle("active", m === "window");
    btnFull.classList.toggle("active", m === "full");
    winPanel.style.display = m === "window" ? "block" : "none";
    if (m !== "selection") { rect = null; hideAll(); }
    if (m === "full") {
      rect = { x: 0, y: 0, w: overlay.clientWidth, h: overlay.clientHeight };
      render();
      sel.style.cursor = "default";
    } else {
      sel.style.cursor = "move";
    }
    hint.textContent = m === "selection"
      ? "Glissez pour délimiter la zone · tirez un bord pointillé pour redimensionner · la détection des zones aligne la sélection sur les fenêtres"
      : m === "window"
        ? "Cliquez sur une fenêtre dans la liste pour la cibler, puis Capturer"
        : "Zone : écran entier · cliquez sur Capturer";
    if (m === "window") loadWindows();
  }
  btnSel.onclick = () => setMode("selection");
  btnWin.onclick = () => setMode("window");
  btnFull.onclick = () => setMode("full");

  async function loadWindows() {
    try {
      windows = await invoke("list_windows");
    } catch (e) {
      windows = [];
      hint.textContent = "list_windows indisponible : " + e;
      return;
    }
    winList.innerHTML = "";
    windows.forEach((w) => {
      const row = document.createElement("div");
      row.className = "win-row";
      row.textContent = `${w.app} — ${w.title} (id ${w.id})`;
      row.onclick = () => {
        winList.querySelectorAll(".win-row").forEach((r) => r.classList.remove("targeted"));
        row.classList.add("targeted");
        targetedWindowId = w.id;
        const b = w.bounds;
        rect = {
          x: Math.max(0, Math.min(b.x, overlay.clientWidth - 20)),
          y: Math.max(0, Math.min(b.y, overlay.clientHeight - 20)),
          w: Math.min(b.width, overlay.clientWidth),
          h: Math.min(b.height, overlay.clientHeight),
        };
        clampRect(rect); render();
      };
      winList.appendChild(row);
    });
  }

  const detectBtn = document.getElementById("detectBtn");
  detectBtn.onclick = () => {
    detect = !detect;
    detectBtn.classList.toggle("on", detect);
  };

  async function cancelAndHide() {
    rect = null; targetedWindowId = null;
    setMode("selection"); hideAll();
    try { await invoke("hide_overlay"); } catch { }
  }
  document.getElementById("cancelBtn").onclick = cancelAndHide;
  window.addEventListener("keydown", (e) => { if (e.key === "Escape") cancelAndHide(); });

  document.getElementById("captureBtn").onclick = async () => {
    try {
      let reply;
      if (mode === "full") {
        reply = await invoke("capture_full");
      } else if (mode === "window" && targetedWindowId != null) {
        reply = await invoke("capture_window", { windowId: targetedWindowId });
      } else if (rect) {
        reply = await invoke("capture_region", {
          x: Math.round(rect.x), y: Math.round(rect.y),
          width: Math.round(rect.w), height: Math.round(rect.h),
        });
      } else {
        return;
      }
      flash.classList.add("go");
      requestAnimationFrame(() => requestAnimationFrame(() => flash.classList.remove("go")));
      okMsg.textContent = "✓ Capture effectuée : " + reply.file_path;
      okMsg.style.display = "block";
      lastShot.src = "data:image/png;base64," + reply.image_data;
      lastShot.style.display = "block";
      setTimeout(() => { okMsg.style.display = "none"; }, 2600);
    } catch (e) {
      okMsg.textContent = "Erreur : " + e;
      okMsg.style.color = "#ff6b6b";
      okMsg.style.display = "block";
      setTimeout(() => { okMsg.style.display = "none"; okMsg.style.color = "#7ee787"; }, 2600);
    }
  };

  window.addEventListener("resize", () => { if (rect) render(); });

  (async () => {
    try {
      const bg = await invoke("get_background");
      if (bg) {
        document.getElementById("desktop").style.backgroundImage =
          "url(data:image/png;base64," + bg + ")";
        document.getElementById("desktop").style.backgroundSize = "cover";
      }
    } catch { }
    setMode("selection");
    loadWindows();
  })();
})();
