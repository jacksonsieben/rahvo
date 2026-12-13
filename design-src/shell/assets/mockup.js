/*
 * Mockup scaffolding: icons, the shared navigation, theme and notes toggles,
 * and fake navigation between screens. Not app code.
 *
 * Load it in <head> without defer: the theme is applied before first paint.
 */
(function () {
  "use strict";

  var root = document.documentElement;
  var THEME_KEY = "rahvo-mock-theme";
  var NOTES_KEY = "rahvo-mock-notes";
  var DIR_KEY = "rahvo-mock-dir";

  /* Storage can throw (a sandboxed iframe without allow-same-origin raises a
     SecurityError on any access). Every read and write goes through these;
     on failure the defaults apply: direction A, system theme, notes on. */
  function load(k) { try { return window.localStorage.getItem(k); } catch (e) { return null; } }
  function save(k, v) { try { if (v == null) window.localStorage.removeItem(k); else window.localStorage.setItem(k, v); } catch (e) {} }

  /* Direction: ?d=a|b in the URL, else the last one picked, else A.
     A page can pin one with <html data-force-dir="b">. The stylesheets for
     both directions are linked in each page and scoped by <html data-dir>,
     so the page is styled (as A) even if this script never runs. */
  var q = null;
  try { q = new URLSearchParams(location.search).get("d"); } catch (e) {}
  var stored = load(DIR_KEY);
  var dir = root.getAttribute("data-force-dir") ||
    (q === "a" || q === "b" ? q : stored === "b" ? "b" : "a");
  root.setAttribute("data-dir", dir);
  window.rahvoDir = dir;

  function applyTheme(t) {
    if (t === "light" || t === "dark") root.setAttribute("data-theme", t);
    else root.removeAttribute("data-theme");
  }
  var qt = null;
  try { qt = new URLSearchParams(location.search).get("t"); } catch (e) {}
  applyTheme(qt === "light" || qt === "dark" ? qt : load(THEME_KEY));
  if (load(NOTES_KEY) === "off") root.classList.add("no-notes");

  /* ---------------------------------------------------------------- icons
   * 24×24, 1.75 stroke, round caps. Drawn for Rahvo; replace freely. */
  var I = {
    month:   '<path d="M4 6.5h16M4 11h11M4 15.5h7M4 20h3.5"/><circle cx="18.5" cy="17.5" r="2.5"/>',
    txs:     '<path d="M7 7h13M7 12h13M7 17h13"/><circle cx="3.5" cy="7" r=".6" fill="currentColor"/><circle cx="3.5" cy="12" r=".6" fill="currentColor"/><circle cx="3.5" cy="17" r=".6" fill="currentColor"/>',
    review:  '<path d="M4 8h13l-3.5-3.5M20 16H7l3.5 3.5"/>',
    accounts:'<path d="M3 9.5 12 4l9 5.5M5 10v8M9.7 10v8M14.3 10v8M19 10v8M3 20.5h18"/>',
    settings:'<circle cx="12" cy="12" r="3"/><path d="M12 2.8v2.4M12 18.8v2.4M2.8 12h2.4M18.8 12h2.4M5.5 5.5l1.7 1.7M16.8 16.8l1.7 1.7M5.5 18.5l1.7-1.7M16.8 7.2l1.7-1.7"/>',
    chevron: '<path d="m9 6 6 6-6 6"/>',
    back:    '<path d="m15 6-6 6 6 6"/>',
    plus:    '<path d="M12 5v14M5 12h14"/>',
    search:  '<circle cx="11" cy="11" r="6.5"/><path d="m16 16 4.5 4.5"/>',
    eye:     '<path d="M2.5 12S6 5.5 12 5.5 21.5 12 21.5 12 18 18.5 12 18.5 2.5 12 2.5 12Z"/><circle cx="12" cy="12" r="2.8"/>',
    server:  '<rect x="3.5" y="4" width="17" height="7" rx="2"/><rect x="3.5" y="13" width="17" height="7" rx="2"/><path d="M7.5 7.5h.01M7.5 16.5h.01"/>',
    info:    '<circle cx="12" cy="12" r="9"/><path d="M12 11v5.5M12 7.6v.01"/>',
    check:   '<path d="m5 12.5 4.5 4.5L19 7.5"/>',
    lock:    '<rect x="4.5" y="10.5" width="15" height="10" rx="2"/><path d="M8 10.5V7.5a4 4 0 0 1 8 0v3"/>',
    pen:     '<path d="M4 20h4L19 9l-4-4L4 16v4ZM13.5 6.5l4 4"/>',
    logout:  '<path d="M14 4h4.5A1.5 1.5 0 0 1 20 5.5v13a1.5 1.5 0 0 1-1.5 1.5H14M10 16l-4-4 4-4M6 12h10"/>',
    users:   '<circle cx="9" cy="8.5" r="3.5"/><path d="M2.5 19.5c.8-3.2 3.4-5 6.5-5s5.7 1.8 6.5 5M16 5.2a3.5 3.5 0 0 1 0 6.6M18 14.8c1.8.7 3 2.4 3.5 4.7"/>',
    globe:   '<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3c2.5 2.6 3.7 5.6 3.7 9s-1.2 6.4-3.7 9c-2.5-2.6-3.7-5.6-3.7-9S9.5 5.6 12 3Z"/>',
    sun:     '<circle cx="12" cy="12" r="4"/><path d="M12 2.5v2M12 19.5v2M2.5 12h2M19.5 12h2M5.3 5.3l1.4 1.4M17.3 17.3l1.4 1.4M5.3 18.7l1.4-1.4M17.3 6.7l1.4-1.4"/>',
    sync:    '<path d="M20 11a8 8 0 0 0-14.3-4.3L4 8.5M4 4v4.5h4.5M4 13a8 8 0 0 0 14.3 4.3l1.7-1.8M20 20v-4.5h-4.5"/>',
    hand:    '<path d="M4 20h16M6 16.5V10M10 16.5V10M14 16.5V10M18 16.5V10M4 8l8-4 8 4"/>',
    key:     '<circle cx="8" cy="15" r="4"/><path d="m11 12 8.5-8.5M16 7l2.5 2.5M14 9l2 2"/>'
  };
  function icon(name, cls) {
    if (dir === "b" && window.rahvoDM && window.rahvoDM.hasIcon(name)) {
      return window.rahvoDM.icon(name, { height: "18px", tint: true }).replace('class="dm"', 'class="dm dm-icon' + (cls ? " " + cls : "") + '"');
    }
    return '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"' +
      (cls ? ' class="' + cls + '"' : "") + ">" + I[name] + "</svg>";
  }
  window.rahvoIcon = icon;

  var MARK =
    '<svg class="logo__mark" viewBox="0 0 32 32" aria-hidden="true">' +
    '<rect width="32" height="32" rx="9" fill="var(--brand)"/>' +
    '<path d="M7 12.5c3.2 0 4.3-3.5 9-3.5s5.8 3.5 9 3.5M7 19c3.2 0 4.3-3.5 9-3.5s5.8 3.5 9 3.5" fill="none" stroke="var(--brand-ink)" stroke-width="2.6" stroke-linecap="round"/>' +
    '<circle cx="25" cy="23.5" r="1.9" fill="var(--brand-ink)"/></svg>';
  /* The chosen logo: the waves of option 3 on a dark tile, with the current
     wordmark. as = "a-old" / "b-old" draws the earlier logos (discarded
     options on Foundations). */
  function chosenTile(size) {
    var pad = size <= 20 ? 1 : Math.round(size * 0.16);
    return '<span class="lg-chosen" style="width:' + size + "px;height:" + size + "px;padding:" + pad + "px;border-radius:" + Math.round(size * 0.24) + 'px">' +
      '<span class="lg-chosen__in">' + wavesSvg() + "</span></span>";
  }
  function wavesSvg() {
    var body = "", dm = window.rahvoDM, rows = LOGOS.waves.rows;
    rows.forEach(function (r, y) { r.split("").forEach(function (ch, x) {
      if (LEGEND[ch]) body += dm.cell(LEGEND[ch][0], x, y, LEGEND[ch][1]);
    }); });
    return '<svg class="dm" viewBox="0 0 ' + rows[0].length + " " + rows.length + '" aria-hidden="true">' + body + "</svg>";
  }
  window.rahvoChosenTile = chosenTile;
  window.rahvoLogo = function (big, as) {
    if (as === "b-old") {
      return '<span class="logo' + (big ? " logo--lg" : "") + '" role="img" aria-label="Rahvo">' +
        window.rahvoDM.svg("RAHVO", { shape: "perglyph", height: big ? "36px" : "20px" }) + "</span>";
    }
    if (as === "a-old") return '<span class="logo' + (big ? " logo--lg" : "") + '">' + MARK + '<span class="logo__word">rahvo</span></span>';
    return '<span class="logo' + (big ? " logo--lg" : "") + '" role="img" aria-label="Rahvo">' + chosenTile(big ? 48 : 32) +
      '<span class="logo__word logo__word--dm">' + window.rahvoDM.svg("RAHVO", { shape: "perglyph", height: big ? "36px" : "20px" }) + "</span></span>";
  };

  /* ---------------------------------------------------------- logo options
   * The current logo and three new candidates, compared on Foundations. Each
   * is drawn once and coloured by --m1, --m2, --m3 (set per direction and
   * per background in the sheets), so the same shapes show in both. */
  var LOGOS = {
    current: { name: "Current", note: "Direction A: a tile with two waves and a point. Direction B: the five letters in the matrix, one shape each." },
    cascade: { name: "Cascade", note: "The month in four rows of the matrix: ● money in, ■ fixed costs, ▲ spending, and the ◗ half-moon that is left: free now.",
      rows: ["ccccc", "sss..", "...t.", "....h"] },
    waves:   { name: "Waves", note: "The current mark in the matrix: the same two waves and the point, drawn in dots. The waves are ink, the point is the one colour: yellow, what is left.",
      rows: [".oo..oo..", "o..oo..oo", ".........", ".oo..oo..", "o..oo..oo", ".........", ".......y."] },
    dial:    { name: "Dial", note: "The month as a dial of dots, read clockwise from the top: ink for the days gone, a yellow arc for what is left. A round mark, simple at any size.",
      dial: true },
    horizon: { name: "Horizon", note: "The yellow half-moon of 'free now', drawn large in dots, rising over two lines of bars. Calm, and it reads as one shape from afar.",
      rows: ["...yyy...", "..yyyyy..", ".yyyyyyy.", "yyyyyyyyy", "bbbbbbbbb", ".........", "..bbbbb.."] }
  };
  /* Logo legend: a character is a shape and a fill. Ink takes the colour of
     the text around it (light on the app tile). */
  var LEGEND = { o: ["circle", "var(--ink)"], y: ["circle", "var(--c-yellow)"], b: ["bar", "var(--ink)"],
                 h: ["half", "var(--c-yellow)"] };
  function dialRows() {
    var rows = [], n = 9, c = 4;
    for (var y = 0; y < n; y++) {
      var r = "";
      for (var x = 0; x < n; x++) {
        var d = Math.sqrt((x - c) * (x - c) + (y - c) * (y - c));
        if (d < 3.4 || d > 4.5) { r += "."; continue; }
        var a = (Math.atan2(x - c, c - y) + 2 * Math.PI) % (2 * Math.PI) / (2 * Math.PI);
        r += a > 0.72 ? "y" : "o";
      }
      rows.push(r);
    }
    return rows;
  }
  function logoMark(id) {
    var o = LOGOS[id], dm = window.rahvoDM, svg;
    if (o.rows && id !== "cascade" || o.dial) {
      var rows = o.dial ? dialRows() : o.rows, body = "";
      rows.forEach(function (r, y) { r.split("").forEach(function (ch, x) {
        if (LEGEND[ch]) body += dm.cell(LEGEND[ch][0], x, y, LEGEND[ch][1]);
      }); });
      svg = '<svg class="dm" viewBox="0 0 ' + rows[0].length + " " + rows.length + '" aria-hidden="true">' + body + "</svg>";
    } else {
      svg = dm.bitmap(o.rows, { tint: true, height: "100%" });
    }
    return '<span class="lg-mark lg-mark--dm">' + svg + "</span>";
  }
  function logoOption(id) {
    var o = LOGOS[id];
    if (id === "current") {
      return '<figure class="lg-opt"><div class="lg-opt__row">' +
        '<span class="lg-opt__lockup lg-cur-a">' + window.rahvoLogo(true, "a-old") + "</span>" +
        '<span class="lg-opt__lockup">' + window.rahvoLogo(true, "b-old") + "</span>" +
        '</div><figcaption><b>1 · ' + o.name + "</b> " + o.note + "</figcaption></figure>";
    }
    var n = { cascade: 2, waves: 3, dial: 4, horizon: 5 }[id];
    return '<figure class="lg-opt"><div class="lg-opt__row">' +
      '<span class="lg-tile">' + logoMark(id) + "</span>" +
      '<span class="lg-fav">' + logoMark(id) + "</span>" +
      '<span class="lg-opt__lockup lg-lockup">' + logoMark(id) + '<span class="lg-word">rahvo</span></span>' +
      '</div><figcaption><b>' + n + " · " + o.name + "</b> " + o.note + "</figcaption></figure>";
  }
  window.rahvoLogoOption = logoOption;

  /* ------------------------------------------------------------ navigation */
  var PLACES = [
    { id: "month",        href: "month.html",        label: "Month",        icon: "month" },
    { id: "transactions", href: "transactions.html", label: "Transactions", icon: "txs" },
    { id: "review",       href: "review.html",       label: "Review",       icon: "review" },
    { id: "accounts",     href: "accounts.html",     label: "Accounts",     icon: "accounts" },
    { id: "settings",     href: "settings.html",     label: "Settings",     icon: "settings" }
  ];

  function buildNav(page, reviewCount) {
    var html = '<nav class="nav" aria-label="Main">' +
      '<a class="nav__logo" href="month.html" aria-label="Rahvo, the month">' + window.rahvoLogo() + "</a>";
    PLACES.forEach(function (p) {
      if (p.id === "settings") html += '<span class="nav__spacer"></span>';
      var badge = p.id === "review" && reviewCount > 0
        ? '<span class="badge" aria-label="' + reviewCount + ' to review">' + reviewCount + "</span>" : "";
      var count = p.id === "review" && reviewCount > 0 ? '<span class="badge nav__count">' + reviewCount + "</span>" : "";
      html += '<a class="nav__item nav__item--' + p.id + '" href="' + p.href + '"' +
        (p.id === page ? ' aria-current="page"' : "") + ">" +
        '<span class="nav__icon">' + icon(p.icon) + badge + "</span>" +
        "<span>" + p.label + "</span>" + count + "</a>";
    });
    html += '<div class="nav__user"><span class="avatar">A</span><span class="grow"><b>Alex</b><br><span class="muted">Admin</span></span></div>';
    return html + "</nav>";
  }

  function mockBar() {
    var bar = document.createElement("div");
    bar.className = "mock";
    bar.innerHTML =
      '<a href="index.html" title="All screens">☰ Screens</a>' +
      '<button type="button" data-mock="dir" title="Switch design direction">' + (dir === "b" ? "B · Piste" : "A · Vuo") + "</button>" +
      '<button type="button" data-mock="theme" title="Theme: system → light → dark"></button>' +
      '<button type="button" data-mock="notes" title="Show design notes">Notes</button>';
    document.body.appendChild(bar);
    var themeBtn = bar.querySelector('[data-mock="theme"]');
    var notesBtn = bar.querySelector('[data-mock="notes"]');
    var dirBtn = bar.querySelector('[data-mock="dir"]');
    if (root.getAttribute("data-force-dir")) dirBtn.remove();
    else dirBtn.addEventListener("click", function () {
      var next = dir === "b" ? "a" : "b";
      save(DIR_KEY, next);
      location.search = "?d=" + next;
    });
    function label() {
      var t = root.getAttribute("data-theme") || "system";
      themeBtn.textContent = t === "dark" ? "Theme: dark" : t === "light" ? "Theme: light" : "Theme: system";
      notesBtn.setAttribute("aria-pressed", root.classList.contains("no-notes") ? "false" : "true");
    }
    themeBtn.addEventListener("click", function () {
      var t = root.getAttribute("data-theme") || "system";
      var next = t === "system" ? "light" : t === "light" ? "dark" : "system";
      save(THEME_KEY, next === "system" ? null : next);
      applyTheme(next);
      syncThemeRadios();
      label();
    });
    notesBtn.addEventListener("click", function () {
      root.classList.toggle("no-notes");
      save(NOTES_KEY, root.classList.contains("no-notes") ? "off" : "on");
      label();
    });
    label();
  }

  /* Empty-state art for B. Letters pick the shape (see dotmatrix.js), and
     each shape has its colour: s blue, c green, d red, t orange, h yellow,
     b ink, v blue, q orange, r green. */
  var ART = {
    bank: ["000000h000000","0000ttttt0000","00ttttttttt00","0000000000000","00v0v0c0v0v00","00v0v000v0v00","00v0v0s0v0v00","0bbbbbbbbbbb0"],
    list: ["c0bbbbbbbbb00","0000000000000","s0bbbbbbb0000","0000000000000","t0bbbbbbbbbb0","0000000000000","h0bbbbb000000"],
    pair: ["sss0000000ccc","sss000d000ccc","sss0000d00ccc","000bbbbbbt000","sss0000d00ccc","sss000d000ccc","sss0000000ccc"],
    month:["ccccccccccccc","0000000000000","sssssssss0000","0000000000000","tttttt0000000","0000000000000","hhh0000000000"]
  };

  /* The cascade as a chart in B: one row of cells per step, coloured by its
     shape. data-dm-cascade="in:24 fixed:11 spent:8" (cells lit of 24); with
     no values the rows are drawn unlit, as the screen before any bank. */
  var CASCADE = [
    { k: "in",    label: "In",        shape: "c" },
    { k: "fixed", label: "Fixed",     shape: "s" },
    { k: "spent", label: "Spending",  shape: "t" },
    { k: "free",  label: "Free now",  shape: "h" }
  ];
  function renderCascade(el) {
    var cols = +(el.dataset.cols || 24), vals = {};
    (el.dataset.dmCascade || "").split(/\s+/).forEach(function (p) { var kv = p.split(":"); if (kv[1]) vals[kv[0]] = +kv[1]; });
    var empty = !Object.keys(vals).length;
    if (!empty) vals.free = Math.max(0, (vals["in"] || 0) - (vals.fixed || 0) - (vals.spent || 0));
    el.innerHTML = CASCADE.map(function (r, i) {
      var lit = empty ? 0 : (vals[r.k] || 0);
      var start = 0;
      if (!empty && r.k === "spent") start = vals.fixed || 0;
      if (!empty && r.k === "free") start = (vals.fixed || 0) + (vals.spent || 0);
      var row = "";
      for (var x = 0; x < cols; x++) row += x >= start && x < start + lit ? r.shape : "0";
      var svg = window.rahvoDM.bitmap([row], { tint: true, ghost: true, ghostShape: { c: "circle", s: "square", t: "triangle", h: "half" }[r.shape], ghostOpacity: ".16", height: "14px" });
      return '<div class="dmc__row"><span class="dmc__label">' + r.label + "</span>" + svg.replace('class="dm"', 'class="dm dmc__bar" preserveAspectRatio="xMinYMid meet"') +
        '<span class="dmc__val">' + (el.dataset["v" + i] || "—") + "</span></div>";
    }).join("");
  }

  /* Dividers in B: a strip of every shape in its colour. */
  function renderRule(el) {
    var seq = el.dataset.dmRule || "scdthbqrv", row = "";
    for (var x = 0; x < 72; x++) row += seq[x % seq.length];
    el.innerHTML = window.rahvoDM.bitmap([row], { tint: true, height: "10px" });
  }

  /* Amounts. en-IE grouping in the mockups; the app follows the user's locale. */
  function renderFigure(el) {
    var raw = el.getAttribute("data-amount");
    var cur = el.getAttribute("data-cur") || "€";
    var label, sign = "", intPart = "—", dec = "";
    if (raw === "" || raw === null) {
      label = "no value yet";
      el.classList.add("figure--empty");
    } else {
      var n = parseFloat(raw);
      sign = n < 0 ? "−" : el.dataset.sign === "always" && n > 0 ? "+" : "";
      var parts = Math.abs(n).toFixed(2).split(".");
      intPart = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, ",");
      dec = "." + parts[1];
      label = sign + cur + intPart + dec;
    }
    el.setAttribute("role", "img");
    el.setAttribute("aria-label", label);
    if (dir === "b") {
      var h = el.classList.contains("figure--sm") ? 20 : el.classList.contains("figure--md") ? 28 : 44;
      var empty = intPart === "—";
      el.innerHTML =
        (empty ? "" : '<span class="figure__cur">' + window.rahvoDM.svg(sign + cur, { height: Math.round(h * .5) + "px" }) + "</span>") +
        '<span class="figure__int">' + window.rahvoDM.svg(empty ? "———" : intPart, { height: h + "px", ghost: empty, shape: el.dataset.shape || "square" }) + "</span>" +
        (dec ? '<span class="figure__dec">' + window.rahvoDM.svg(dec, { height: Math.round(h * .5) + "px" }) + "</span>" : "");
    } else {
      el.innerHTML = (sign ? '<span class="figure__sign">' + sign + "</span>" : "") +
        (intPart === "—" ? "" : '<span class="figure__cur">' + cur + "</span>") +
        '<span class="figure__int">' + intPart + "</span>" +
        (dec ? '<span class="figure__dec">' + dec + "</span>" : "");
    }
  }

  /* Titles in B: each letter takes the next shape, so a word shows the set. */
  var TITLE_SHAPES = ["square", "circle", "diamond", "triangle"];

  function syncThemeRadios() {
    var t = root.getAttribute("data-theme") || "system";
    document.querySelectorAll('input[name="theme"]').forEach(function (r) { r.checked = r.value === t; });
  }

  document.addEventListener("DOMContentLoaded", function () {
    var body = document.body;

    // Shell: navigation + settings gear in the phone top bar
    if (body.dataset.shell === "app") {
      var app = document.querySelector(".app");
      app.insertAdjacentHTML("afterbegin", buildNav(body.dataset.page, +(body.dataset.reviewCount || 0)));
      document.querySelectorAll(".topbar").forEach(function (tb) {
        if (body.dataset.page === "settings") return;
        tb.insertAdjacentHTML("beforeend",
          '<a class="icon-btn topbar__settings" href="settings.html" aria-label="Settings">' + icon("settings") + "</a>");
      });
    }

    // Icons and logos by placeholder
    document.querySelectorAll("[data-icon]").forEach(function (el) { el.innerHTML = icon(el.dataset.icon, el.dataset.iconClass); });
    document.querySelectorAll("[data-logo]").forEach(function (el) { el.innerHTML = window.rahvoLogo(el.dataset.logo === "lg"); });
    document.querySelectorAll("[data-chosen]").forEach(function (el) { el.innerHTML = chosenTile(+el.dataset.chosen); });

    // Foundations: .duo[data-mirror] shows its specimen once per theme
    document.querySelectorAll(".duo[data-mirror]").forEach(function (duo) {
      var src = duo.innerHTML;
      duo.innerHTML = ["light", "dark"].map(function (t) {
        return '<div class="panel" data-theme="' + t + '"><p class="panel__tag">' + t + "</p>" + src + "</div>";
      }).join("");
    });
    // Swatches: data-swatches="--bg --surface …", values read from the live sheet
    document.querySelectorAll("[data-swatches]").forEach(function (el) {
      var panel = el.closest(".panel");
      var dark = panel && panel.dataset.theme === "dark";
      var cs = getComputedStyle(root);
      el.innerHTML = el.dataset.swatches.split(/\s+/).map(function (name) {
        var v = cs.getPropertyValue(name).trim();
        var m = v.match(/^light-dark\(\s*([^,]+),\s*(.+)\)$/);
        if (m) v = dark ? m[2].trim() : m[1].trim();
        return '<div class="swatch"><i style="background:var(' + name + ')"></i><span><b>' + name + "</b><br>" + v + "</span></div>";
      }).join("");
    });
    document.querySelectorAll("[data-logo-opt]").forEach(function (el) { el.innerHTML = logoOption(el.dataset.logoOpt); });
    // Icons and logos again: mirrored specimens contain new placeholders
    document.querySelectorAll("[data-icon]").forEach(function (el) { el.innerHTML = icon(el.dataset.icon, el.dataset.iconClass); });
    document.querySelectorAll("[data-logo]").forEach(function (el) { el.innerHTML = window.rahvoLogo(el.dataset.logo === "lg"); });
    document.querySelectorAll("[data-chosen]").forEach(function (el) { el.innerHTML = chosenTile(+el.dataset.chosen); });
    // Dot-matrix specimens: data-dm-sample="TEXT" data-dm-shape="diamond"
    document.querySelectorAll("[data-dm-sample]").forEach(function (el) {
      el.innerHTML = window.rahvoDM.svg(el.dataset.dmSample, { shape: el.dataset.dmShape || "square", glyphShapes: TITLE_SHAPES, ghost: el.hasAttribute("data-dm-ghost"), tint: el.hasAttribute("data-dm-tint"), height: el.dataset.dmHeight || "32px" });
    });
    // One cell, in its colour: data-dm-cell="half"
    document.querySelectorAll("[data-dm-cell]").forEach(function (el) {
      var sh = el.dataset.dmCell;
      el.innerHTML = '<svg class="dm" viewBox="0 0 1 1" style="height:22px;width:22px" aria-hidden="true">' + window.rahvoDM.cell(sh, 0, 0, window.rahvoDM.tint[sh]) + "</svg>";
    });

    // Figures: <span class="figure" data-amount="-1234.5" data-sign="always">
    document.querySelectorAll(".figure[data-amount]").forEach(renderFigure);
    // Titles drawn in dot-matrix in B: any element with data-dm (keeps its text for readers)
    if (dir === "b") document.querySelectorAll("[data-dm]").forEach(function (el) {
      var t = el.getAttribute("data-dm") || el.textContent.trim();
      el.innerHTML = '<span class="sr-only">' + el.textContent.trim() + "</span>" +
        window.rahvoDM.svg(t, { shape: el.dataset.dmShape || "perglyph", glyphShapes: TITLE_SHAPES, ghost: el.hasAttribute("data-dm-ghost"), height: el.dataset.dmHeight || "1em" });
    });

    // Keep the direction when moving between screens
    if (!root.getAttribute("data-force-dir")) document.querySelectorAll('a[href*=".html"]').forEach(function (a) {
      var h = a.getAttribute("href");
      if (/^[a-z]+:/.test(h) || h.indexOf("?") > -1) return;
      var parts = h.split("#");
      a.setAttribute("href", parts[0] + "?d=" + dir + (parts[1] ? "#" + parts[1] : ""));
    });

    // Empty-state art for B: small compositions of mixed shapes
    document.querySelectorAll("[data-dm-art]").forEach(function (el) {
      var art = ART[el.dataset.dmArt];
      if (art) el.innerHTML = window.rahvoDM.bitmap(art, { shape: "core", ghost: true, tint: true, height: el.dataset.dmHeight || "84px" });
    });
    document.querySelectorAll("[data-dm-cascade]").forEach(renderCascade);
    document.querySelectorAll("[data-dm-rule]").forEach(renderRule);
    document.querySelectorAll("form[data-next]").forEach(function (f) { f.dataset.next += "?d=" + dir; });

    // Forms move to the next screen (no validation in the mockup)
    document.querySelectorAll("form[data-next]").forEach(function (f) {
      f.addEventListener("submit", function (e) { e.preventDefault(); location.href = f.dataset.next; });
    });

    // Show / hide password
    document.querySelectorAll("[data-reveal]").forEach(function (b) {
      b.addEventListener("click", function () {
        var input = document.getElementById(b.dataset.reveal);
        var show = input.type === "password";
        input.type = show ? "text" : "password";
        b.setAttribute("aria-pressed", show ? "true" : "false");
        b.setAttribute("aria-label", show ? "Hide password" : "Show password");
      });
    });

    // Sheets
    document.querySelectorAll("[data-open]").forEach(function (b) {
      b.addEventListener("click", function (e) {
        e.preventDefault();
        document.getElementById(b.dataset.open).classList.add("is-open");
      });
    });
    document.querySelectorAll("[data-close]").forEach(function (b) {
      b.addEventListener("click", function () { b.closest(".sheet").classList.remove("is-open"); });
    });
    if (location.hash) {
      var target = document.getElementById(location.hash.slice(1));
      if (target && target.classList.contains("sheet")) target.classList.add("is-open");
    }
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape") document.querySelectorAll(".sheet.is-open").forEach(function (s) { s.classList.remove("is-open"); });
    });

    // Toggle blocks: <button data-show="id"> reveals #id and hides data-hide
    document.querySelectorAll("[data-show]").forEach(function (b) {
      b.addEventListener("click", function (e) {
        e.preventDefault();
        document.getElementById(b.dataset.show).hidden = false;
        if (b.dataset.hide) document.getElementById(b.dataset.hide).hidden = true;
      });
    });

    // Theme radios in Settings drive the real theme
    document.querySelectorAll('input[name="theme"]').forEach(function (r) {
      r.addEventListener("change", function () {
        save(THEME_KEY, r.value === "system" ? null : r.value);
        applyTheme(r.value);
        var b = document.querySelector('[data-mock="theme"]');
        if (b) b.textContent = r.value === "dark" ? "Theme: dark" : r.value === "light" ? "Theme: light" : "Theme: system";
      });
    });
    syncThemeRadios();

    if (!/[?&]embed\b/.test(location.search)) mockBar();
  });
})();
