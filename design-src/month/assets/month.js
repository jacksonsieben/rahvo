/*
 * Rahvo mockups: the month screen (issue #5, spec 04). Not app code.
 *
 * Every page here is the same screen in another state. The page picks its
 * state with <body data-state="normal|over|late|calendar|close">; this file
 * holds the made-up data of each state and works the cascade out from it with
 * the rules of spec 04, so every figure on a page adds up.
 *
 * Load after dotmatrix.js and mockup.js: its DOMContentLoaded handler runs
 * after theirs, once the navigation exists.
 */
(function () {
  "use strict";
  var DM = window.rahvoDM, T = DM.tint;
  var DOT = "var(--dot)", INK3 = "var(--ink-3)";
  var WIDE = "(min-width: 1100px)";

  /* --------------------------------------------------------------- money */
  function group(n) { return n.toFixed(2).replace(/\B(?=(\d{3})+(?!\d))/g, ","); }
  // −€1,232.40 · +€45.00 with sign "always"
  function eur(n, sign) {
    var s = n < 0 ? "−" : sign === "always" && n > 0 ? "+" : "";
    return s + "€" + group(Math.abs(n));
  }
  function sum(list, f) { return list.reduce(function (a, x) { return a + (f ? f(x) : x.amount); }, 0); }
  function r2(n) { return Math.round(n * 100) / 100; }

  /* ---------------------------------------------------------------- data
   * December 2026. The salary (Northwind Ltd, around the 27th) started the
   * period on 27 Nov; it ends on 26 Dec. All names and figures are invented. */
  function decPlan() {
    return {
      fixed: [
        { name: "Rent", planned: 850, actual: 850, paid: "1 Dec", day: 1 },
        { name: "Electricity and water", planned: 140, actual: 132.40, paid: "3 Dec", day: 3 },
        { name: "Phone", planned: 25, actual: 25, paid: "5 Dec", day: 5 },
        { name: "Transport pass", planned: 55, actual: 55, paid: "8 Dec", day: 8 },
        { name: "Gym", planned: 35, actual: 35, paid: "15 Dec", day: 15 },
        { name: "Streaming", planned: 15, actual: 15, paid: "18 Dec", day: 18 },
        { name: "Home insurance", planned: 120, actual: null, due: "22 Dec", day: 22 }
      ],
      saving: [
        { name: "Wise Jar", planned: 200, actual: 200, paid: "28 Nov", to: "Wise · Jar" },
        { name: "Emergency fund", planned: 100, actual: null, due: "20 Dec", to: "Savings account" }
      ],
      variable: [
        { name: "Groceries", planned: 400, actual: 268.30, n: 11 },
        { name: "Eating out", planned: 120, actual: 141.50, n: 6 },
        { name: "Transport", planned: 60, actual: 22.00, n: 3 },
        { name: "Personal", planned: 80, actual: 35.00, n: 2 }
      ]
    };
  }
  function find(list, name) { return list.filter(function (x) { return x.name === name; })[0]; }

  var SALARY = { who: "NL", title: "Salary · Northwind Ltd", acc: "Checking", amount: 2450, main: true };
  var DEC_INCOME = [
    Object.assign({}, SALARY, { date: "27 Nov" }),
    { who: "MS", title: "Marketplace sale", acc: "Checking", date: "9 Dec", amount: 45 }
  ];
  var DEC_UNPLANNED = [
    { who: "PH", title: "Pharmacy", acc: "Checking", date: "4 Dec", amount: 18.90 },
    { who: "BK", title: "Bookshop", acc: "Card", date: "7 Dec", amount: 24.00 },
    { who: "GF", title: "Birthday gift", acc: "Card", date: "12 Dec", amount: 39.00 },
    { who: "PK", title: "Parking", acc: "Card", date: "16 Dec", amount: 6.50 }
  ];
  var MAIN_INCOME = "Northwind Ltd · €2,200 – €2,700 · around the 27th";
  var NEXT_RULE = "the median day of the last six arrivals (27, 28, 27, 26, 27, 27 of their months), moved off weekends as the history does";

  function normal() {
    return {
      title: "December", sub: "27 Nov – 26 Dec · day 22 of 30",
      start: 27, len: 30, todayIdx: 22, today: "18 Dec",
      salary: { days: 9, date: "27 Dec" },
      income: DEC_INCOME.slice(), carried: { amount: -80, from: "November", share: "all of its result" },
      plan: decPlan(), unplanned: DEC_UNPLANNED.slice(), signals: []
    };
  }

  var STATES = {
    normal: normal,

    /* Day 26: a car repair and a heavy fortnight of groceries. Free now is
       negative and the month says by how much. */
    over: function () {
      var s = normal(), p = s.plan;
      s.sub = "27 Nov – 26 Dec · day 26 of 30"; s.todayIdx = 26; s.today = "22 Dec";
      s.salary = { days: 5, date: "27 Dec" };
      Object.assign(find(p.fixed, "Home insurance"), { actual: 120, paid: "22 Dec" });
      Object.assign(find(p.saving, "Emergency fund"), { actual: 100, paid: "20 Dec" });
      Object.assign(find(p.variable, "Groceries"), { actual: 446.20, n: 17 });
      Object.assign(find(p.variable, "Transport"), { actual: 38, n: 4 });
      Object.assign(find(p.variable, "Personal"), { actual: 62, n: 4 });
      s.unplanned = DEC_UNPLANNED.concat([{ who: "GA", title: "Garage · car repair", acc: "Checking", date: "19 Dec", amount: 180 }]);
      s.signals = ["heavier"];
      s.usual = 150;
      return s;
    },

    /* 31 Dec: the salary was expected 26–28 Dec and has not come. December
       stays open; nothing is invented. The insurance was never paid. */
    late: function () {
      var s = normal(), p = s.plan;
      s.sub = "27 Nov – open · day 35 · salary late"; s.len = 35; s.todayIdx = 35; s.today = "31 Dec";
      s.salary = null; s.late = { window: "26–28 Dec", since: "28 Dec" };
      Object.assign(find(p.fixed, "Home insurance"), { missing: true });
      Object.assign(find(p.saving, "Emergency fund"), { actual: 100, paid: "20 Dec" });
      Object.assign(find(p.variable, "Groceries"), { actual: 398.10, n: 16 });
      Object.assign(find(p.variable, "Transport"), { actual: 41, n: 4 });
      Object.assign(find(p.variable, "Personal"), { actual: 74, n: 3 });
      s.unplanned = DEC_UNPLANNED.concat([{ who: "TX", title: "Taxi", acc: "Card", date: "29 Dec", amount: 31 }]);
      s.signals = ["late", "missing"];
      return s;
    },

    /* No main income confirmed yet: periods are calendar months. In this
       history the salary lands on the 2nd. Rahvo suggests it. */
    calendar: function () {
      var s = normal();
      s.title = "December"; s.sub = "1–31 Dec · calendar month"; s.start = 1; s.len = 31; s.todayIdx = 18;
      s.salary = { days: 13, date: "31 Dec", calendar: true };
      s.income = [
        { who: "NL", title: "Northwind Ltd", acc: "Checking", date: "2 Dec", amount: 2450, suggested: true },
        DEC_INCOME[1]
      ];
      s.carried = null;
      s.signals = ["suggest"];
      return s;
    },

    /* 27 Nov, payday: November has just closed with −€80 and December
       starts. The carry choice is the first thing on the screen. */
    close: function () {
      var s = normal(), p = s.plan;
      s.sub = "27 Nov – 26 Dec · day 1 of 30"; s.todayIdx = 1; s.today = "27 Nov";
      s.salary = { days: 30, date: "27 Dec" };
      p.fixed.forEach(function (f) { f.actual = null; delete f.paid; f.due = f.day + " Dec"; });
      p.saving.forEach(function (f) { f.actual = null; delete f.paid; });
      p.saving[0].due = "28 Nov";
      p.variable.forEach(function (v) { v.actual = 0; v.n = 0; });
      s.income = [DEC_INCOME[0]];
      s.unplanned = [];
      s.closing = november();
      s.carried = { amount: -80, from: "November", share: "all of its result" };
      return s;
    }
  };

  /* November, closed: the result that December carries. */
  function november() {
    var p = decPlan();
    p.fixed.forEach(function (f, i) {
      f.paid = ["1 Nov", "3 Nov", "5 Nov", "8 Nov", null, "18 Nov", "22 Nov"][i];
      f.actual = f.paid ? f.planned : null;
      if (!f.paid) { f.missing = true; f.due = "15 Nov"; }
    });
    p.saving.forEach(function (f) { f.actual = f.planned; f.paid = f.name === "Wise Jar" ? "29 Oct" : "20 Nov"; });
    var nv = { Groceries: [455, 19], "Eating out": [141.50, 7], Transport: [41.30, 5], Personal: [51, 3] };
    p.variable.forEach(function (v) { v.actual = nv[v.name][0]; v.n = nv[v.name][1]; });
    return {
      title: "November", sub: "28 Oct – 26 Nov · closed", closed: true, start: 28, len: 30,
      income: [Object.assign({}, SALARY, { date: "28 Oct" })],
      carried: { amount: 35, from: "October", share: "all of its result" },
      plan: p,
      unplanned: [
        { who: "DE", title: "Dentist", acc: "Checking", date: "6 Nov", amount: 220 },
        { who: "TR", title: "Train tickets", acc: "Card", date: "13 Nov", amount: 96.40 },
        { who: "PH", title: "Pharmacy", acc: "Checking", date: "17 Nov", amount: 22.80 },
        { who: "CO", title: "Concert", acc: "Card", date: "21 Nov", amount: 32 }
      ],
      signals: []
    };
  }

  /* ------------------------------------------------------------ the rules
   * Spec 04, "How each line is computed". An item counts its planned amount
   * until it is paid, then its actual, never more than planned: what goes
   * over is on the overrun line only, so nothing is counted twice. At close,
   * variable envelopes count what was spent and unpaid fixed items count 0
   * (flagged). */
  function counted(it, kind, closed) {
    var has = it.actual != null && (kind === "variable" || it.paid);
    if (kind === "variable") return closed ? Math.min(it.actual, it.planned) : it.planned;
    if (closed) return has ? Math.min(it.actual, it.planned) : 0;
    return has ? Math.min(it.actual, it.planned) : it.planned;
  }
  function over(it) { return it.actual != null ? Math.max(0, r2(it.actual - it.planned)) : 0; }

  function compute(s) {
    var p = s.plan, L = {};
    L.income = sum(s.income);
    L.carried = s.carried ? s.carried.amount : 0;
    ["fixed", "saving", "variable"].forEach(function (k) {
      L[k] = r2(sum(p[k], function (it) { return counted(it, k, s.closed); }));
    });
    L.fts = r2(L.income + L.carried - L.fixed - L.saving - L.variable);
    L.unplanned = r2(sum(s.unplanned));
    L.overrun = r2(sum(p.fixed.concat(p.saving, p.variable), over));
    L.free = r2(L.fts - L.unplanned - L.overrun);
    return L;
  }

  /* ----------------------------------------------------- the line catalogue
   * Shapes keep their meaning from the approved charts: ● money in,
   * ■ fixed, ▲ spending, ◗ what is left, ◆ over. Saving gets the upright
   * bar (money put away); unplanned the quarter (spending outside the plan). */
  var LINES = [
    { k: "income",    op: "",  label: "Income received",       shape: "circle" },
    { k: "carried",   op: "±", label: "Carried",               shape: "bar" },
    { k: "fixed",     op: "−", label: "Fixed",                 shape: "square" },
    { k: "saving",    op: "−", label: "Saving",                shape: "vbar" },
    { k: "variable",  op: "−", label: "Variable",              shape: "triangle" },
    { k: "fts",       op: "=", label: "Free to spend",         shape: "half", sub: true },
    { k: "unplanned", op: "−", label: "Unplanned so far",      shape: "quarter" },
    { k: "overrun",   op: "−", label: "Overrun",               shape: "diamond" },
    { k: "free",      op: "=", label: "Free now",              shape: "half", total: true }
  ];

  function meta(k, s, L) {
    var p = s.plan;
    switch (k) {
      case "income":
        return s.income.length === 1 ? (s.income[0].main ? "Salary" : "1 credit") : (s.income.some(function (t) { return t.main; }) ? "Salary + " + (s.income.length - 1) + " other" : s.income.length + " credits");
      case "carried":
        return s.carried ? s.carried.share.charAt(0).toUpperCase() + s.carried.share.slice(1) + (s.closed ? "" : " · can be changed") : "Nothing to carry · first month";
      case "fixed": case "saving": {
        var items = p[k], done = items.filter(function (i) { return i.paid; }).length;
        var miss = items.filter(function (i) { return i.missing; }).length;
        if (s.closed) return done + " of " + items.length + (k === "fixed" ? " paid" : " done") + (miss ? " · " + miss + " never paid" : "");
        var left = sum(items.filter(function (i) { return !i.paid; }), function (i) { return i.planned; });
        return done + " of " + items.length + (k === "fixed" ? " paid" : " done") + (miss ? " · " + miss + " missing" : left ? " · " + eur(left) + " to come" : "");
      }
      case "variable":
        return s.closed ? "Spent " + eur(sum(p.variable, function (v) { return v.actual; })) + " · the rest returned"
          : eur(sum(p.variable, function (v) { return v.actual; })) + " spent of " + eur(sum(p.variable, function (v) { return v.planned; }));
      case "fts": return "What the plan leaves";
      case "unplanned":
        return s.unplanned.length ? s.unplanned.length + " expense" + (s.unplanned.length > 1 ? "s" : "") + " with no plan item" : "Nothing yet";
      case "overrun": {
        var o = p.fixed.concat(p.saving, p.variable).filter(function (i) { return over(i) > 0; });
        return o.length ? o.map(function (i) { return i.name; }).join(", ") + " over" : "Nothing over";
      }
      case "free":
        if (s.closed) return "The result of " + s.title;
        if (s.late) return "Salary late · expected " + s.late.window;
        return daysLine(s, L);
    }
  }
  function daysLine(s, L) {
    var d = s.salary;
    var a = d.days + " day" + (d.days > 1 ? "s" : "") + (d.calendar ? " to month end" : " to salary");
    return L.free > 0 ? a + " · " + eur(L.free / d.days) + " a day" : a;
  }

  /* Signed value as the cascade shows it: income and a positive carry with
     "+", the rest as what they take away. */
  function lineValue(k, L, s) {
    if (k === "carried" && !s.carried) return null;
    if (k === "income") return L.income;
    if (k === "carried") return L.carried;
    if (k === "fts" || k === "free") return L[k];
    return -L[k];
  }

  /* -------------------------------------------------- the waterfall cells
   * The approved cascade chart, one row per line: one cell ≈ €100, and
   * each step starts where the one above it leaves off. Below zero the
   * cells turn to ◆ and a mark shows where zero is. */
  function waterfall(s, L) {
    var U = 100, run = 0, spans = {}, lo = 0, hi = 0;
    LINES.forEach(function (ln) {
      var v = lineValue(ln.k, L, s), a, b;
      if (v === null) { spans[ln.k] = null; return; }
      if (ln.sub || ln.total) { a = Math.min(0, v); b = Math.max(0, v); run = v; }
      else { a = Math.min(run, run + v); b = Math.max(run, run + v); run += v; }
      spans[ln.k] = [a, b, v];
      lo = Math.min(lo, a); hi = Math.max(hi, b);
    });
    function col(v) { return Math.round((v - lo) / U); }
    var W = col(hi) + 1, zero = col(0), out = {};
    LINES.forEach(function (ln) {
      var sp = spans[ln.k], body = "";
      if (!sp) { out[ln.k] = ""; return; }
      var from = col(sp[0]), to = col(sp[1]);
      if (to === from && Math.abs(sp[2]) > 0.004) { if (sp[1] <= 0) from = to - 1; else to = from + 1; }
      for (var x = 0; x < W; x++) {
        var on = x >= from && x < to, shape = ln.shape;
        if (ln.k === "carried") shape = sp[2] >= 0 ? "circle" : "bar";
        var neg = x < zero;
        if (on && neg && (ln.total || ln.sub)) shape = "diamond";
        body += on ? DM.cell(shape, x, 0, shape === "bar" ? "var(--ink)" : T[shape]) : DM.cell("circle", x, 0, DOT).replace('r=".42"', 'r=".14"');
      }
      if (lo < 0) body += '<rect x="' + (zero - 0.04) + '" y="-0.2" width="0.08" height="1.4" fill="var(--ink-2)"/>';
      out[ln.k] = '<svg class="cz__cells" viewBox="0 -0.2 ' + W + ' 1.4" aria-hidden="true">' + body + "</svg>";
    });
    return out;
  }

  /* --------------------------------------------------------- render: rows */
  function cascadeHTML(s, L, opts) {
    opts = opts || {};
    var cells = waterfall(s, L);
    return '<ol class="cz' + (opts.static ? " cz--static" : "") + '" aria-label="' + s.title + ', step by step">' + LINES.map(function (ln) {
      var v = lineValue(ln.k, L, s);
      var label = ln.k === "carried" && s.carried ? "Carried from " + s.carried.from : ln.k === "free" && s.closed ? "Result" : ln.label;
      var bad = (ln.k === "free" || ln.k === "fts") && v < 0;
      var val = v === null ? "—" : ln.k === "income" || (ln.k === "carried" && v > 0) ? eur(v, "always") : eur(v);
      var cls = "cz__row" + (ln.sub ? " cz__row--sub" : "") + (ln.total ? " cz__row--total" : "") + (v === null ? " cz__row--none" : "");
      var tag = opts.static ? "div" : "button";
      return '<li><' + tag + (opts.static ? "" : ' type="button"') + ' class="' + cls + '" data-line="' + ln.k + '">' +
        '<span class="cz__op" aria-hidden="true">' + ln.op + "</span>" +
        '<span class="cz__body"><span class="cz__label">' + label + '</span><span class="cz__meta">' + meta(ln.k, s, L) + "</span></span>" +
        '<span class="cz__val amount' + (bad ? " amount--bad" : "") + (ln.k === "income" ? " amount--in" : "") + '">' + val + "</span>" +
        (opts.static ? "" : '<span class="cz__chev" aria-hidden="true">' + window.rahvoIcon("chevron") + "</span>") +
        '<span class="cz__bar">' + cells[ln.k] + "</span></" + tag + "></li>";
    }).join("") + "</ol>" + '<p class="cz__key">One cell ≈ €100 · ● in · ■ fixed · ▮ saving · ▲ variable · ◔ unplanned · ◆ over · ◗ free</p>';
  }

  /* --------------------------------------------------------- render: hero */
  function figure(n, h) {
    var sign = n < 0 ? "−" : "", parts = group(Math.abs(n)).split(".");
    return '<span class="figure" role="img" aria-label="' + eur(n) + '">' +
      '<span class="figure__cur">' + DM.svg(sign + "€", { height: Math.round(h * .5) + "px" }) + "</span>" +
      '<span class="figure__int">' + DM.svg(parts[0], { height: h + "px", shape: "square" }) + "</span>" +
      '<span class="figure__dec">' + DM.svg("." + parts[1], { height: Math.round(h * .5) + "px" }) + "</span></span>";
  }
  function heroHTML(s, L) {
    var bad = L.free < 0, facts;
    if (s.late) facts = '<li><b>Salary late</b> expected ' + s.late.window + "</li><li><b>—</b> a day until it comes</li>";
    else {
      var d = s.salary;
      facts = "<li><b>" + d.days + " day" + (d.days > 1 ? "s" : "") + "</b> " + (d.calendar ? "to month end · " + d.date : "to salary · " + d.date) + "</li>" +
        (bad ? "<li><b>Over by " + eur(-L.free) + "</b> this month</li>" : "<li><b>" + eur(L.free / d.days) + "</b> a day</li>");
    }
    return '<section class="card hero mo-hero' + (bad ? " hero--bad" : "") + '" aria-labelledby="free-now">' +
      '<button type="button" class="mo-hero__btn" data-line="free"><span class="overline" id="free-now">Free now</span>' +
      '<span class="mo-hero__fig">' + figure(L.free, 44) + "</span></button>" +
      '<ul class="mo-hero__facts">' + facts + "</ul></section>";
  }

  /* ------------------------------------------------------- render: signals */
  function banner(kind, icon, title, text, actions) {
    return '<div class="banner mo-signal' + (kind ? " banner--" + kind : "") + '" role="status">' +
      '<span class="mo-signal__mark" aria-hidden="true">' + icon + "</span>" +
      '<div class="grow"><b>' + title + "</b> " + text +
      (actions ? '<div class="mo-signal__acts">' + actions + "</div>" : "") + "</div></div>";
  }
  function mark(shape, fill) {
    return '<svg class="dm" viewBox="0 0 1 1" style="height:16px;width:16px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || "currentColor") + "</svg>";
  }
  function act(label, line) {
    return '<button type="button" class="mo-act"' + (line ? ' data-line="' + line + '"' : "") + ">" + label + "</button>";
  }
  function signalsHTML(s, L) {
    var out = "";
    s.signals.forEach(function (k) {
      if (k === "heavier") out += banner("warn", mark("half"), "Heavier than usual.",
        "Unplanned and overrun are " + eur(L.unplanned + L.overrun) + " so far. By day 26 they are usually about " + eur(s.usual) + ".",
        act("See unplanned", "unplanned") + act("See overrun", "overrun"));
      if (k === "late") out += banner("warn", mark("half"), "Your salary is late.",
        "Northwind Ltd usually pays between " + s.late.window + ". Nothing has come yet, so December stays open and no new month starts.",
        act("It came to another account") + act("Start January on a date"));
      if (k === "missing") out += banner("warn", mark("half"), "Home insurance is missing.",
        "€120.00, usually paid by the 22nd. No payment is linked to it this month, so it is still reserved.",
        act("Link a payment", "fixed") + act("Skip it this month"));
      if (k === "suggest") out += banner("", mark("circle"), "Is this your salary?",
        "Northwind Ltd paid €2,450.00 on 2 Dec, 2 Nov and 1 Oct. If it is, your month starts on payday instead of on the 1st.",
        '<a class="mo-act" href="month.html">Yes, it is my salary</a>' + act("No"));
    });
    return out ? '<div class="mo-signals">' + out + "</div>" : "";
  }

  /* --------------------------------------------------- render: line detail */
  function lead(shape, fill) {
    return '<span class="lrow__lead mo-lead">' + mark(shape, fill) + "</span>";
  }
  function txRow(t, sign, extra) {
    return '<li class="lrow"><span class="lrow__lead">' + t.who + '</span><span class="lrow__body"><span class="lrow__title d-block">' + t.title +
      (t.main ? ' <span class="chip chip--ok">Main income</span>' : "") + (t.suggested ? ' <span class="chip chip--warn">Salary?</span>' : "") +
      '</span><span class="lrow__meta d-block">' + t.acc + " · " + t.date + (extra || "") + '</span></span><span class="lrow__trail amount' + (sign === "always" ? " amount--in" : "") + '">' +
      eur(sign === "always" ? t.amount : -t.amount, sign) + "</span></li>";
  }
  function budgetCells(it) {
    var used = it.actual / it.planned, n = Math.round(Math.min(used, 1) * 20), body = "", extra = used > 1 ? Math.max(1, Math.round((used - 1) * 20)) : 0;
    for (var x = 0; x < 20 + extra; x++) {
      if (x >= 20) body += DM.cell("diamond", x, 0, T.diamond);
      else if (x < n) body += DM.cell("square", x, 0, T.square);
      else body += DM.cell("ring", x, 0, DOT);
    }
    return '<svg class="mo-budget" viewBox="0 0 ' + (20 + extra) + ' 1" style="width:' + (20 + extra) * 9 + 'px" aria-hidden="true">' + body + "</svg>";
  }
  function itemRow(it, kind, s) {
    var o = over(it), shape, fill, m, val = counted(it, kind, s.closed), trail2 = "";
    if (kind === "variable") {
      shape = o ? "diamond" : "triangle"; fill = o ? T.diamond : T.triangle;
      m = eur(it.actual) + " of " + eur(it.planned) + " · " + it.n + " payment" + (it.n === 1 ? "" : "s");
      if (!s.closed && !o) m += " · " + eur(it.planned - it.actual) + " left";
    } else if (it.missing) {
      shape = "diamond"; fill = T.diamond;
      m = s.closed ? "Never paid in " + s.title + " · flagged" : "Usually by " + it.due + " · no payment found";
    } else if (it.paid) {
      shape = kind === "saving" ? "vbar" : "square"; fill = T[shape];
      m = (kind === "saving" ? "Done " : "Paid ") + it.paid + (it.actual !== it.planned ? " · planned " + eur(it.planned) : "") + (it.to ? " · to " + it.to : "");
    } else {
      shape = "ring"; fill = kind === "saving" ? T.vbar : T.square;
      m = "Due " + it.due + " · to come" + (it.to ? " · to " + it.to : "");
    }
    if (o) trail2 = '<span class="d-block small amount amount--bad">' + eur(o, "always") + " over</span>";
    return '<li class="lrow">' + lead(shape, fill) + '<span class="lrow__body"><span class="lrow__title d-block">' + it.name + "</span>" +
      '<span class="lrow__meta d-block">' + m + "</span>" + (kind === "variable" ? budgetCells(it) : "") + "</span>" +
      '<span class="lrow__trail"><span class="amount d-block">' + eur(-val) + "</span>" + trail2 + "</span></li>";
  }
  function strip(s) {
    if (!s.todayIdx || s.closed) return "";
    var body = "", startDec = s.start === 1;
    s.plan.fixed.forEach(function (f) { f.idx = startDec ? f.day : f.day + 4; });
    for (var i = 1; i <= s.len; i++) {
      var f = s.plan.fixed.filter(function (k) { return k.idx === i; })[0];
      if (f) body += f.paid ? DM.cell("square", i - 1, 0, T.square) : f.missing ? DM.cell("diamond", i - 1, 0, T.diamond) : DM.cell("ring", i - 1, 0, T.square);
      else body += DM.cell("circle", i - 1, 0, DOT).replace('r=".42"', 'r=".14"');
    }
    body += '<rect x="' + (s.todayIdx - 0.06) + '" y="-0.15" width="0.12" height="1.3" fill="var(--ink)"/>';
    return '<div class="mo-strip"><svg viewBox="-0.1 -0.2 ' + (s.len + 0.2) + ' 1.4" aria-hidden="true">' + body + "</svg>" +
      '<p class="cz__key">The period, one cell a day · ■ paid · ○ to come · ◆ missing · | today</p></div>';
  }
  function explain(rows) {
    return '<dl class="mo-sum">' + rows.map(function (r) {
      return "<div" + (r[2] ? ' class="is-total"' : "") + "><dt>" + r[0] + '</dt><dd class="amount">' + r[1] + "</dd></div>";
    }).join("") + "</dl>";
  }

  function detailHTML(k, s, L) {
    var ln = LINES.filter(function (x) { return x.k === k; })[0], p = s.plan, v = lineValue(k, L, s);
    var head = '<p class="overline">' + s.title + " · " + (k === "carried" && s.carried ? "Carried from " + s.carried.from : ln.label) + "</p>" +
      '<p class="mo-detail__fig amount' + ((k === "free" || k === "fts") && v < 0 ? " amount--bad" : "") + '">' +
      (v === null ? "—" : k === "income" || (k === "carried" && v > 0) ? eur(v, "always") : eur(v)) + "</p>";
    var body = "", why = "";
    switch (k) {
      case "income":
        why = "Every credit booked in this period that is not a transfer between your own accounts.";
        body = '<ul class="list">' + s.income.map(function (t) { return txRow(t, "always"); }).join("") + "</ul>" +
          (s.signals.indexOf("suggest") > -1 ? '<p class="mo-detail__foot">No main income confirmed yet, so this month runs from the 1st to the 31st.</p>'
            : '<p class="mo-detail__foot">Main income: ' + MAIN_INCOME + '. <a href="#">Change</a></p>');
        break;
      case "carried":
        if (!s.carried) { why = "This is your first month in Rahvo: there is no month before it to carry from."; break; }
        why = "The result of " + s.carried.from + " (its free now when it closed), carried in full by default.";
        body = explain([["Result of " + s.carried.from, eur(s.carried.amount)], ["Carried", s.carried.share], ["Into " + s.title, eur(s.carried.amount), true]]) +
          '<div class="mo-detail__acts"><a class="btn btn--secondary btn--block" href="close.html#carry"' + (s.closing ? " data-open-carry" : "") + ">Change what to carry</a>" +
          '<a class="btn btn--ghost btn--block" href="close.html">Open ' + s.carried.from + "</a></div>" +
          '<p class="mo-detail__foot">Changing it recomputes every month after ' + s.carried.from + ".</p>";
        break;
      case "fixed": case "saving":
        why = k === "fixed" ? (s.closed ? "What each fixed item really cost. One that was never paid counts nothing, and is flagged." : "Each fixed item counts its planned amount until it is paid, then what it really cost. If it costs more than planned, the difference goes to Overrun.")
          : "Money put away comes off the top like a fixed cost, but it is kept, not spent: it shows on the account it went to.";
        body = '<ul class="list">' + p[k].map(function (it) { return itemRow(it, k, s); }).join("") + "</ul>" + (k === "fixed" ? strip(s) : "");
        break;
      case "variable":
        why = s.closed ? "At close each envelope counts what was spent in it; what was not spent went back to free." : "Each envelope stays reserved in full while the month is open: spending under it is still to come, spending over it moves to Overrun.";
        body = '<ul class="list">' + p.variable.map(function (it) { return itemRow(it, k, s); }).join("") + "</ul>" +
          '<p class="cz__key">20 cells per envelope · ■ spent · ○ left · ◆ over</p>';
        break;
      case "fts":
        why = "What your plan leaves for everything you did not plan.";
        body = explain([["Income received", eur(L.income, "always")], s.carried ? ["Carried from " + s.carried.from, eur(L.carried, L.carried > 0 ? "always" : null)] : ["Carried", "—"],
          ["Fixed", eur(-L.fixed)], ["Saving", eur(-L.saving)], ["Variable", eur(-L.variable)], ["Free to spend", eur(L.fts), true]]);
        break;
      case "unplanned":
        why = "Every expense in this period linked to no plan item. Link one to a plan item and it moves to that line.";
        body = s.unplanned.length ? '<ul class="list">' + s.unplanned.map(function (t) { return txRow(t, null); }).join("") + "</ul>"
          : '<p class="mo-detail__foot">Nothing yet.</p>';
        break;
      case "overrun": {
        why = "The part of each plan item that went over its planned amount.";
        var o = p.fixed.concat(p.saving, p.variable).filter(function (i) { return over(i) > 0; });
        body = o.length ? explain(o.map(function (i) { return [i.name + " · " + eur(i.actual) + " of " + eur(i.planned), eur(-over(i))]; }).concat([["Overrun", eur(-L.overrun), true]]))
          : '<p class="mo-detail__foot">Nothing over so far.</p>';
        break;
      }
      case "free":
        why = s.closed ? "What was left when " + s.title + " closed." : L.free < 0 ? "Negative: the month is over budget, by this much." : "What is still free today, after everything planned and everything spent outside the plan.";
        body = explain([["Free to spend", eur(L.fts)], ["Unplanned so far", eur(-L.unplanned)], ["Overrun", eur(-L.overrun)], [s.closed ? "Result" : "Free now", eur(L.free), true]]);
        if (s.late) body += '<p class="mo-detail__foot">The salary was expected ' + s.late.window + ". Until it comes there is no end date, so there is no amount a day. Nothing is invented.</p>";
        else if (s.salary && s.salary.calendar) body += '<p class="mo-detail__foot">' + daysLine(s, L) + ". With no confirmed salary the month ends on the 31st.</p>";
        else if (s.salary) body += '<p class="mo-detail__foot">' + daysLine(s, L) + ". The next salary is expected on " + s.salary.date + ": " + NEXT_RULE + ".</p>";
        break;
    }
    return '<div class="mo-detail">' + head + '<p class="mo-detail__why">' + why + "</p>" + body + "</div>";
  }

  /* ---------------------------------------------------- render: closing */
  function closingHTML(s) {
    var n = s.closing, NL = compute(n);
    return '<section class="card mo-close" id="closing" aria-labelledby="closing-t">' +
      '<p class="overline">' + n.sub + "</p>" +
      '<h2 id="closing-t">November is closed</h2>' +
      '<p class="mo-close__res">Result <span class="amount amount--bad">' + eur(NL.free) + "</span></p>" +
      '<p class="small muted">By default all of it carries into December, so December starts €80.00 tighter. You can carry nothing or part of it instead.</p>' +
      '<div class="mo-close__acts"><button class="btn" type="button" data-open-carry>Choose what to carry</button>' +
      '<button class="btn btn--secondary" type="button" data-open-month="november">See November</button></div></section>';
  }
  /* Once chosen, the card gives way to what the choice did. */
  function savedHTML(s) {
    return '<div id="carry-saved" tabindex="-1" style="outline:none">' + banner("", mark("circle"), "Choice saved.", s.outcome,
      '<button type="button" class="mo-act" data-open-carry>Change</button><button type="button" class="mo-act" data-saved-ok>OK</button>') + "</div>";
  }
  function carrySheet(s) {
    return '<div class="sheet" id="carry" role="dialog" aria-modal="true" aria-labelledby="carry-t"><div class="sheet__scrim" data-close></div>' +
      '<div class="sheet__panel"><div class="sheet__grip"></div>' +
      '<p class="overline">November · result −€80.00</p><h2 id="carry-t" style="margin:4px 0 16px">Carry into December</h2>' +
      '<div class="seg mo-seg" role="radiogroup" aria-label="How much to carry">' +
      '<label><input type="radio" name="carry" value="all" checked><span>All</span></label>' +
      '<label><input type="radio" name="carry" value="none"><span>Nothing</span></label>' +
      '<label><input type="radio" name="carry" value="part"><span>Part</span></label></div>' +
      '<label class="field mo-part" hidden style="margin-top:16px"><span class="field__label">Amount to carry</span>' +
      '<span class="field__control"><input class="input amount" id="carry-part" inputmode="decimal" value="40.00" aria-describedby="carry-hint"></span>' +
      '<span class="field__hint" id="carry-hint">Between €0.00 and €80.00. The rest stays in November as its result.</span></label>' +
      '<p class="mo-carry__out" aria-live="polite"></p>' +
      '<p class="small muted" style="margin-top:8px">You can change this later. Every month after November is worked out again.</p>' +
      '<button class="btn btn--block" type="button" data-close data-carry-done style="margin-top:20px">Done</button></div></div>';
  }

  /* ------------------------------------------------------- the account
   * The avatar in the top bar (and the user block of the rail and sidebar)
   * opens this menu: the Rahvo account itself (sign-in by e-mail and
   * password or OAuth2) and the settings. The account screen is not
   * designed here: see the open questions on the index. */
  function accountSheet() {
    return '<div class="sheet mo-acc" id="account" role="dialog" aria-modal="true" aria-labelledby="account-t"><div class="sheet__scrim" data-close></div>' +
      '<div class="sheet__panel"><div class="sheet__grip"></div>' +
      '<div class="mo-acc__who"><span class="avatar mo-acc__av" aria-hidden="true">A</span><span><b id="account-t">Alex</b>' +
      '<span class="mo-acc__how">Signed in with e-mail and password</span></span></div>' +
      '<ul class="list mo-acc__list">' +
      '<li><a class="lrow" href="#account" data-acc-todo><span class="lrow__body"><span class="lrow__title">Your account</span>' +
      '<span class="lrow__meta">E-mail, password, sign-in with Google or Apple, devices signed in</span></span><span class="lrow__trail" data-icon="chevron"></span></a></li>' +
      '<li><a class="lrow" href="../shell/settings.html"><span class="lrow__body"><span class="lrow__title">Settings</span>' +
      '<span class="lrow__meta">Main income, categories, currency, theme</span></span><span class="lrow__trail" data-icon="chevron"></span></a></li>' +
      '<li><button class="lrow mo-acc__out" type="button" data-close><span class="lrow__body"><span class="lrow__title">Sign out</span></span></button></li>' +
      '</ul>' +
      '<p class="caption mo-acc__note" hidden>The account screen is not designed yet: see the open questions on the index.</p>' +
      '</div></div>';
  }

  /* ------------------------------------------------------------ the page */
  document.addEventListener("DOMContentLoaded", function () {
    var name = document.body.dataset.state;
    if (!STATES[name]) return;
    var s = STATES[name](), main = document.getElementById("mo-main"), aside = document.getElementById("mo-aside");
    var sheet = document.getElementById("line-sheet"), sheetBody = sheet.querySelector(".mo-sheet-body");
    var current = "free", wide = window.matchMedia(WIDE);

    // Navigation: the other places live in the shell mockups.
    document.querySelectorAll(".nav a").forEach(function (a) {
      var h = a.getAttribute("href");
      if (h && h !== "month.html" && h.indexOf("../") !== 0) a.setAttribute("href", "../shell/" + h);
    });
    // The account: the avatar takes the place of the settings gear in the
    // phone top bar, and the user block of the rail and sidebar opens the same menu.
    document.querySelectorAll(".topbar__settings").forEach(function (g) {
      g.outerHTML = '<button class="mo-account" type="button" data-open-account aria-label="Account and settings · Alex" aria-haspopup="dialog">' +
        '<span class="avatar" aria-hidden="true">A</span></button>';
    });
    document.querySelectorAll(".nav__user").forEach(function (u) {
      u.setAttribute("role", "button"); u.setAttribute("tabindex", "0");
      u.setAttribute("aria-label", "Account and settings · Alex"); u.setAttribute("aria-haspopup", "dialog");
      u.setAttribute("data-open-account", "");
    });
    document.body.insertAdjacentHTML("beforeend", accountSheet());
    var acc = document.getElementById("account");
    acc.querySelectorAll("[data-icon]").forEach(function (el) { el.innerHTML = window.rahvoIcon(el.dataset.icon); });
    if (location.hash === "#account") acc.classList.add("is-open");
    var sub = document.querySelector(".mo-sub");
    if (sub) sub.textContent = s.sub;

    function draw() {
      var L = compute(s);
      main.innerHTML = (s.saved ? savedHTML(s) : s.closing && !s.chosen ? closingHTML(s) : "") + signalsHTML(s, L) + heroHTML(s, L) +
        '<section aria-label="The cascade"><div class="section-title"><h2>The cascade</h2><span class="caption">Tap a line to see what is behind it</span></div>' +
        '<div class="card card--flush">' + cascadeHTML(s, L) + "</div></section>";
      select(current, false);
    }
    function select(k, open) {
      current = k;
      var L = compute(s);
      main.querySelectorAll(".cz__row").forEach(function (b) { b.setAttribute("aria-current", b.dataset.line === k && wide.matches ? "true" : "false"); });
      aside.innerHTML = detailHTML(k, s, L);
      if (open && !wide.matches) { sheetBody.innerHTML = detailHTML(k, s, L); sheet.classList.add("is-open"); }
    }

    document.addEventListener("click", function (e) {
      var t = e.target.closest("[data-line]");
      if (t) { e.preventDefault(); select(t.dataset.line, true); if (wide.matches) aside.scrollIntoView({ block: "nearest" }); return; }
      var m = e.target.closest("[data-open-month]");
      if (m) {
        var n = s.closing, NL = compute(n);
        sheetBody.innerHTML = '<p class="overline">' + n.sub + '</p><h2 style="margin:4px 0 12px">November</h2>' +
          '<div class="card card--flush">' + cascadeHTML(n, NL, { static: true }) + "</div>" +
          '<p class="mo-detail__foot">Gym (€35.00) was never paid in November. It is flagged and counted as nothing.</p>';
        sheet.classList.add("is-open");
        return;
      }
      if (e.target.closest("[data-open-account]")) { acc.classList.add("is-open"); return; }
      if (e.target.closest("[data-acc-todo]")) { e.preventDefault(); acc.querySelector(".mo-acc__note").hidden = false; return; }
      if (e.target.closest("[data-open-carry]")) { e.preventDefault(); sheet.classList.remove("is-open"); document.getElementById("carry").classList.add("is-open"); return; }
      if (e.target.closest("[data-saved-ok]")) { s.saved = false; draw(); return; }
      var c = e.target.closest("[data-close]");
      if (c) c.closest(".sheet").classList.remove("is-open");
      if (e.target.closest("[data-carry-done]")) { s.chosen = s.saved = true; draw(); document.getElementById("carry-saved").focus(); }
    });
    document.addEventListener("keydown", function (e) {
      if (e.key === "Escape") document.querySelectorAll(".sheet.is-open").forEach(function (x) { x.classList.remove("is-open"); });
      if ((e.key === "Enter" || e.key === " ") && e.target.matches && e.target.matches(".nav__user")) { e.preventDefault(); acc.classList.add("is-open"); }
    });
    wide.addEventListener && wide.addEventListener("change", function () { sheet.classList.remove("is-open"); select(current, false); });

    // Closing: the carry choice changes the carried line, and so the month.
    if (s.closing) {
      document.body.insertAdjacentHTML("beforeend", carrySheet(s));
      var out = document.querySelector(".mo-carry__out"), part = document.querySelector(".mo-part"), input = document.getElementById("carry-part");
      function apply() {
        var v = document.querySelector('input[name="carry"]:checked').value, amt;
        part.hidden = v !== "part";
        if (v === "all") { amt = -80; s.carried.share = "all of its result"; }
        else if (v === "none") { amt = 0; s.carried.share = "nothing"; }
        else {
          var x = parseFloat(String(input.value).replace(",", "."));
          x = isNaN(x) ? 0 : Math.max(0, Math.min(80, Math.abs(x)));
          amt = -x; s.carried.share = eur(x) + " of €80.00";
        }
        s.carried.amount = r2(amt);
        s.outcome = out.innerHTML = amt === 0 ? "December starts clean. November keeps its −€80.00." :
          "December starts <b>" + eur(-amt) + " tighter</b>." + (v === "part" ? " November keeps " + eur(-(80 + amt)) + "." : "");
        draw();
      }
      document.querySelectorAll('input[name="carry"]').forEach(function (r) { r.addEventListener("change", apply); });
      input.addEventListener("input", apply);
      apply();
      if (location.hash === "#carry") document.getElementById("carry").classList.add("is-open");
    }
    draw();
  });
})();
