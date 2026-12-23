/*
 * Rahvo mockups, issue #47: the analytics screen and the "Where it went"
 * section of the month, in English and Brazilian Portuguese. Not app code.
 *
 * <body data-state="…"> picks what the page shows:
 *   month     the month screen, with Where it went under the cascade
 *   open      December so far (day 22 of 30)       category  … with Eating out open
 *   nocat     … with No category open               picker    … with the range and account picker open
 *   closed    a closed period (?p=0…10, November by default; ?c=<category> opens one)
 *   range     several periods added up (?n=3 or 6)  year      the year: so far and projected
 *   young     only 2 closed periods: no usual yet, a rough projection
 *   early     day 3: too early for a projection     late      the salary is late
 */
(function () {
  "use strict";
  var A = window.rahvoAn, E = A.E, t = A.t, DM, T, eur = E.eur, plus = E.plus;
  var params = new URLSearchParams(location.search), state, wide = window.matchMedia("(min-width: 1100px)");
  var main, sheet, sheetBody, opened = null;

  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function q(k) { return params.get(k); }
  function lang(url) { return url + (url.indexOf("?") < 0 ? "?" : "&") + "lang=" + E.lang; }
  function mark(shape, fill, size) {
    size = size || 16;
    return '<svg class="dm" viewBox="0 0 1 1" style="height:' + size + "px;width:" + size + 'px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || "currentColor") + "</svg>";
  }
  function brl(n) { return (n < 0 ? "−" : "") + new Intl.NumberFormat(t("en", "pt-BR"), { style: "currency", currency: "BRL" }).format(Math.abs(n) / 100); }
  function pct(part, whole) { return whole > 0 ? Math.round(part / whole * 100) + "%" : "—"; }
  function short(n) { return (n < 0 ? "−" : "") + new Intl.NumberFormat(t("en", "pt-BR"), { style: "currency", currency: "EUR", maximumFractionDigits: 0 }).format(Math.abs(n) / 100); }
  function plural(n, one, many) { return n === 1 ? one : many; }
  function sums(rows) {
    return '<dl class="mo-sum">' + rows.map(function (r) {
      return "<div" + (r[2] ? ' class="is-total"' : "") + "><dt>" + r[0] + '</dt><dd class="amount">' + r[1] + "</dd></div>";
    }).join("") + "</dl>";
  }
  function figure(n, h, empty) {
    if (n == null) return '<span class="figure" role="img" aria-label="' + t("no value yet", "ainda sem valor") + '">' + DM.svg("———", { height: h + "px", ghost: true }) + "</span>";
    var sign = n < 0 ? "−" : "", parts = (Math.abs(n) / 100).toFixed(2).replace(/\B(?=(\d{3})+(?!\d))/g, ",").split(".");
    return '<span class="figure" role="img" aria-label="' + eur(n) + '">' +
      '<span class="figure__cur">' + DM.svg(sign + "€", { height: Math.round(h * .5) + "px" }) + "</span>" +
      '<span class="figure__int">' + DM.svg(parts[0], { height: h + "px", shape: "square" }) + "</span>" +
      '<span class="figure__dec">' + DM.svg("." + parts[1], { height: Math.round(h * .5) + "px" }) + "</span></span>";
  }

  /* ------------------------------------------------------------- cells
   * The approved bars: a row of cells, one shape and colour per meaning. */
  function cells(n, total, shape, fill) {
    var body = "";
    for (var x = 0; x < total; x++) body += x < n ? DM.cell(shape, x, 0, fill) : DM.cell("circle", x, 0, "var(--dot)").replace(/r="[^"]+"/, 'r=".14"');
    return '<svg class="an-cells" viewBox="0 0 ' + total + ' 1" aria-hidden="true">' + body + "</svg>";
  }
  function shareCells(v, whole) {
    if (v <= 0 || whole <= 0) return cells(0, 40, "triangle", T.triangle);
    return cells(Math.max(1, Math.round(v / whole * 40)), 40, "triangle", T.triangle);
  }

  /* ------------------------------------------------- what a period is
   * Labels used across the page. */
  function periodTitle(r) {
    if (r.list) return r.list.length === 12 || state === "year" ? "2026" : r.list[0].p.short + " – " + r.list[r.list.length - 1].p.short;
    return r.p.name;
  }
  function periodSub(r) {
    if (r.list) return t("Added up: ", "Somados: ") + r.list.length + " " + t("periods", "períodos") + (r.open ? t(", December so far", ", dezembro até agora") : "");
    var p = r.p, s = p.name + " · " + A.span(p.start, A.S.late ? null : p.end);
    if (r.open) s += A.S.late ? t(" · day ", " · dia ") + r.day + t(", salary late", ", salário atrasado") : t(" · day ", " · dia ") + r.day + t(" of ~", " de ~") + p.len;
    else s += t(" · closed", " · fechado");
    if (p.partial) s += t(" · partial", " · parcial");
    return s;
  }

  /* ---------------------------------------------------------- controls
   * Period arrows, the range and the accounts. */
  function controls(r) {
    var prev = null, next = null, label, i = r.list ? null : r.i;
    if (i != null) {
      prev = i - 1 >= A.S.first ? (i - 1 === A.CUR ? "analytics.html" : "closed.html?p=" + (i - 1)) : null;
      next = i + 1 <= A.CUR ? (i + 1 === A.CUR ? "analytics.html" : "closed.html?p=" + (i + 1)) : null;
    }
    label = state === "year" ? t("The year", "O ano") : r.list ? t("Last ", "Últimos ") + r.list.length : t("This period", "Este período");
    var accs = A.S.accounts ? A.S.accounts.length + " " + t("of 4 accounts", "de 4 contas") : t("All accounts", "Todas as contas");
    return '<div class="an-bar">' +
      (i != null ? '<span class="an-step">' +
        (prev ? '<a class="icon-btn" href="' + lang(prev) + '" aria-label="' + t("Previous period", "Período anterior") + '">' + window.rahvoIcon("back") + "</a>" : '<span class="icon-btn" aria-disabled="true">' + window.rahvoIcon("back") + "</span>") +
        '<b class="an-step__name">' + r.p.name + "</b>" +
        (next ? '<a class="icon-btn an-fwd" href="' + lang(next) + '" aria-label="' + t("Next period", "Próximo período") + '">' + window.rahvoIcon("back") + "</a>" : '<span class="icon-btn an-fwd" aria-disabled="true">' + window.rahvoIcon("back") + "</span>") +
        "</span>" : "") +
      '<button type="button" class="an-pick" data-do="picker">' + label + " ▾</button>" +
      '<button type="button" class="an-pick" data-do="picker">' + accs + " ▾</button></div>";
  }

  /* ---------------------------------------------------------- headline */
  function headline(r) {
    var over, facts = "";
    if (r.list) {
      over = t("Spent", "Gasto") + " · " + periodTitle(r) + (r.open ? t(", December so far", ", dezembro até agora") : "");
      facts = "<li><b>" + r.list.length + "</b> " + t("periods added up", "períodos somados") + "</li><li>" + t("Sums, never averages", "Somas, nunca médias") + "</li>";
    } else if (r.open) {
      over = t("Spent so far", "Gasto até agora");
      facts = r.usual == null
        ? "<li><b>—</b> " + t("no usual yet: ", "ainda sem o habitual: ") + r.need + " " + plural(r.need, t("more period to close", "período a mais para fechar"), t("more periods to close", "períodos a mais para fechar")) + "</li>"
        : "<li>" + t("usually", "normalmente") + " <b>" + eur(r.usual) + "</b> " + t("by day ", "até o dia ") + r.day + "</li>";
      facts += "<li><b>" + t("Day ", "Dia ") + r.day + "</b>" + (A.S.late ? t(" · salary late", " · salário atrasado") : t(" of ~", " de ~") + r.p.len) + "</li>";
    } else {
      over = t("Spent", "Gasto") + " · " + r.p.name;
      facts = r.usual == null ? "<li><b>—</b> " + (r.p.partial ? t("partial: left out of every usual", "parcial: fora de todo habitual") : t("no usual yet", "ainda sem o habitual")) + "</li>"
        : "<li>" + t("usually", "normalmente") + " <b>" + eur(r.usual) + "</b> " + t("a period", "por período") + "</li>";
    }
    return '<section class="card an-head" aria-label="' + over + '"><p class="overline">' + over + "</p>" +
      '<div class="an-head__fig">' + figure(r.spent, 40) + "</div><ul class=\"mo-hero__facts an-head__facts\">" + facts + "</ul>" +
      '<div class="an-lines">' + lines(r) + "</div></section>";
  }
  function lines(r) {
    function b(k, label, v, cls) {
      return '<button type="button" class="an-line" data-line="' + k + '"><span>' + label + '</span><span class="amount' + (cls || "") + '">' + v + "</span></button>";
    }
    return b("in", t("Came in", "Entrou"), plus(r.in), r.in > 0 ? " amount--in" : "") + b("spent", t("Spent", "Gasto"), eur(-r.spent)) +
      b("kept", t("Kept", "Guardado"), eur(-r.keptTotal)) + b("left", t("Left", "Sobrou"), eur(r.left), r.left < 0 ? " amount--bad" : "");
  }

  /* -------------------------------------------------------- categories */
  function catRows(r, limit) {
    var list = A.CATS.map(function (c) { return { c: c, v: r.cats[c.id] }; }).filter(function (x) { return x.v !== 0 || x.c.id === "none"; });
    list.sort(function (a, b) { return a.v < 0 ? 1 : b.v < 0 ? -1 : b.v - a.v; });
    return list;
  }
  function catMeta(r, x) {
    var u = r.usualCat ? r.usualCat[x.c.id] : null, out = pct(x.v, r.spent);
    if (x.c.id === "none") { var n = r.txs ? r.txs.none.length : 0; return out + (r.open ? " · " + n + " " + plural(n, t("to categorise", "para categorizar"), t("to categorise", "para categorizar")) : ""); }
    if (r.list || u == null) return out;
    if (A.above(x.v, u)) return out + " · " + t("usually ", "normalmente ") + eur(u) + (r.open ? t(" by now", " até agora") : "");
    return out;
  }
  function catRow(r, x) {
    var u = r.usualCat ? r.usualCat[x.c.id] : null, hot = !r.list && A.above(x.v, u);
    var lead = x.c.id === "none" ? mark("ring", "var(--ink-2)") : hot ? mark("half", T.half) : mark("triangle", T.triangle);
    return '<li><button type="button" class="an-cat" data-cat="' + x.c.id + '"' + (opened === x.c.id ? ' aria-current="true"' : "") + ">" +
      '<span class="an-cat__lead">' + lead + "</span>" +
      '<span class="an-cat__body"><span class="an-cat__name">' + esc(x.c.name) + (hot ? ' <span class="chip chip--warn">' + t("Above usual", "Acima do habitual") + "</span>" : "") + "</span>" +
      '<span class="an-cat__meta">' + catMeta(r, x) + "</span></span>" +
      '<span class="an-cat__val amount">' + eur(-x.v) + "</span>" +
      '<span class="cz__chev" aria-hidden="true">' + window.rahvoIcon("chevron") + "</span>" +
      '<span class="an-cat__bar">' + shareCells(x.v, r.spent) + "</span></button></li>";
  }
  function categories(r) {
    var list = catRows(r);
    return '<section class="an-sec" aria-labelledby="cats-h"><div class="section-title"><h2 id="cats-h">' + t("Where it went", "Para onde foi") + '</h2><span class="caption">' +
      t("Largest first · tap one", "Maiores primeiro · toque em uma") + "</span></div>" +
      '<div class="card card--flush"><ol class="an-cats">' + list.map(function (x) { return catRow(r, x); }).join("") + "</ol>" +
      '<p class="cz__key">' + t("One cell = 2.5% of spending · ▲ a category · ◗ above its usual · ○ No category", "Uma célula = 2,5% do gasto · ▲ uma categoria · ◗ acima do habitual · ○ Sem categoria") + "</p></div></section>";
  }

  /* ------------------------------------------------------------- trend
   * Spent per period, one cell = €200. The open period: ▲ so far, then ○
   * up to its projection. A partial period is drawn in outline. */
  function trendSVG(from, sel, opts) {
    opts = opts || {};
    var cols = [], max = 0, pr = A.projection();
    for (var i = Math.max(from, A.S.first); i <= A.CUR; i++) {
      var p = A.period(i), v = opts.per30 ? A.per30(i) : p.spent, proj = i === A.CUR && pr.spentAtClose != null && !opts.per30 ? pr.spentAtClose : 0;
      cols.push({ i: i, p: p, v: v, proj: proj });
      max = Math.max(max, v, proj);
    }
    var unit = 20000, rows = Math.max(6, Math.ceil(max / unit)), body = "", w = cols.length * 2 - 1;
    var closed = cols.filter(function (c) { return !c.p.open && !c.p.p.partial; }).slice(-6).map(function (c) { return c.v; });
    var u = closed.length >= 3 ? A.median(closed) : null;
    cols.forEach(function (c, k) {
      var x = k * 2, n = Math.round(c.v / unit), np = Math.round(c.proj / unit), g = "";
      for (var y = 0; y < Math.max(n, np); y++) {
        if (y < n) g += c.p.p.partial ? DM.cell("ring", x, rows - 1 - y, T.triangle) : DM.cell("triangle", x, rows - 1 - y, T.triangle);
        else g += DM.cell("ring", x, rows - 1 - y, "var(--ink-3)");
      }
      var label = c.p.p.short.slice(0, 3).toUpperCase() + (c.p.p.partial ? "*" : "");
      g += '<text x="' + (x + 0.5) + '" y="' + (rows + 0.95) + '" text-anchor="middle" class="ch__t' + (c.i === sel ? " an-t--sel" : "") + '">' + label + "</text>";
      if (c.i === sel) g += '<rect x="' + (x - 0.2) + '" y="' + (rows + 1.25) + '" width="1.4" height=".14" fill="var(--ink)"/>';
      var tip = c.p.p.name + " · " + eur(c.v) + (c.p.open ? t(" so far", " até agora") + (c.proj ? t(" · about ", " · cerca de ") + eur(c.proj) + t(" at close", " no fechamento") : "") : "") + (c.p.p.partial ? t(" · partial", " · parcial") : "");
      var href = c.i === A.CUR ? "analytics.html" : "closed.html?p=" + c.i;
      body += opts.static ? '<g><title>' + tip + "</title>" + g + "</g>" : '<a href="' + lang(href) + '" class="an-col" aria-label="' + tip + '"><title>' + tip + '</title><rect x="' + (x - 0.4) + '" y="0" width="1.8" height="' + (rows + 1.4) + '" fill="transparent"/>' + g + "</a>";
    });
    if (u != null) {
      var yu = rows - u / unit;
      body += '<line x1="-0.4" x2="' + (w + 0.4) + '" y1="' + yu.toFixed(2) + '" y2="' + yu.toFixed(2) + '" class="an-usual"/>';
    }
    return { svg: '<svg class="an-trend__svg" viewBox="-0.6 -0.3 ' + (w + 1.2) + " " + (rows + 1.9) + '" role="group" aria-label="' + t("Spent per period", "Gasto por período") + '">' + body + "</svg>", usual: u };
  }
  /* Two other ways to draw the same series, for the operator to compare
   * (PR #64): ?alt=bars and ?alt=diff. Neither uses ▲ or ○. */
  function trendCols(from) {
    var cols = [], pr = A.projection();
    for (var i = Math.max(from, A.S.first); i <= A.CUR; i++) {
      var p = A.period(i);
      cols.push({ i: i, p: p, v: p.spent, proj: i === A.CUR && pr.spentAtClose != null ? pr.spentAtClose : 0 });
    }
    var closed = cols.filter(function (c) { return !c.p.open && !c.p.p.partial; }).slice(-6).map(function (c) { return c.v; });
    return { cols: cols, u: closed.length >= 3 ? A.median(closed) : null };
  }
  function k(n) { return (n < 0 ? "−" : "") + t("€", "€ ") + (Math.abs(n) / 100000).toFixed(1).replace(".", t(".", ",")) + "k"; }
  function colLink(c, inner, x, w, h) {
    var tip = c.p.p.name + " · " + eur(c.v) + (c.p.open ? t(" so far", " até agora") + (c.proj ? t(" · about ", " · cerca de ") + eur(c.proj) + t(" at close", " no fechamento") : "") : "") + (c.p.p.partial ? t(" · partial", " · parcial") : "");
    var href = c.i === A.CUR ? "analytics.html" : "closed.html?p=" + c.i;
    return '<a href="' + lang(href) + '" class="an-col" aria-label="' + tip + '"><title>' + tip + '</title><rect x="' + x + '" y="0" width="' + w + '" height="' + h + '" fill="transparent"/>' + inner + "</a>";
  }
  /* Bars: one solid bar per period, its amount on top; the open period is
   * solid so far and pale up to its projection. */
  function trendBars(from, sel) {
    var d = trendCols(from), cols = d.cols, max = 0;
    cols.forEach(function (c) { max = Math.max(max, c.v, c.proj); });
    var H = 6, top = 1.1, sc = H / max, body = "", w = cols.length * 2 - 1;
    cols.forEach(function (c, n) {
      var x = n * 2, hv = c.v * sc, hp = c.proj * sc, g = "";
      if (hp > hv) g += '<rect x="' + x + '" y="' + (top + H - hp).toFixed(2) + '" width="1" height="' + (hp - hv).toFixed(2) + '" fill="' + T.triangle + '" opacity=".28"/>';
      g += '<rect x="' + x + '" y="' + (top + H - hv).toFixed(2) + '" width="1" height="' + hv.toFixed(2) + '" fill="' + T.triangle + '"' + (c.p.p.partial ? ' fill-opacity=".45"' : "") + "/>";
      g += '<text x="' + (x + 0.5) + '" y="' + (top + H - Math.max(hv, hp) - 0.2).toFixed(2) + '" text-anchor="middle" class="ch__t an-t--v">' + k(c.proj || c.v) + (c.proj ? "?" : "") + "</text>";
      g += '<text x="' + (x + 0.5) + '" y="' + (top + H + 0.75) + '" text-anchor="middle" class="ch__t' + (c.i === sel ? " an-t--sel" : "") + '">' + c.p.p.short.slice(0, 3).toUpperCase() + (c.p.p.partial ? "*" : "") + "</text>";
      if (c.i === sel) g += '<rect x="-0.0" y="' + (top + H + 1.0) + '" width="1" height=".12" fill="var(--ink)" transform="translate(' + x + ' 0)"/>';
      body += colLink(c, g, x - 0.4, 1.8, top + H + 1.2);
    });
    if (d.u != null) {
      var yu = (top + H - d.u * sc).toFixed(2);
      body += '<line x1="-0.4" x2="' + (w + 0.4) + '" y1="' + yu + '" y2="' + yu + '" class="an-usual"/>';
    }
    body += '<line x1="-0.4" x2="' + (w + 0.4) + '" y1="' + (top + H) + '" y2="' + (top + H) + '" stroke="var(--line)" stroke-width=".04"/>';
    return { svg: '<svg class="an-trend__svg" viewBox="-0.6 0 ' + (w + 1.2) + " " + (top + H + 1.4) + '" role="group" aria-label="' + t("Spent per period", "Gasto por período") + '">' + body + "</svg>", usual: d.u };
  }
  /* Against the usual: one row per period, how far it was above or below
   * the usual. Above in yellow (never red), below in grey. */
  function trendDiff(from, sel) {
    var d = trendCols(from), cols = d.cols;
    if (d.u == null) return trendBars(from, sel);
    var max = 1, rows = "";
    cols.forEach(function (c) { max = Math.max(max, Math.abs((c.proj || c.v) - d.u)); });
    var mid = 10.5, half = 4.6, rh = 1.7, R = "ch__t an-t--row";
    cols.forEach(function (c, n) {
      var y = n * rh, ty = (y + 1.05).toFixed(2), v = c.proj || c.v, dv = v - d.u, len = Math.abs(dv) / max * half, up = dv > 0;
      var g = '<text x="0" y="' + ty + '" class="' + R + (c.i === sel ? " an-t--sel" : "") + '">' + c.p.p.short.slice(0, 3).toUpperCase() + (c.p.p.partial ? "*" : "") + "</text>";
      g += '<text x="2.6" y="' + ty + '" class="' + R + '">' + k(v) + (c.proj ? "?" : "") + "</text>";
      g += '<rect x="' + (up ? mid : mid - len).toFixed(2) + '" y="' + (y + 0.4).toFixed(2) + '" width="' + Math.max(len, 0.05).toFixed(2) + '" height=".9" fill="' + (up ? T.half : "var(--ink-3)") + '"' + (c.proj || c.p.p.partial ? ' fill-opacity=".45"' : "") + "/>";
      g += '<text x="' + (up ? mid + len + 0.25 : mid - len - 0.25).toFixed(2) + '" y="' + ty + '" text-anchor="' + (up ? "start" : "end") + '" class="' + R + '">' + (Math.abs(dv) < 100 ? t("≈ usual", "≈ habitual") : (up ? "+" : "−") + short(Math.abs(dv)).replace("−", "")) + "</text>";
      rows += colLink(c, g, 0, 18, 0).replace('y="0" width="18" height="0"', 'y="' + y + '" width="18" height="' + rh + '"');
    });
    var h = cols.length * rh;
    rows += '<line x1="' + mid + '" x2="' + mid + '" y1="0" y2="' + h + '" class="an-usual"/>';
    rows += '<text x="' + mid + '" y="' + (h + 0.9) + '" text-anchor="middle" class="' + R + '">' + t("usual ", "habitual ") + short(d.u) + "</text>";
    return { svg: '<svg class="an-trend__svg an-trend__svg--rows" viewBox="-0.3 -0.1 18.6 ' + (h + 1.3) + '" role="group" aria-label="' + t("Spent per period, against the usual", "Gasto por período, contra o habitual") + '">' + rows + "</svg>", usual: d.u };
  }
  function trendBlock(sel, opts) {
    opts = opts || {};
    var alt = opts.alt || q("alt");
    if (!opts.per30 && (alt === "bars" || alt === "diff")) {
      var f = alt === "bars" ? trendBars : trendDiff, s6 = f(A.CUR - 5, sel), s12 = f(0, sel);
      var key2 = alt === "bars"
        ? t("Spent per period · pale: December at close, estimate (?) · ", "Gasto por período · claro: dezembro no fechamento, estimativa (?) · ") + (s6.usual != null ? t("— the usual, ", "— o habitual, ") + short(s6.usual) : t("no usual line yet", "ainda sem linha do habitual"))
        : t("How far each period was from the usual for a whole period · yellow: above · grey: below · December: at close, estimate (?)", "Quanto cada período ficou longe do habitual de um período inteiro · amarelo: acima · cinza: abaixo · dezembro: no fechamento, estimativa (?)");
      return '<div class="an-trend an-trend--6">' + s6.svg + '</div><div class="an-trend an-trend--12">' + s12.svg + '</div><p class="ch-key">' + key2 + (A.S.first === 0 ? t(" · * partial", " · * parcial") : "") + "</p>";
    }
    var six = trendSVG(A.CUR - 5, sel, opts), twelve = trendSVG(0, sel, opts);
    var key = t("One cell = €200 spent · ○ December at close, estimate · ", "Uma célula = € 200 gastos · ○ dezembro no fechamento, estimativa · ") +
      (six.usual != null ? t("— the usual for a whole period, ", "— o habitual de um período inteiro, ") + short(six.usual) : t("no usual line yet", "ainda sem linha do habitual")) +
      (A.S.first === 0 ? t(" · * partial", " · * parcial") : "");
    return '<div class="an-trend an-trend--6">' + six.svg + "</div>" + '<div class="an-trend an-trend--12">' + twelve.svg + "</div>" + '<p class="ch-key">' + key + "</p>";
  }
  function compare(r) {
    if (r.list) return "";
    var ups = [], downs = [];
    A.CATS.forEach(function (c) {
      var u = r.usualCat[c.id], v = r.cats[c.id];
      if (u == null || c.id === "none") return;
      if (A.above(v, u)) ups.push({ c: c, v: v, u: u });
      else if (v > 0 && v < u && u - v >= 1000) downs.push({ c: c, v: v, u: u });
    });
    if (r.usual == null) return '<p class="an-note">' + t("No usual yet. Rahvo compares a period with the median of the last 6 closed ones, and needs at least 3: ", "Ainda sem o habitual. O Rahvo compara um período com a mediana dos últimos 6 fechados, e precisa de pelo menos 3: ") + "<b>" + r.need + " " + plural(r.need, t("more to go", "a mais"), t("more to go", "a mais")) + "</b>.</p>";
    function li(x, hot) {
      return '<li class="lrow"><span class="lrow__lead mo-lead">' + (hot ? mark("half", T.half) : mark("triangle", "var(--ink-3)")) + '</span><span class="lrow__body"><span class="lrow__title d-block">' + esc(x.c.name) + '</span><span class="lrow__meta d-block">' +
        eur(x.v) + (r.open ? t(" so far, usually ", " até agora, normalmente ") + eur(x.u) + t(" by now", " até aqui") : t(", usually ", ", normalmente ") + eur(x.u)) + '</span></span><span class="lrow__trail amount">' + (x.v > x.u ? "+" : "−") + Math.abs(Math.round((x.v / x.u - 1) * 100)) + "%</span></li>";
    }
    return (ups.length ? '<p class="overline an-ov">' + t("Above their usual", "Acima do habitual") + '</p><ul class="list an-list">' + ups.map(function (x) { return li(x, true); }).join("") + "</ul>" : '<p class="an-note">' + t("No category is above its usual.", "Nenhuma categoria está acima do habitual.") + "</p>") +
      (downs.length ? '<p class="overline an-ov">' + t("Below their usual", "Abaixo do habitual") + '</p><ul class="list an-list">' + downs.map(function (x) { return li(x, false); }).join("") + "</ul>" : "");
  }
  function trend(r) {
    var sel = r.list ? null : r.i;
    return '<section class="an-sec" aria-labelledby="trend-h"><div class="section-title"><h2 id="trend-h">' + t("Is it changing?", "Está mudando?") + '</h2><span class="caption">' +
      t("Tap a period", "Toque em um período") + '</span></div><div class="card">' + trendBlock(sel) + compare(r) + "</div></section>";
  }

  /* -------------------------------------------------------- projection */
  function projCard(how) {
    var pr = A.projection(how), body, chip = "";
    if (pr.method === "none") {
      body = '<p class="an-proj__fig">—</p><p class="an-note">' + t("Too early to say: a projection starts on day 5. Today is day ", "Cedo demais para dizer: a projeção começa no dia 5. Hoje é o dia ") + pr.day + ".</p>";
    } else {
      if (pr.method === "pace") chip = ' <span class="chip chip--plain">' + t("Rough", "Aproximada") + "</span>";
      var why = A.S.late ? t("Your salary is late, so the period has no end date yet. Projected to today: nothing more is assumed.", "Seu salário atrasou, então o período ainda não tem data de fim. Projetado até hoje: nada a mais é suposto.")
        : pr.method === "pace" ? t("Based on your plan and the pace of this period: fewer than 3 periods have closed.", "Com base no seu plano e no ritmo deste período: menos de 3 períodos fecharam.")
        : t("Based on your plan and your usual unplanned spending after day ", "Com base no seu plano e no seu gasto fora do plano habitual depois do dia ") + pr.day + ".";
      body = '<p class="an-proj__fig amount' + (pr.freeAtClose < 0 ? " amount--bad" : "") + '">' + eur(pr.freeAtClose) + "</p>" +
        '<p class="an-proj__sub">' + t("Free at close, at this pace", "Livre no fechamento, neste ritmo") + " · " + t("spent at close about ", "gasto no fechamento cerca de ") + eur(pr.spentAtClose) + "</p>" +
        '<p class="an-note">' + why + "</p>" +
        '<button type="button" class="mo-act" data-line="method">' + t("How it is worked out", "Como é calculado") + "</button>";
    }
    return '<section class="an-sec" aria-labelledby="proj-h"><div class="section-title"><h2 id="proj-h">' + t("Where will it land?", "Onde vai parar?") + '</h2><span class="caption">' + t("Estimate", "Estimativa") + "</span></div>" +
      '<div class="card an-proj"><p class="overline">' + t("December, at close", "Dezembro, no fechamento") + chip + "</p>" + body + "</div>" + yearTeaser() + "</section>";
  }
  function yearTeaser() {
    var y = A.year();
    return '<a class="card an-year" href="' + lang("year.html") + '"><span class="overline">' + t("The year 2026", "O ano de 2026") + '</span><span class="an-year__row"><span>' + t("Kept so far", "Guardado até agora") + "</span><b class=\"amount\">" + eur(y.soFar.keptYear) + '</b></span><span class="an-year__row"><span>' + t("Projected, estimate", "Projetado, estimativa") + '</span><b class="amount">' + eur(y.proj.keptYear) + "</b></span>" +
      '<span class="an-year__go">' + t("See the year", "Ver o ano") + " " + window.rahvoIcon("chevron") + "</span></a>";
  }
  function leftOut(r) {
    if (!r.open && !r.list) return "";
    var o = A.OTHER, sum = o.reduce(function (a, x) { return a + x.amount; }, 0);
    return '<button type="button" class="an-out" data-line="out">' + mark("ring", "var(--ink-3)") + "<span>" +
      t("Also ", "Também ") + o.length + " " + plural(o.length, t("transaction in BRL", "transação em BRL"), t("transactions in BRL", "transações em BRL")) + ", " + brl(sum) + ", " + t("not included", "fora dos totais") + "</span>" + window.rahvoIcon("chevron") + "</button>";
  }

  /* ---------------------------------------- the table (desktop only) */
  function table() {
    var cols = [];
    for (var i = A.S.first; i <= A.CUR; i++) cols.push(A.period(i));
    var head = cols.map(function (p) { return "<th scope=\"col\">" + p.p.short.slice(0, 3) + (p.p.partial ? "*" : "") + (p.open ? '<span class="an-tab__so">' + t("so far", "até agora") + "</span>" : "") + "</th>"; }).join("");
    var rows = A.CATS.map(function (c) {
      return "<tr><th scope=\"row\">" + esc(c.name) + "</th>" + cols.map(function (p) {
        var v = p.cats[c.id], hot = A.above(v, p.usualCat[c.id]);
        var href = p.open ? "analytics.html?c=" + c.id : "closed.html?p=" + p.i + "&c=" + c.id;
        return '<td class="' + (hot ? "is-hot" : "") + (p.open ? " is-open" : "") + '"><a href="' + lang(href) + '" aria-label="' + esc(c.name) + ", " + p.p.name + ": " + eur(v) + '">' + (v ? short(v) : "—") + "</a></td>";
      }).join("") + "</tr>";
    }).join("");
    var tot = "<tr class=\"is-total\"><th scope=\"row\">" + t("Spent", "Gasto") + "</th>" + cols.map(function (p) { return "<td>" + short(p.spent) + "</td>"; }).join("") + "</tr>";
    return '<section class="an-sec an-table" aria-labelledby="tab-h"><div class="section-title"><h2 id="tab-h">' + t("Categories by period", "Categorias por período") + '</h2><span class="caption">' +
      t("Desktop only · every cell opens its transactions", "Só no desktop · cada célula abre suas transações") + '</span></div><div class="card card--flush an-tab-wrap"><table class="an-tab"><thead><tr><th></th>' + head + "</tr></thead><tbody>" + rows + tot + "</tbody></table></div>" +
      '<p class="ch-key">' + t("◗ bold: above its usual · * partial, left out of every usual", "◗ negrito: acima do habitual · * parcial, fora de todo habitual") + "</p></section>";
  }

  /* ------------------------------------------------------------ details
   * A category, a line of the four, the method, the left out. Phone: a
   * bottom sheet. Desktop: a panel on the right. */
  function seriesCells(c, upto) {
    var list = [];
    for (var i = Math.max(A.S.first, upto - 5); i <= upto; i++) list.push(A.period(i));
    var max = Math.max.apply(null, list.map(function (p) { return p.cats[c]; }).concat([1])), rows = 8, body = "";
    list.forEach(function (p, k) {
      var n = Math.round(p.cats[c] / max * rows), x = k * 2;
      for (var y = 0; y < n; y++) body += DM.cell(p.p.partial ? "ring" : "triangle", x, rows - 1 - y, p.open ? T.half : T.triangle);
      body += '<text x="' + (x + 0.5) + '" y="' + (rows + 0.95) + '" text-anchor="middle" class="ch__t">' + p.p.short.slice(0, 3).toUpperCase() + "</text>";
      body += '<text x="' + (x + 0.5) + '" y="' + (rows - n - 0.3) + '" text-anchor="middle" class="ch__t an-t--v">' + short(p.cats[c]).replace("€", "").trim() + "</text>";
    });
    return '<svg class="an-series" viewBox="-0.6 -1.4 ' + (list.length * 2 + 0.2) + " " + (rows + 2.6) + '" role="img" aria-label="' + t("The same category in the last periods", "A mesma categoria nos últimos períodos") + '">' + body + "</svg>";
  }
  function txRow(x, act) {
    return '<li class="lrow"><span class="lrow__body"><span class="lrow__title d-block">' + esc(x.name) + '</span><span class="lrow__meta d-block">' + E.day(x.date) + " · " + esc(E.acc(x.acc).name) + (x.cp && x.cp !== x.name ? " · " + esc(x.cp) : "") + "</span></span>" +
      '<span class="lrow__trail">' + '<span class="amount d-block">' + plus(x.amount) + "</span>" + (act ? '<button type="button" class="mo-act" data-do="categorise">' + t("Categorise", "Categorizar") + "</button>" : "") + "</span></li>";
  }
  function catDetail(r, id) {
    var c = A.catOf(id), v = r.cats[id], u = r.usualCat ? r.usualCat[id] : null, hot = !r.list && A.above(v, u), out = "";
    out += '<p class="overline">' + periodTitle(r) + (r.open ? t(" · so far", " · até agora") : "") + "</p>" +
      '<h2 class="an-d__h">' + esc(c.name) + (hot ? ' <span class="chip chip--warn">' + t("Above usual", "Acima do habitual") + "</span>" : "") + "</h2>" +
      '<p class="mo-detail__fig amount">' + eur(-v) + "</p>" +
      '<p class="mo-detail__why">' + pct(v, r.spent) + t(" of spending", " do gasto") +
      (u != null && !r.list ? " · " + t("usually ", "normalmente ") + eur(u) + (r.open ? t(" by day ", " até o dia ") + r.day : t(" a period", " por período")) : r.list ? "" : t(" · no usual yet", " · ainda sem o habitual")) + "</p>";
    if (id === "none") {
      out += '<p class="mo-detail__why">' + t("Transactions with no category. They count in every total, so the total always adds up; give each one a category here.", "Transações sem categoria. Elas contam em todos os totais, para que o total sempre feche; dê uma categoria a cada uma aqui.") + "</p>";
      if (r.txs) out += '<ul class="list an-dl">' + r.txs.none.map(function (x) { return txRow(x, true); }).join("") + "</ul>";
      return out;
    }
    var subs = c.subs.filter(function (s) { return r.subs[id][s.id]; });
    if (subs.length) out += '<p class="overline an-ov">' + t("Sub-categories", "Subcategorias") + '</p><ul class="list an-dl">' + subs.map(function (s) {
      var sv = r.subs[id][s.id];
      return '<li class="lrow"><span class="lrow__body"><span class="lrow__title d-block">' + esc(s.name) + '</span><span class="an-cat__bar d-block">' + cells(Math.max(1, Math.round(sv / v * 20)), 20, "triangle", T.triangle) + '</span></span><span class="lrow__trail"><span class="amount d-block">' + eur(-sv) + '</span><span class="caption">' + pct(sv, v) + "</span></span></li>";
    }).join("") + "</ul>";
    if (r.txs) {
      var by = {};
      r.txs[id].forEach(function (x) { by[x.cp] = (by[x.cp] || 0) - x.amount; });
      var cps = Object.keys(by).map(function (k) { return { k: k, v: by[k] }; }).sort(function (a, b) { return b.v - a.v; });
      var top = cps.slice(0, 5), rest = cps.slice(5).reduce(function (a, x) { return a + x.v; }, 0);
      out += '<p class="overline an-ov">' + t("Where, top 5", "Onde, os 5 maiores") + '</p><ul class="list an-dl">' + top.map(function (x) {
        return '<li class="lrow"><span class="lrow__body"><span class="lrow__title d-block">' + esc(x.k) + '</span></span><span class="lrow__trail amount">' + eur(-x.v) + "</span></li>";
      }).join("") + (rest ? '<li class="lrow"><span class="lrow__body"><span class="lrow__title d-block muted">' + t("Others", "Outros") + '</span></span><span class="lrow__trail amount">' + eur(-rest) + "</span></li>" : "") + "</ul>";
    }
    var upto = r.list ? A.CUR : r.i;
    out += '<p class="overline an-ov">' + t("The same category, last periods", "A mesma categoria, últimos períodos") + "</p>" + seriesCells(id, upto);
    if (r.txs) {
      out += '<p class="overline an-ov">' + r.txs[id].length + " " + plural(r.txs[id].length, t("transaction", "transação"), t("transactions", "transações")) + '</p><ul class="list an-dl">' +
        r.txs[id].slice().reverse().map(function (x) { return txRow(x); }).join("") + "</ul>";
    } else {
      out += '<div class="mo-detail__acts"><a class="btn btn--secondary btn--block" href="' + lang("../entry/transactions.html") + '">' + t("See its transactions", "Ver as transações") + "</a></div>";
    }
    return out;
  }
  function lineDetail(r, k) {
    var head = function (label, v) { return '<p class="overline">' + periodTitle(r) + '</p><h2 class="an-d__h">' + label + '</h2><p class="mo-detail__fig amount">' + v + "</p>"; };
    if (k === "in") return head(t("Came in", "Entrou"), plus(r.in)) + '<p class="mo-detail__why">' + t("Income, by source. Transfers between your own accounts are not income.", "Receitas, por origem. Transferências entre suas contas não são receita.") + "</p>" +
      sums([[t("Main income", "Renda principal") + " · Northwind Ltd", plus(r.inMain)], [t("Other income", "Outras receitas"), plus(r.inOther)], [t("Came in", "Entrou"), plus(r.in), true]]);
    if (k === "kept") return head(t("Kept", "Guardado"), eur(-r.keptTotal)) + '<p class="mo-detail__why">' + t("Savings, by the account the money went to. Kept is never spending.", "Poupança, pela conta para onde o dinheiro foi. Guardado nunca é gasto.") + "</p>" +
      sums(Object.keys(r.kept).map(function (a) { return [a, eur(-r.kept[a])]; }).concat([[t("Kept", "Guardado"), eur(-r.keptTotal), true]]));
    if (k === "left") return head(t("Left", "Sobrou"), eur(r.left)) + '<p class="mo-detail__why">' + t("What the period added to your tracked accounts. Not the month's Free now: that one works with the plan.", "O que o período somou às suas contas acompanhadas. Não é o Livre agora do mês: aquele trabalha com o plano.") + "</p>" +
      sums([[t("Came in", "Entrou"), plus(r.in)], [t("Spent", "Gasto"), eur(-r.spent)], [t("Kept", "Guardado"), eur(-r.keptTotal)], [t("Left", "Sobrou"), eur(r.left), true]]);
    if (k === "spent") return head(t("Spent", "Gasto"), eur(-r.spent)) + '<p class="mo-detail__why">' + t("Expenses, net of refunds, by category. Transfers and ignored transactions count nowhere.", "Despesas, descontados os reembolsos, por categoria. Transferências e transações ignoradas não contam.") + "</p>" +
      sums(catRows(r).map(function (x) { return [esc(x.c.name), eur(-x.v)]; }).concat([[t("Spent", "Gasto"), eur(-r.spent), true]]));
    if (k === "method") {
      var pr = A.projection();
      var rest = A.S.late ? t("Nothing: the end date is unknown", "Nada: a data de fim é desconhecida") : pr.method === "pace" ? t("Unplanned at this period's pace: ", "Fora do plano no ritmo deste período: ") + eur(pr.unplSoFar) + " ÷ " + pr.day + " × " + pr.daysLeft
        : t("Usual unplanned, day ", "Fora do plano habitual, dia ") + (pr.day + 1) + t(" to ", " a ") + pr.len;
      return '<p class="overline">' + t("December · estimate", "Dezembro · estimativa") + '</p><h2 class="an-d__h">' + t("How it is worked out", "Como é calculado") + "</h2>" +
        '<p class="mo-detail__why">' + t("An estimate, never a fact: when the period closes, the actual figures replace it.", "Uma estimativa, nunca um fato: quando o período fecha, os números reais a substituem.") + "</p>" +
        sums([[t("Spent so far", "Gasto até agora"), eur(-pr.p.spent)], [t("Fixed still to come", "Fixos ainda por vir"), eur(-pr.fixedLeft)], [t("Envelopes still to come", "Envelopes ainda por vir"), eur(-pr.envLeft)], [rest, eur(-pr.rest)], [t("Spent at close", "Gasto no fechamento"), eur(-pr.spentAtClose), true]]) +
        '<p class="overline an-ov">' + t("And so, Free at close", "E assim, Livre no fechamento") + "</p>" +
        sums([[t("Free now (the month)", "Livre agora (o mês)"), eur(pr.free)], [rest, eur(-pr.rest)], [t("Free at close", "Livre no fechamento"), eur(pr.freeAtClose), true]]) +
        '<p class="mo-detail__foot">' + t("The plan counts once: a fixed item paid counts what was paid, a skipped one nothing, an envelope what is left in it. Saving still to come (", "O plano conta uma vez: um fixo pago conta o que foi pago, um pulado nada, um envelope o que resta nele. Poupança ainda por vir (") + eur(pr.savingLeft) + t(") goes to Kept, not to Spent. A yearly bill that is not in the plan is not projected.", ") vai para Guardado, não para Gasto. Uma conta anual fora do plano não é projetada.") + "</p>";
    }
    if (k === "out") return '<p class="overline">' + periodTitle(r) + '</p><h2 class="an-d__h">' + t("Not included", "Fora dos totais") + "</h2>" +
      '<p class="mo-detail__why">' + t("Totals never add euros and reais as if they were one. Until Rahvo has exchange rates, transactions in another currency are left out, and listed here.", "Os totais nunca somam euros e reais como se fossem uma moeda só. Até o Rahvo ter câmbio, transações em outra moeda ficam fora, e aparecem aqui.") + "</p>" +
      '<ul class="list an-dl">' + A.OTHER.map(function (x) { return '<li class="lrow"><span class="lrow__body"><span class="lrow__title d-block">' + esc(x.name) + '</span><span class="lrow__meta d-block">' + E.day(x.date) + " · " + x.acc + " · " + t("Gifts", "Presentes") + '</span></span><span class="lrow__trail amount">' + brl(x.amount) + "</span></li>"; }).join("") + "</ul>";
    return "";
  }

  /* The range and the accounts: one sheet. */
  function picker() {
    var ranges = [["analytics.html", t("This period", "Este período"), t("December, so far", "Dezembro, até agora"), state !== "range" && state !== "year"],
      ["range.html?n=3", t("Last 3", "Últimos 3"), t("Oct – Dec, added up", "out – dez, somados"), state === "range" && q("n") === "3"],
      ["range.html?n=6", t("Last 6", "Últimos 6"), t("Jul – Dec, added up", "jul – dez, somados"), state === "range" && q("n") !== "3"],
      ["year.html", t("The year", "O ano"), t("The 12 periods named Jan to Dec 2026", "Os 12 períodos de jan a dez de 2026"), state === "year"]];
    var accs = A.E.ACCOUNTS;
    return '<div class="an-pickr"><p class="overline">' + t("Show", "Mostrar") + '</p><h2 class="an-d__h">' + t("Periods and accounts", "Períodos e contas") + "</h2>" +
      '<fieldset class="en-set"><legend class="field__label">' + t("Periods", "Períodos") + '</legend><div class="en-radio">' + ranges.map(function (x) {
        return '<label><input type="radio" name="range" value="' + x[0] + '"' + (x[3] ? " checked" : "") + "><span><b>" + x[1] + "</b><span>" + x[2] + "</span></span></label>";
      }).join("") + "</div></fieldset>" +
      '<fieldset class="en-set"><legend class="field__label">' + t("Accounts", "Contas") + '</legend><div class="en-radio">' + accs.map(function (a) {
        return '<label><input type="checkbox" name="acc" value="' + a.id + '"' + (!A.S.accounts || A.S.accounts.indexOf(a.id) >= 0 ? " checked" : "") + "><span><b>" + esc(a.name) + "</b><span>" + (a.hand ? t("Kept by hand", "Mantida à mão") : t("Synced", "Sincronizada")) + "</span></span></label>";
      }).join("") + "</div></fieldset>" +
      '<p class="field__hint">' + t("A saving counts when the money left a chosen account. In the mockup the account filter works on December.", "Uma poupança conta quando o dinheiro saiu de uma conta escolhida. No protótipo o filtro de contas funciona em dezembro.") + "</p>" +
      '<div class="mo-detail__acts"><button type="button" class="btn btn--block" data-do="apply">' + t("Show", "Mostrar") + '</button><button type="button" class="btn btn--secondary btn--block" data-close>' + t("Cancel", "Cancelar") + "</button></div></div>";
  }

  /* -------------------------------------------------------- the month
   * The cascade as it is (approved, #5), and under it the new section. */
  function monthHTML() {
    var m = E.compute(E.txs, E.items), r = A.period(A.CUR);
    var rows = [["+", t("Income received", "Receita recebida"), plus(m.income)], ["−", t("Carried from November", "Trazido de novembro"), eur(E.CARRIED)],
      ["−", t("Fixed", "Fixos"), eur(-m.fixed)], ["−", t("Saving", "Poupança"), eur(-E.SAVING)], ["−", t("Variable", "Variáveis"), eur(-m.variable)],
      ["=", t("Free to spend", "Livre para gastar"), eur(m.toSpend), "sub"], ["−", t("Unplanned so far", "Fora do plano até agora"), eur(-m.unplanned)],
      ["−", t("Overrun", "Estouro"), eur(-m.over)], ["=", t("Free now", "Livre agora"), eur(m.free), "total"]];
    var hero = '<section class="card hero mo-hero"><a class="mo-hero__btn" href="' + lang("../month/month.html") + '"><span class="overline">' + t("Free now", "Livre agora") + '</span><span class="mo-hero__fig">' + figure(m.free, 44) + "</span></a>" +
      '<ul class="mo-hero__facts"><li><b>' + t("9 days", "9 dias") + "</b> " + t("to salary · 27 Dec", "até o salário · 27 dez") + "</li><li><b>" + eur(Math.round(m.free / 9)) + "</b> " + t("a day", "por dia") + "</li></ul></section>";
    var cz = '<section aria-label="' + t("The cascade", "A cascata") + '"><div class="section-title"><h2>' + t("The cascade", "A cascata") + '</h2><span class="caption">' + t("As approved in #5", "Como aprovada na #5") + '</span></div><div class="card card--flush"><ol class="cz cz--static an-cz">' +
      rows.map(function (x) { return '<li><div class="cz__row' + (x[3] ? " cz__row--" + x[3] : "") + '"><span class="cz__op">' + x[0] + '</span><span class="cz__body"><span class="cz__label">' + x[1] + '</span></span><span class="cz__val amount' + (x[0] === "+" ? " amount--in" : "") + '">' + x[2] + "</span></div></li>"; }).join("") + "</ol></div></section>";
    return hero + cz + whereItWent(r, q("where") || "3");
  }
  /* Where it went, under the cascade: 3 largest and the rest (assumed,
     decision 14), or 5, or the proportion bar only. */
  function whereItWent(r, how, compact) {
    var list = catRows(r), n = how === "5" ? 5 : 3, top = list.slice(0, n), rest = list.slice(n).reduce(function (a, x) { return a + x.v; }, 0), body;
    if (how === "bar") {
      var fills = [T.triangle, T.square, T.half, T.circle], k = 0, sv = "", legend = "";
      list.slice(0, 4).concat([{ c: { name: t("The rest", "O resto") }, v: list.slice(4).reduce(function (a, x) { return a + x.v; }, 0), rest: true }]).forEach(function (x, j) {
        var nn = Math.max(1, Math.round(x.v / r.spent * 40)), fill = x.rest ? "var(--ink-3)" : fills[j];
        for (var z = 0; z < nn; z++, k++) sv += DM.cell("square", k + j * 0.6, 0, fill);
        legend += '<li><span class="ch-sw" style="background:' + fill + '"></span>' + esc(x.c.name) + " <b>" + pct(x.v, r.spent) + "</b></li>";
      });
      body = '<div class="an-where__bar"><svg viewBox="0 0 ' + (k + 2.6) + ' 1" aria-hidden="true">' + sv + '</svg><ul class="ch-legend an-legend">' + legend + "</ul></div>";
    } else {
      body = '<ol class="an-cats an-cats--mini">' + top.map(function (x) { return catRow(r, x); }).join("") +
        (rest ? '<li><a class="an-cat an-cat--rest" href="' + lang("analytics.html") + '"><span class="an-cat__lead">' + mark("circle", "var(--ink-3)", 10) + '</span><span class="an-cat__body"><span class="an-cat__name">' + t("The rest", "O resto") + '</span><span class="an-cat__meta">' + (list.length - n) + " " + t("categories", "categorias") + " · " + pct(rest, r.spent) + '</span></span><span class="an-cat__val amount">' + eur(-rest) + '</span><span class="cz__chev" aria-hidden="true">' + window.rahvoIcon("chevron") + "</span></a></li>" : "") + "</ol>";
    }
    return '<section class="an-where" aria-labelledby="where-h"><div class="section-title"><h2 id="where-h">' + t("Where it went", "Para onde foi") + '</h2><span class="caption">' + t("Spent so far ", "Gasto até agora ") + eur(r.spent) + "</span></div>" +
      '<div class="card card--flush">' + body + '<a class="an-more" href="' + lang("analytics.html") + '">' + t("All of it: categories, trends, projection", "Tudo: categorias, tendências, projeção") + " " + window.rahvoIcon("chevron") + "</a></div></section>";
  }

  /* ---------------------------------------------------------- the year */
  function yearHTML() {
    var y = A.year(), r = y.closed, all = A.range(A.S.first, A.CUR);
    var hero = '<section class="card hero an-yhero"><span class="overline">' + t("Kept this year, so far", "Guardado este ano, até agora") + '</span><span class="mo-hero__fig">' + figure(y.soFar.keptYear, 40) + "</span>" +
      '<ul class="mo-hero__facts"><li><b>' + eur(y.proj.keptYear) + "</b> " + t("projected at year end · estimate", "projetado no fim do ano · estimativa") + "</li><li>" + t("Kept + Left", "Guardado + Sobrou") + "</li></ul></section>";
    var table = '<div class="card card--flush"><table class="an-ytab"><thead><tr><th></th><th scope="col">' + t("So far", "Até agora") + '</th><th scope="col">' + t("With December, estimate", "Com dezembro, estimativa") + "</th></tr></thead><tbody>" +
      [[t("Came in", "Entrou"), plus(y.soFar.in), plus(y.proj.in), " amount--in"], [t("Spent", "Gasto"), eur(-y.soFar.spent), eur(-y.proj.spent), ""], [t("Kept", "Guardado"), eur(-y.soFar.kept), eur(-y.proj.kept), ""],
        [t("Left", "Sobrou"), eur(y.soFar.left), eur(y.proj.left), ""], [t("Kept this year", "Guardado no ano"), eur(y.soFar.keptYear), eur(y.proj.keptYear), "", true]].map(function (x) {
        return "<tr" + (x[4] ? ' class="is-total"' : "") + '><th scope="row">' + x[0] + '</th><td class="amount' + x[3] + '">' + x[1] + '</td><td class="amount' + x[3] + '">' + x[2] + "</td></tr>";
      }).join("") + "</tbody></table></div>";
    var how = '<p class="an-note">' + t("The year is the 12 periods named after its months: 29 Dec 2025 to 26 Dec 2026, so it equals the sum of the periods you see in the month. January is partial: the history starts on 9 Jan. Projected: 11 closed periods as they were, and December at close (", "O ano são os 12 períodos com o nome dos seus meses: 29 dez 2025 a 26 dez 2026, então ele é igual à soma dos períodos que você vê no mês. Janeiro é parcial: o histórico começa em 9 jan. Projetado: 11 períodos fechados como foram, e dezembro no fechamento (") +
      eur(y.pr.spentAtClose) + t(" spent, ", " gastos, ") + eur(E.SAVING) + t(" kept as planned).", " guardados como planejado).") + " " +
      t("Projected is lower than so far: what December still has to spend and to keep comes out of its Left.", "O projetado é menor que o até agora: o que dezembro ainda vai gastar e guardar sai do seu Sobrou.") + "</p>" +
      '<div class="banner an-banner">' + mark("half", T.half, 18) + '<div class="grow"><b>' + t("Not projected: yearly bills.", "Não projetado: contas anuais.") + "</b> " + t("Something paid once a year that is not in the plan (car insurance, a tax) is in no usual, so the projection doesn't see it. Open decision 13.", "Algo pago uma vez por ano que não está no plano (seguro do carro, um imposto) não entra em nenhum habitual, então a projeção não o vê. Decisão em aberto 13.") + "</div></div>";
    return controls(all) + hero + '<section class="an-sec" aria-labelledby="y-h"><div class="section-title"><h2 id="y-h">' + t("The four lines", "As quatro linhas") + "</h2></div>" + table + how + "</section>" +
      '<div class="an-cols"><div class="stack-lg">' + categories(all) + '</div><div class="stack-lg"><section class="an-sec"><div class="section-title"><h2>' + t("Twelve periods", "Doze períodos") + '</h2><span class="caption">' + t("Tap a period", "Toque em um período") + '</span></div><div class="card">' + trendBlock(null) + "</div></section>" + "</div></div>";
  }

  /* ------------------------------------------------------- the screen */
  function current() {
    if (state === "range") { var n = q("n") === "3" ? 3 : 6; return A.range(A.CUR - n + 1, A.CUR); }
    if (state === "closed") { var p = +q("p"); if (!(p >= 0 && p < A.CUR)) p = 10; return A.period(p); }
    return A.period(A.CUR);
  }
  function screenHTML() {
    if (state === "month") return monthHTML();
    if (state === "year") return yearHTML();
    var r = current();
    var right = (r.list ? "" : trend(r)) + (r.open && !r.list ? projCard() : r.list ? '<section class="an-sec"><div class="section-title"><h2>' + t("Is it changing?", "Está mudando?") + '</h2></div><div class="card">' + trendBlock(null) + "</div></section>" : closedNote(r)) + leftOut(r);
    return controls(r) + '<div class="an-cols"><div class="stack-lg">' + headline(r) + categories(r) + '</div><div class="stack-lg">' + right + "</div></div>" + table();
  }
  function closedNote(r) {
    return '<section class="an-sec"><div class="section-title"><h2>' + t("Where did it land?", "Onde parou?") + '</h2></div><div class="card an-proj"><p class="overline">' + r.p.name + t(", closed", ", fechado") + '</p><p class="an-proj__fig amount' + (r.left < 0 ? " amount--bad" : "") + '">' + eur(r.left) + "</p>" +
      '<p class="an-proj__sub">' + t("Left: the actual figure. A closed period has no projection.", "Sobrou: o número real. Um período fechado não tem projeção.") + "</p></div>" + yearTeaser() + "</section>";
  }

  function detailFor(key) {
    var r = current();
    if (key.indexOf("cat:") === 0) return catDetail(r, key.slice(4));
    if (key === "picker") return picker();
    return lineDetail(r, key);
  }
  /* Desktop: the panel lies over the other column, beside what was clicked,
   * without moving the page. Phone: the bottom sheet, as before. */
  var from = null;
  function place() {
    var panel = sheet.querySelector(".sheet__panel");
    if (!window.matchMedia("(min-width: 1100px)").matches) { panel.style.left = panel.style.width = ""; return; }
    var cols = main.querySelectorAll(".an-cols > *"), col = null;
    if (cols.length === 2) col = from && cols[1].contains(from) ? cols[0] : cols[1];
    var box = col ? col.getBoundingClientRect() : null, mr = main.getBoundingClientRect();
    var w = box ? box.width : Math.min(440, mr.width), l = box ? box.left : mr.right - w;
    panel.style.left = Math.round(l) + "px"; panel.style.width = Math.round(w) + "px";
  }
  function open(key, el) {
    from = el || null;
    opened = key.indexOf("cat:") === 0 ? key.slice(4) : null;
    sheetBody.innerHTML = '<div class="mo-sheet__close"><button class="icon-btn" type="button" data-close aria-label="' + t("Close", "Fechar") + '">✕</button></div>' + detailFor(key);
    sheet.classList.add("is-open");
    document.documentElement.classList.add("an-open");
    place();
    main.querySelectorAll(".an-cat").forEach(function (b) { b.setAttribute("aria-current", b.dataset.cat === opened ? "true" : "false"); });
  }
  function shut() {
    sheet.classList.remove("is-open"); opened = null;
    document.documentElement.classList.remove("an-open");
    main.querySelectorAll(".an-cat").forEach(function (b) { b.setAttribute("aria-current", "false"); });
  }
  function draw() { main.innerHTML = screenHTML(); }

  /* ---------------------------------------------------- the page around */
  var NOTES = {
    month: [
      t("The month keeps its cascade as approved. Under it, a new section: Where it went, the 3 largest categories so far, the rest, and the way into analytics.", "O mês mantém a cascata como aprovada. Embaixo, uma seção nova: Para onde foi, as 3 maiores categorias até agora, o resto, e a entrada para as análises."),
      t("Analytics is not a sixth place (open decision 1). On the desktop it also has its own line in the sidebar, under Month.", "Análises não é um sexto lugar (decisão em aberto 1). No desktop ela também tem uma linha na barra lateral, abaixo de Mês."),
      t("A category above its usual gets the yellow ◗ and a chip, as the month's “heavier than usual” signal: same thresholds, so the two never disagree.", "Uma categoria acima do habitual ganha o ◗ amarelo e um selo, como o sinal “mais pesado que o normal” do mês: mesmos limites, então os dois nunca discordam.")],
    screen: [
      t("Three questions, top to bottom: where did it go (categories), is it changing (the trend and the usual), where will it land (the projection).", "Três perguntas, de cima para baixo: para onde foi (categorias), está mudando (a tendência e o habitual), onde vai parar (a projeção)."),
      t("Every figure opens what is behind it: a category its sub-categories, where it was spent and its transactions; a line of the four its parts; the projection its method.", "Todo número abre o que está por trás: uma categoria suas subcategorias, onde foi gasto e suas transações; uma das quatro linhas suas partes; a projeção seu método."),
      t("Phone: one column, details in a bottom sheet, 6 periods in the trend. Desktop: categories beside the trend, details in a panel on the right, 12 periods, and the table of categories by period.", "Celular: uma coluna, detalhes num painel que sobe, 6 períodos na tendência. Desktop: categorias ao lado da tendência, detalhes num painel à direita, 12 períodos, e a tabela de categorias por período."),
      t("A value that doesn't exist yet is a dash: no usual before 3 closed periods, no projection before day 5.", "Um valor que ainda não existe é um traço: sem habitual antes de 3 períodos fechados, sem projeção antes do dia 5.")]
  };
  function frame() {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "month.html", transactions: "../entry/transactions.html", review: "../shell/review.html", accounts: "../entry/accounts.html", settings: "../shell/settings.html" };
    var word = state === "month" ? t("December", "Dezembro") : t("Analytics", "Análises"), title = document.querySelector(".topbar__title");
    document.documentElement.lang = t("en", "pt-BR");
    document.title = "Rahvo · " + word;
    title.innerHTML = '<span class="sr-only">' + word + "</span>" + DM.svg(word.normalize("NFD").replace(/[̀-ͯ]/g, "").toUpperCase(), { shape: "perglyph", glyphShapes: ["square", "circle", "diamond", "triangle"], height: "1em" });
    Object.keys(names).forEach(function (k) {
      var a = document.querySelector(".nav__item--" + k);
      a.setAttribute("href", lang(to[k]));
      a.lastElementChild.textContent = names[k];
    });
    // Analytics in the sidebar, under Month (desktop only)
    var m = document.querySelector(".nav__item--month");
    m.insertAdjacentHTML("afterend", '<a class="nav__item nav__item--analytics" href="' + lang("analytics.html") + '"' + (state !== "month" ? ' aria-current="page"' : "") + '><span class="nav__icon">' +
      '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.75" stroke-linecap="round" aria-hidden="true"><path d="M5 20V12M10 20V6M15 20v-9M20 20V9"/></svg></span><span>' + t("Analytics", "Análises") + "</span></a>");
    if (state !== "month") m.removeAttribute("aria-current");
    document.querySelector(".nav").setAttribute("aria-label", t("Main", "Principal"));
    document.querySelector(".nav__logo").setAttribute("href", lang("month.html"));
    var gear = document.querySelector(".topbar__settings");
    if (gear) gear.outerHTML = '<a class="mo-account" href="../month/calendar.html#account" aria-label="' + t("Account and settings · Alex", "Conta e ajustes · Alex") + '"><span class="avatar" aria-hidden="true">A</span></a>';
    if (state !== "month") title.insertAdjacentHTML("beforebegin", '<a class="icon-btn en-back" href="' + lang("month.html") + '" aria-label="' + t("Back to the month", "Voltar ao mês") + '">' + window.rahvoIcon("back") + "</a>");
    else title.insertAdjacentHTML("afterend", '<span class="mo-period"><span class="icon-btn" aria-disabled="true">' + window.rahvoIcon("back") + '</span><span class="icon-btn" aria-disabled="true">' + window.rahvoIcon("back") + "</span></span>");
    var r = state === "month" ? null : state === "year" ? null : current();
    document.querySelector(".mo-sub").textContent = state === "month" ? t("27 Nov – 26 Dec · day 22 of 30", "27 nov – 26 dez · dia 22 de 30") : state === "year" ? t("2026 · the 12 periods named Jan to Dec", "2026 · os 12 períodos de jan a dez") : periodSub(r);
    document.querySelector(".dn ul").innerHTML = NOTES[state === "month" ? "month" : "screen"].concat(EXTRA[state] ? [EXTRA[state]] : []).map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button"; b.textContent = t("EN → PT", "PT → EN"); b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", E.switchLang);
    document.querySelector(".mock").appendChild(b);
  }
  var EXTRA = {
    closed: t("A closed period: Spent and its usual for a whole period; no projection, Left is the actual figure. The arrows move between periods; the trend's columns too.", "Um período fechado: Gasto e seu habitual de um período inteiro; sem projeção, Sobrou é o número real. As setas andam entre os períodos; as colunas da tendência também."),
    range: t("A range adds periods up: sums, never averages. There is no “usual” for a range, so no category is marked.", "Um intervalo soma períodos: somas, nunca médias. Não há “habitual” para um intervalo, então nenhuma categoria é marcada."),
    year: t("The year as assumed in decision 2: the 12 periods named after its months. Its headline is Kept this year: Kept plus Left.", "O ano como suposto na decisão 2: os 12 períodos com o nome dos seus meses. O destaque é Guardado no ano: Guardado mais Sobrou."),
    young: t("History began in September (partial), so only October and November are closed: no usual yet, and the projection uses this period's pace, labelled Rough.", "O histórico começou em setembro (parcial), então só outubro e novembro fecharam: ainda sem habitual, e a projeção usa o ritmo deste período, marcada Aproximada."),
    early: t("Day 3: too little to project. The usual at day 3 is still shown.", "Dia 3: pouco demais para projetar. O habitual no dia 3 ainda aparece."),
    late: t("The salary is late (spec 04): the period has no end date, so the projection says so and projects to today.", "O salário atrasou (spec 04): o período não tem data de fim, então a projeção diz isso e projeta até hoje."),
    nocat: t("No category is a line like any other, never hidden, so the total adds up. It opens the uncategorised transactions, where you categorise them (the categories design, #46, decides how).", "Sem categoria é uma linha como as outras, nunca escondida, para o total fechar. Ela abre as transações sem categoria, onde você as categoriza (o design de categorias, #46, decide como)."),
    picker: t("One sheet for the periods and the accounts. A range is consecutive periods; no custom dates that cut a period in two.", "Um painel para os períodos e as contas. Um intervalo são períodos seguidos; sem datas livres que cortem um período ao meio.")
  };

  var STARTS = {
    young: function () { A.S.first = 8; },
    early: function () { A.S.today = "2026-11-29"; },
    late: function () { A.S.today = "2026-12-31"; A.S.late = true; }
  };

  document.addEventListener("DOMContentLoaded", function () {
    DM = window.rahvoDM; T = DM.tint;
    /* options.html draws some of these views inline, without the screen. */
    window.rahvoAnViews = {
      trend: function (alt) { return trendBlock(A.CUR, { alt: alt }); },
      where: function (how) { return whereItWent(A.period(A.CUR), how); },
      late: STARTS.late
    };
    if (!document.getElementById("an-main")) return;
    state = document.body.dataset.state;
    if (STARTS[state]) STARTS[state]();
    main = document.getElementById("an-main"); sheet = document.querySelector(".an-sheet"); sheetBody = sheet.querySelector(".mo-sheet-body");
    frame();
    draw();
    if (location.hash.length > 1 && location.hash !== "#picker") { var h = document.getElementById(location.hash.slice(1)); if (h) window.scrollTo(0, h.getBoundingClientRect().top + window.scrollY - 72); }
    var first = q("c") || { category: "eating", nocat: "none" }[state];
    if (first) open("cat:" + first, main.querySelector('[data-cat="' + first + '"]'));
    if (state === "picker" || location.hash === "#picker") open("picker");

    document.addEventListener("click", function (e) {
      var c = e.target.closest("[data-cat]");
      if (c) { e.preventDefault(); open("cat:" + c.dataset.cat, c); return; }
      var l = e.target.closest("[data-line]");
      if (l) { e.preventDefault(); open(l.dataset.line, l); return; }
      var d = e.target.closest("[data-do]");
      if (d && d.dataset.do === "picker") { open("picker", d); return; }
      if (d && d.dataset.do === "apply") {
        var go = sheet.querySelector('input[name="range"]:checked').value, accs = [].map.call(sheet.querySelectorAll('input[name="acc"]:checked'), function (x) { return x.value; });
        var here = state === "range" ? "range.html?n=" + (q("n") === "3" ? 3 : 6) : state === "year" ? "year.html" : "analytics.html";
        if (go !== here && !(go === "analytics.html" && ["open", "picker", "category", "nocat"].indexOf(state) >= 0)) { location.href = lang(go); return; }
        A.S.accounts = accs.length === 4 || !accs.length ? null : accs;
        shut(); draw(); return;
      }
      if (d && d.dataset.do === "categorise") { d.outerHTML = '<span class="caption">' + t("Designed in #46", "Desenhado na #46") + "</span>"; return; }
      if (e.target.closest("[data-close]") || e.target.closest(".sheet__scrim")) shut();
    });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape") shut(); });
    window.addEventListener("resize", function () { if (sheet.classList.contains("is-open")) place(); });
  });
})();
