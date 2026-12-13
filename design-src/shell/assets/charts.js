/* Rahvo mockups: chart ideas for direction B, drawn in the matrix.
 *
 * Every chart is cells: the same nine shapes as the rest of B, each shape
 * keeping its meaning (● money in, ■ fixed, ▲ spending, ◗ left / attention,
 * ◆ over). Data is made up but adds up: December, day 13 of 31.
 * Hover (or focus) a cell for its value. */
(function () {
  "use strict";
  var DM = window.rahvoDM;
  var INK = "var(--ink)", INK3 = "var(--ink-3)", DOT = "var(--dot)";
  var T = DM.tint;

  /* ------------------------------------------------------------- the data */
  var TODAY = 13, DAYS = 31;
  var SPEND = [42, 18, 65, 30, 0, 88, 51, 22, 47, 0, 73, 96, 66];            // sum 598
  var FIXED = [
    { day: 1, name: "Rent", eur: 850 }, { day: 3, name: "Electricity and water", eur: 140 },
    { day: 5, name: "Phone", eur: 25 }, { day: 8, name: "Transport pass", eur: 55 },
    { day: 15, name: "Gym", eur: 35 }, { day: 18, name: "Streaming", eur: 15 },
    { day: 22, name: "Home insurance", eur: 120 }
  ];                                                                       // sum 1,240
  var NOV_CUM = [30, 75, 120, 160, 190, 260, 300, 350, 410, 450, 520, 590, 640, 680, 730, 790, 840,
    880, 930, 990, 1040, 1080, 1130, 1170, 1200, 1240, 1270, 1290, 1300, 1310];
  var CATS = [
    { name: "Groceries", eur: 214, budget: 450 }, { name: "Eating out", eur: 126, budget: 120 },
    { name: "Transport", eur: 88, budget: 150 }, { name: "Shopping", eur: 74, budget: 200 },
    { name: "Health", eur: 41 }, { name: "Other", eur: 55 }
  ];
  var MONTHS = [
    { m: "Jul", inc: 2150, out: 2040 }, { m: "Aug", inc: 2150, out: 2310 }, { m: "Sep", inc: 2150, out: 1980 },
    { m: "Oct", inc: 2380, out: 2050 }, { m: "Nov", inc: 2150, out: 1950 }, { m: "Dec", inc: 2150, out: 1668, proj: 2380 }
  ];

  var SPLIT = [
    { name: "Fixed", eur: 1240, pct: 58, fill: "var(--c-blue)" },
    { name: "Spent", eur: 598, pct: 28, fill: "var(--c-orange)" },
    { name: "Free now", eur: 312, pct: 14, fill: "var(--c-yellow)" }
  ];
  function legend() {
    return '<ul class="ch-legend">' + SPLIT.map(function (p) {
      return '<li><span class="ch-sw" style="background:' + p.fill + '"></span>' + p.name + " <b>" + eur(p.eur) + "</b> <i>" + p.pct + "%</i></li>";
    }).join("") + "</ul>";
  }
  function eur(n) { return (n < 0 ? "−€" : "€") + Math.abs(Math.round(n)).toLocaleString("en-IE"); }
  function balanceSeries() {
    var b = 420, out = [];
    for (var d = 1; d <= TODAY; d++) {
      if (d === 1) b += 2150;
      FIXED.forEach(function (f) { if (f.day === d) b -= f.eur; });
      b -= SPEND[d - 1];
      out.push(b);
    }
    return out;                                                            // day 13: 902
  }

  /* ------------------------------------------------------------ drawing */
  function svg(w, h, body, label, cls) {
    return '<svg class="ch__svg' + (cls ? " " + cls : "") + '" viewBox="-0.15 -0.15 ' + (w + 0.3) + " " + (h + 0.3) +
      '" role="img" aria-label="' + label + '">' + body + "</svg>";
  }
  // One cell; with a tip it gets a hit area a little larger than the mark.
  function c(shape, x, y, fill, tip, scale) {
    var mark = DM.cell(shape, x, y, fill);
    if (scale && scale !== 1) {
      var cx = x + 0.5, cy = y + 0.5;
      mark = '<g transform="translate(' + cx + " " + cy + ") scale(" + scale.toFixed(2) + ") translate(" + -cx + " " + -cy + ')">' + mark + "</g>";
    }
    if (!tip) return mark;
    return '<g class="ch__hit" tabindex="0" data-tip="' + tip + '"><rect x="' + x + '" y="' + y + '" width="1" height="1" fill="transparent"/>' + mark + "</g>";
  }
  function txt(x, y, s, anchor, cls) {
    return '<text x="' + x + '" y="' + y + '" class="ch__t' + (cls ? " " + cls : "") + '"' + (anchor ? ' text-anchor="' + anchor + '"' : "") + ">" + s + "</text>";
  }
  function row(label, svgHtml, value) {
    return '<div class="ch-row"><span class="ch-row__label">' + label + "</span>" + svgHtml + '<span class="ch-row__val">' + value + "</span></div>";
  }

  var CHARTS = {
    /* 1. Free now: one number, before any chart. */
    headline: function () {
      return '<div class="ch-hero"><p class="overline">Free now</p>' +
        '<div class="ch-hero__fig">' + DM.svg("€312", { shape: "perglyph", glyphShapes: ["half"], tint: true, height: "64px" }) + "</div>" +
        '<p class="ch-hero__sub">€42 less spent than by 13 November · 18 days to go</p></div>';
    },

    /* 2. Where the money went: the cascade (rendered by mockup.js). */

    /* 3. Spending by category: rows of triangles, one per €10. */
    categories: function () {
      var max = 22;
      return CATS.map(function (k) {
        var n = Math.round(k.eur / 10), body = "";
        for (var x = 0; x < max; x++) body += x < n ? c("triangle", x, 0, T.triangle, k.name + " · " + eur(k.eur)) : c("circle", x, 0, DOT, null, 0.35);
        return row(k.name, svg(max, 1, body, k.name + ": " + eur(k.eur)), eur(k.eur));
      }).join("") + '<p class="ch-key">▲ = €10</p>';
    },

    /* 4. Budgets: 20 cells each, a line where the month is. */
    budgets: function () {
      var pace = TODAY / DAYS;
      return CATS.filter(function (k) { return k.budget; }).map(function (k) {
        var used = k.eur / k.budget, n = Math.round(used * 20), body = "";
        var status = used > 1 ? "over" : used > pace + 0.1 ? "ahead" : "fine";
        var shape = status === "ahead" ? "half" : "square";
        for (var x = 0; x < Math.max(20, n); x++) {
          if (x >= 20) body += c("diamond", x, 0, T.diamond, "Over by " + eur(k.eur - k.budget));
          else if (x < n) body += c(shape, x, 0, T[shape], eur(k.eur) + " of " + eur(k.budget));
          else body += c("ring", x, 0, DOT, eur(k.budget - k.eur) + " left");
        }
        body += '<rect class="ch__pace" x="' + (20 * pace).toFixed(2) + '" y="-0.15" width="0.12" height="1.3"/>';
        var val = eur(k.eur) + ' <span>/ ' + eur(k.budget) + "</span>";
        return row(k.name, svg(22, 1, body, k.name + ": " + eur(k.eur) + " of " + eur(k.budget)), val);
      }).join("") + '<p class="ch-key">■ on track · ◗ ahead of the month · ◆ over · <b>|</b> day 13 of 31</p>';
    },

    /* 5–7. Share of the income: three ways, one shape per chart. Colour
       tells the parts apart, and every part is labelled with its value. */
    // 5a. A 100% bar: 50 square cells in one row, a gap between parts.
    splitbar: function () {
      var n = 50, body = "", x = 0, labels = "";
      SPLIT.forEach(function (p, i) {
        var k = Math.round(p.pct / 2);
        for (var j = 0; j < k; j++, x++) body += c("square", x + i, 0, p.fill, p.name + " · " + eur(p.eur) + " · " + p.pct + "%");
        labels += '<li style="flex:' + k + '"><span class="ch-sw" style="background:' + p.fill + '"></span>' + p.name + "<b>" + eur(p.eur) + "</b><i>" + p.pct + "%</i></li>";
      });
      return svg(n + SPLIT.length - 1, 1, body, "Of €2,150 in: fixed 58%, spent 28%, free now 14%") +
        '<ul class="ch-split">' + labels + "</ul>";
    },

    // 5b. 100 dots, one per percent, filled in reading order.
    dots100: function () {
      var body = "", i = 0;
      SPLIT.forEach(function (p) {
        for (var j = 0; j < p.pct; j++, i++) body += c("circle", i % 10, Math.floor(i / 10), p.fill, p.name + " · " + p.pct + "%", 0.86);
      });
      return '<div class="ch-ring">' + svg(10, 10, body, "100 dots: 58 fixed, 28 spent, 14 free now", "ch__svg--sq") + legend() + "</div>";
    },

    // 5c. Solid arcs: one track per part, each filled to its share.
    arcs: function () {
      var cx = 7, cy = 7, body = "";
      SPLIT.forEach(function (p, i) {
        var r = 6 - i * 1.6, end = p.pct / 100;
        body += '<circle cx="' + cx + '" cy="' + cy + '" r="' + r + '" fill="none" stroke="var(--dot)" stroke-width=".18" stroke-dasharray="0 .42" stroke-linecap="round"/>';
        var a = end * 2 * Math.PI, x = cx + r * Math.sin(a), y = cy - r * Math.cos(a);
        body += '<g class="ch__hit" tabindex="0" data-tip="' + p.name + " · " + eur(p.eur) + " · " + p.pct + '%"><path d="M' + cx + " " + (cy - r) + "A" + r + " " + r + " 0 " + (end > 0.5 ? 1 : 0) + " 1 " + x.toFixed(3) + " " + y.toFixed(3) +
          '" fill="none" stroke="' + p.fill + '" stroke-width=".9"/></g>';
      });
      body += txt(cx, cy + 0.25, "€2,150", "middle", "ch__t--mid");
      return '<div class="ch-ring">' + svg(14, 14, body, "Arcs: fixed 58%, spent 28%, free now 14% of €2,150", "ch__svg--sq") + legend() + "</div>";
    },

    /* 7. Calendar: one cell a day, the triangle grows with the spending. */
    calendar: function () {
      var body = "", off = 1, max = 96;                                     // 1 December 2026 is a Tuesday
      "MTWTFSS".split("").forEach(function (d, i) { body += txt(i + 0.5, 0.7, d, "middle"); });
      for (var d = 1; d <= DAYS; d++) {
        var i = d - 1 + off, x = i % 7, y = Math.floor(i / 7) + 1;
        if (d > TODAY) body += c("circle", x, y, DOT, d + " Dec · to come", 0.3);
        else if (!SPEND[d - 1]) body += c("ring", x, y, INK3, d + " Dec · nothing spent", 0.55);
        else body += c("triangle", x, y, T.triangle, d + " Dec · " + eur(SPEND[d - 1]), 0.4 + 0.6 * Math.sqrt(SPEND[d - 1] / max));
        if (d === TODAY) body += '<rect class="ch__today" x="' + (x + 0.04) + '" y="' + (y + 0.04) + '" width=".92" height=".92"/>';
      }
      return svg(7, 6, body, "December so far: spending per day, highest €96 on the 12th", "ch__svg--cal") +
        '<p class="ch-key">▲ bigger = more spent · ○ nothing spent · · to come · □ today</p>';
    },

    /* 8. Balance over the month: a line of dots over a faint area. */
    balance: function () {
      var bal = balanceSeries(), rows = 12, step = 175, body = "";
      function yOf(v) { return Math.max(0, Math.min(rows - 1, Math.round((1925 - v) / step))); }
      var last = bal[TODAY - 1], end = 380;
      for (var d = 1; d <= DAYS; d++) {
        var x = d - 1, v = d <= TODAY ? bal[d - 1] : last + (end - last) * (d - TODAY) / (DAYS - TODAY), y = yOf(v);
        for (var yy = y + 1; yy < rows; yy++) body += c("circle", x, yy, d <= TODAY ? "color-mix(in srgb, var(--c-green) 22%, transparent)" : DOT, null, 0.6);
        body += d <= TODAY ? c("circle", x, y, T.circle, d + " Dec · " + eur(v)) : c("ring", x, y, INK3, d + " Dec · about " + eur(v) + " if the pace holds");
      }
      return '<div class="ch-axis"><span>€2k</span><span>€1k</span><span>€0</span></div>' +
        svg(DAYS, rows, body, "Balance: €1,678 after payday, €902 today, about €380 by the 31st if the pace holds", "ch__svg--wide") +
        '<p class="ch-key">● balance so far · ○ if the pace holds · day 1 → 31</p>';
    },

    /* 9. This month against last month, same day. */
    pace: function () {
      var rows = 7, step = 220, body = "", cum = 0;
      function yOf(v) { return Math.max(0, Math.min(rows - 1, rows - 1 - Math.round(v / step))); }
      for (var d = 1; d <= 30; d++) body += c("circle", d - 1, yOf(NOV_CUM[d - 1]), INK3, d + " Nov · " + eur(NOV_CUM[d - 1]) + " spent", 0.45);
      for (d = 1; d <= TODAY; d++) { cum += SPEND[d - 1]; body += c("triangle", d - 1, yOf(cum), T.triangle, d + " Dec · " + eur(cum) + " spent"); }
      body += '<rect class="ch__pace" x="' + (TODAY - 0.06) + '" y="-0.15" width="0.12" height="' + (rows + 0.3) + '"/>';
      return '<div class="ch-axis"><span>€1.3k</span><span>€660</span><span>€0</span></div>' +
        svg(DAYS, rows, body, "Spending so far: €598 by 13 December, €640 by 13 November", "ch__svg--wide") +
        '<p class="ch-key">▲ December · • November · by the 13th: <b>€598</b> against <b>€640</b></p>';
    },

    /* 10. Six months: money in and out, side by side, one cell per €200. */
    months: function () {
      var rows = 13, body = "", w = MONTHS.length * 3;
      MONTHS.forEach(function (m, i) {
        var x = i * 3, nIn = Math.round(m.inc / 200), nOut = Math.round(m.out / 200), nProj = m.proj ? Math.round(m.proj / 200) : 0;
        for (var k = 0; k < nIn; k++) body += c("circle", x, rows - 1 - k, T.circle, m.m + " · in " + eur(m.inc));
        for (k = 0; k < Math.max(nOut, nProj); k++) body += k < nOut
          ? c("triangle", x + 1, rows - 1 - k, m.out > m.inc ? T.diamond : T.triangle, m.m + " · out " + eur(m.out) + (m.proj ? " so far" : ""))
          : c("ring", x + 1, rows - 1 - k, INK3, m.m + " · about " + eur(m.proj) + " by the 31st");
        body += txt(x + 1, rows + 1.1, m.m.toUpperCase(), "middle");
      });
      return svg(w, rows + 1.4, body, "Six months of money in and out; August spent €160 more than came in", "ch__svg--months") +
        '<p class="ch-key">● in · ▲ out · <span class="ch-red">▲</span> out more than in (Aug) · ○ December, if the pace holds · one cell = €200</p>';
    },

    /* 11. Fixed costs on the month's strip. */
    fixed: function () {
      var body = "";
      for (var d = 1; d <= DAYS; d++) {
        var f = FIXED.filter(function (k) { return k.day === d; })[0];
        if (f) body += d <= TODAY ? c("square", d - 1, 0, T.square, d + " Dec · " + f.name + " " + eur(f.eur) + " · paid")
                                  : c("ring", d - 1, 0, T.square, d + " Dec · " + f.name + " " + eur(f.eur) + " · to come");
        else body += c("circle", d - 1, 0, DOT, null, 0.3);
      }
      body += '<rect class="ch__pace" x="' + (TODAY - 0.06) + '" y="-0.15" width="0.12" height="1.3"/>';
      var next = FIXED.filter(function (k) { return k.day > TODAY; }).map(function (k) {
        return "<li><span>" + k.day + " Dec</span>" + k.name + "<b>" + eur(k.eur) + "</b></li>";
      }).join("");
      return svg(DAYS, 1, body, "Fixed costs: €1,070 paid, €170 to come", "ch__svg--wide") +
        '<ul class="ch-list">' + next + "</ul>";
    },

    /* 12. Sparklines next to accounts. */
    sparks: function () {
      var cur = balanceSeries();
      var accounts = [
        { name: "Current account", v: 902, s: cur.concat([]) },
        { name: "Savings", v: 4600, s: [4200, 4200, 4200, 4300, 4300, 4300, 4300, 4400, 4400, 4400, 4500, 4500, 4600] },
        { name: "Credit card", v: -238, s: [-40, -90, -90, -150, -150, -210, -260, -310, -40, -60, -120, -180, -238] }
      ];
      return accounts.map(function (a) {
        var lo = Math.min.apply(null, a.s), hi = Math.max.apply(null, a.s), body = "";
        a.s.forEach(function (v, i) {
          var y = hi === lo ? 1 : Math.round((hi - v) / (hi - lo) * 3), last = i === a.s.length - 1;
          body += c("circle", i, y, last ? (a.v < 0 ? T.diamond : T.circle) : INK, (i + 1) + " Dec · " + eur(v), last ? 1 : 0.7);
        });
        return row(a.name, svg(13, 4, body, a.name + ": " + eur(a.v), "ch__svg--spark"), eur(a.v));
      }).join("");
    }
  };

  /* A tooltip for every cell that has a value. */
  function tooltip() {
    var tip = document.createElement("div");
    tip.className = "ch-tip"; tip.hidden = true; tip.setAttribute("role", "status");
    document.body.appendChild(tip);
    function show(e) {
      var g = e.target.closest && e.target.closest("[data-tip]");
      if (!g) { tip.hidden = true; return; }
      var r = g.getBoundingClientRect();
      tip.textContent = g.getAttribute("data-tip"); tip.hidden = false;
      tip.style.left = Math.round(r.left + r.width / 2 + window.scrollX) + "px";
      tip.style.top = Math.round(r.top + window.scrollY - 8) + "px";
    }
    document.addEventListener("mouseover", show);
    document.addEventListener("focusin", show);
    document.addEventListener("mouseleave", function () { tip.hidden = true; });
  }

  document.addEventListener("DOMContentLoaded", function () {
    document.querySelectorAll("[data-chart]").forEach(function (el) {
      var f = CHARTS[el.getAttribute("data-chart")];
      if (f) el.innerHTML = f();
    });
    tooltip();
  });
})();
