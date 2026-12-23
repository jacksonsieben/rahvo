/*
 * Rahvo mockups, issue #47: the figures of analytics, worked out with the
 * rules of spec 06 from made-up data. Not app code.
 *
 * December is the month of the approved designs (#5, #26): its transactions
 * come from ../entry/assets/data.js, to the cent, so Free now is the same
 * €112.70. Each one gets a category here (spec 05 is not designed yet; the
 * names are invented). The eleven periods before it are totals per category,
 * also invented, chosen so that example 2 of the spec holds: Eating out by
 * day 22 was 70, 85, 90, 95, 110 and 60 in the last six periods.
 *
 * Every amount is an integer in cents.
 */
(function () {
  "use strict";
  var E = window.rahvoEntry, t = E.t;

  /* --------------------------------------------------------- the periods
   * Named after the calendar month they mostly cover (spec 04). Each starts
   * on the salary's day, so they are 28 to 34 days long. */
  var STARTS = ["2025-12-29", "2026-01-27", "2026-02-26", "2026-03-27", "2026-04-28", "2026-05-27", "2026-06-26",
    "2026-07-28", "2026-08-27", "2026-09-25", "2026-10-27", "2026-11-27", "2026-12-27"];
  var HISTORY_FROM = "2026-01-09";            // spec 02 imported a window: January is partial
  function d(iso) { return new Date(iso + "T00:00:00Z"); }
  function addDays(iso, n) { var x = d(iso); x.setUTCDate(x.getUTCDate() + n); return x.toISOString().slice(0, 10); }
  function diff(a, b) { return Math.round((d(b) - d(a)) / 864e5); }
  var LOC = t("en-GB", "pt-BR");
  function monthName(i, short) {
    var s = new Intl.DateTimeFormat(LOC, { month: short ? "short" : "long", timeZone: "UTC" }).format(new Date(Date.UTC(2026, i, 15))).replace(".", "");
    return s.charAt(0).toUpperCase() + s.slice(1);
  }
  function span(a, b) {
    var f = new Intl.DateTimeFormat(LOC, { day: "numeric", month: "short", timeZone: "UTC" });
    return f.format(d(a)).replace(/\./g, "") + " – " + (b ? f.format(d(b)).replace(/\./g, "") : "?");
  }
  var PERIODS = STARTS.slice(0, 12).map(function (s, i) {
    var end = addDays(STARTS[i + 1], -1);
    return { i: i, name: monthName(i), short: monthName(i, true), start: s, end: end, len: diff(s, end) + 1, partial: i === 0 };
  });
  var CUR = 11;                                 // December: open

  /* ------------------------------------------------------- the categories
   * One level of sub-categories (spec 01). "none" is No category. */
  function cat(id, en, pt, subs) { return { id: id, name: t(en, pt), subs: subs || [] }; }
  function sub(id, en, pt) { return { id: id, name: t(en, pt) }; }
  var CATS = [
    cat("housing", "Housing", "Moradia", [sub("rent", "Rent", "Aluguel"), sub("utilities", "Utilities", "Contas da casa"), sub("insurance", "Home insurance", "Seguro da casa")]),
    cat("groceries", "Groceries", "Mercado", [sub("market", "Supermarket", "Supermercado"), sub("bakery", "Bakery", "Padaria"), sub("fresh", "Fresh food", "Feira e hortifrúti")]),
    cat("eating", "Eating out", "Comer fora", [sub("restaurants", "Restaurants", "Restaurantes"), sub("lunch", "Lunch at work", "Almoço no trabalho")]),
    cat("transport", "Transport", "Transporte", [sub("pass", "Transport pass", "Passe"), sub("tickets", "Tickets", "Passagens"), sub("taxi", "Taxi", "Táxi")]),
    cat("health", "Health", "Saúde", [sub("pharmacy", "Pharmacy", "Farmácia"), sub("gym", "Gym", "Academia")]),
    cat("subs", "Phone and subscriptions", "Celular e assinaturas"),
    cat("personal", "Personal care", "Cuidados pessoais"),
    cat("gifts", "Gifts", "Presentes"),
    cat("leisure", "Leisure", "Lazer"),
    cat("none", "No category", "Sem categoria")
  ];
  function catOf(id) { return CATS.filter(function (c) { return c.id === id; })[0]; }

  /* December's transactions, in the order of data.js: category/sub and the
     counterparty (invented names). The salary and the saving have none. */
  var TAGS = [
    null, null, ["groceries/market", "FreshMart"], ["eating/restaurants", "Trattoria Roma"], ["housing/rent", t("Landlord", "Proprietário")],
    ["groceries/bakery", "Padaria Aurora"], ["transport/tickets", "CityRail"], ["housing/utilities", t("City utilities", "Companhia de luz e água")],
    ["groceries/market", "FreshMart"], ["health/pharmacy", t("Corner pharmacy", "Farmácia da esquina")], ["eating/lunch", "Cantina Central"],
    ["subs/", "Telco One"], ["groceries/fresh", "Hortifrúti Bom Dia"], ["personal/", t("Barber", "Barbearia")], ["eating/restaurants", "Bistrô Verde"],
    ["leisure/", t("Bookshop", "Livraria")], ["groceries/market", "Mercado Sol"], ["transport/pass", "CityRail"], null,
    ["groceries/fresh", t("Butcher", "Açougue")], ["eating/lunch", "Cantina Central"], ["transport/tickets", "CityBus"],
    ["groceries/market", "FreshMart"], ["groceries/market", "Mercado Sol"], ["gifts/", t("Toy shop", "Loja de brinquedos")],
    ["groceries/fresh", t("Street market", "Feira")], ["eating/restaurants", "Trattoria Roma"], ["transport/taxi", t("Taxi", "Táxi")],
    ["personal/", t("Cosmetics shop", "Loja de cosméticos")], ["health/gym", t("Gym", "Academia")], ["groceries/market", "FreshMart"],
    ["none/", t("Parking", "Estacionamento")], ["groceries/bakery", "Padaria Aurora"], ["eating/lunch", "Cantina Central"], ["subs/", "Streaming"]
  ];
  E.txs.forEach(function (x, k) {
    var tag = TAGS[k];
    if (!tag) return;
    var p = tag[0].split("/");
    x.cat = p[0]; x.sub = p[1] || null; x.cp = tag[1];
  });
  var MAIN = E.txs[0];
  MAIN.cp = "Northwind Ltd";

  /* In another currency: left out of every total (spec 06, multi-currency). */
  var OTHER = [{ date: "2026-12-11", name: t("Gift for Ana", "Presente para a Ana"), amount: -30000, cur: "BRL", acc: t("Wise BRL", "Wise BRL") }];

  /* ------------------------------------------------- the eleven before it
   * Totals per category in whole euros, January (partial) to November. */
  var H = {
    housing:   [620, 1101, 1098, 1105, 1112, 1096, 1103, 1099, 1108, 1102, 1106],
    groceries: [210, 395, 410, 372, 401, 388, 420, 365, 398, 412, 405],
    eating:    [60, 118, 96, 131, 104, 122, 99, 127, 135, 140, 88],
    transport: [40, 78, 81, 75, 92, 70, 84, 66, 79, 88, 74],
    health:    [18, 54, 61, 48, 52, 75, 50, 58, 49, 66, 57],
    subs:      [40, 40, 40, 40, 40, 40, 40, 40, 40, 40, 40],
    personal:  [0, 35, 22, 41, 30, 28, 52, 19, 36, 33, 40],
    gifts:     [0, 0, 25, 0, 60, 0, 0, 45, 0, 30, 0],
    leisure:   [12, 30, 18, 44, 25, 38, 20, 31, 27, 35, 22],
    none:      [35, 22, 14, 9, 12, 6, 10, 8, 5, 7, 4]
  };
  var SUBSHARE = { housing: [850, 132, 120], groceries: [62, 13, 25], eating: [62, 38], transport: [70, 20, 10], health: [40, 60] };
  var MAIN_IN = [0, 2450, 2450, 2450, 2450, 2450, 2450, 2450, 2450, 2450, 2450];
  var OTHER_IN = [0, 0, 35, 0, 0, 45, 0, 0, 60, 230, 0];
  var KEPT_WISE = [0, 200, 200, 200, 200, 200, 200, 200, 200, 200, 200];
  var KEPT_BROKER = [0, 0, 0, 0, 0, 0, 0, 0, 100, 100, 100];
  // Unplanned spending from day 23 to the end of each period (for the projection)
  var UNPL_REST = [0, 4100, 6900, 3800, 7700, 5500, 7200, 4800, 6100, 6600, 5800];
  // Eating out by day 22, the last six closed periods (spec 06, example 2)
  var EAT22 = { 5: 7000, 6: 8500, 7: 9000, 8: 9500, 9: 11000, 10: 6000 };
  var WISE = "Wise Jar", BROKER = t("Brokerage", "Corretora");

  /* How much of a period's total is usually spent by a given day. */
  function curve(c, frac) {
    if (c === "housing") return frac < 0.13 ? 0 : frac < 0.85 ? 0.89 : 1;
    if (c === "subs") return frac < 0.3 ? 0.62 : 1;
    if (c === "transport") return Math.min(1, 0.7 * (frac > 0.25 ? 1 : 0) + 0.3 * frac + (frac <= 0.25 ? 0.3 * frac : 0));
    return Math.min(1, frac);
  }
  function closedCat(c, i) { return H[c][i] * 100; }
  function atDay(c, i, day) {
    if (c === "eating" && day === 22 && EAT22[i] != null) return EAT22[i];
    var p = PERIODS[i];
    return Math.round(closedCat(c, i) * curve(c, Math.min(1, day / p.len)) / 100) * 100;
  }

  /* ------------------------------------------------------------ the rules */
  var S = { first: 0, today: E.TODAY, accounts: null };     // the state a page sets
  function median(a) {
    if (!a.length) return null;
    var s = a.slice().sort(function (x, y) { return x - y; }), m = Math.floor(s.length / 2);
    return s.length % 2 ? s[m] : Math.round((s[m - 1] + s[m]) / 2);
  }
  // The closed periods that count for a usual before period i: not partial, at most 6
  function baseline(i) {
    var out = [];
    for (var k = i - 1; k >= 0 && out.length < 6; k--) if (k > S.first) out.push(k);
    return out;
  }
  function closedCount(i) { var n = 0; for (var k = i - 1; k > S.first; k--) n++; return n; }
  function usual(fn, i) {
    var b = baseline(i);
    return b.length < 3 ? null : median(b.map(fn));
  }
  // Above its usual: more than 1.5 times it AND at least €50.00 over (spec 04's signal)
  function above(v, u) { return u != null && v > 1.5 * u && v - u >= 5000; }

  function dayOf(iso) { return diff(PERIODS[CUR].start, iso) + 1; }
  function inPeriod(x) {
    return !x.gone && x.date >= PERIODS[CUR].start && x.date <= S.today && (!S.accounts || S.accounts.indexOf(x.acc) >= 0);
  }

  /* One period's figures: the four lines, Spent by category and sub-category,
     Kept by account. The open one from its transactions, the closed ones
     from the totals above. */
  function period(i) {
    var p = Object.assign({}, PERIODS[i], { partial: i === S.first }), r = { i: i, p: p, open: i === CUR, cats: {}, subs: {}, txs: {}, inMain: 0, inOther: 0, kept: {} };
    CATS.forEach(function (c) { r.cats[c.id] = 0; r.subs[c.id] = {}; r.txs[c.id] = []; });
    if (i === CUR) {
      E.txs.filter(inPeriod).forEach(function (x) {
        if (x.flow === "saving") { r.kept[WISE] = (r.kept[WISE] || 0) - x.amount; return; }
        if (x.flow === "income" || x.amount > 0 && !x.cat) { if (x === MAIN) r.inMain += x.amount; else r.inOther += x.amount; return; }
        var c = x.cat || "none";
        r.cats[c] -= x.amount; r.txs[c].push(x);
        if (x.sub) r.subs[c][x.sub] = (r.subs[c][x.sub] || 0) - x.amount;
      });
      r.day = dayOf(S.today);
    } else {
      CATS.forEach(function (c) {
        r.cats[c.id] = closedCat(c.id, i);
        var sh = SUBSHARE[c.id];
        if (sh) {
          var tot = sh.reduce(function (a, b) { return a + b; }, 0), left = r.cats[c.id];
          c.subs.forEach(function (s, k) {
            var v = k === c.subs.length - 1 ? left : Math.round(r.cats[c.id] * sh[k] / tot / 100) * 100;
            r.subs[c.id][s.id] = v; left -= v;
          });
        }
      });
      r.inMain = MAIN_IN[i] * 100; r.inOther = OTHER_IN[i] * 100;
      if (KEPT_WISE[i]) r.kept[WISE] = KEPT_WISE[i] * 100;
      if (KEPT_BROKER[i]) r.kept[BROKER] = KEPT_BROKER[i] * 100;
      r.day = p.len;
    }
    r.spent = CATS.reduce(function (a, c) { return a + r.cats[c.id]; }, 0);
    r.in = r.inMain + r.inOther;
    r.keptTotal = Object.keys(r.kept).reduce(function (a, k) { return a + r.kept[k]; }, 0);
    r.left = r.in - r.spent - r.keptTotal;
    // The usual: at the same day for the open period, the whole period for a closed one
    var day = r.day;
    r.usual = usual(function (k) { return CATS.reduce(function (a, c) { return a + (r.open ? atDay(c.id, k, day) : closedCat(c.id, k)); }, 0); }, i);
    r.usualCat = {};
    CATS.forEach(function (c) { r.usualCat[c.id] = usual(function (k) { return r.open ? atDay(c.id, k, day) : closedCat(c.id, k); }, i); });
    r.need = Math.max(0, 3 - closedCount(i));
    return r;
  }

  /* Several consecutive periods added together: sums, never averages. */
  function range(from, to) {
    var r = { from: from, to: to, cats: {}, subs: {}, inMain: 0, inOther: 0, kept: {}, spent: 0, list: [] };
    CATS.forEach(function (c) { r.cats[c.id] = 0; r.subs[c.id] = {}; });
    for (var i = Math.max(from, S.first); i <= to; i++) {
      var p = period(i);
      r.list.push(p);
      CATS.forEach(function (c) {
        r.cats[c.id] += p.cats[c.id];
        Object.keys(p.subs[c.id]).forEach(function (s) { r.subs[c.id][s] = (r.subs[c.id][s] || 0) + p.subs[c.id][s]; });
      });
      r.inMain += p.inMain; r.inOther += p.inOther; r.spent += p.spent;
      Object.keys(p.kept).forEach(function (k) { r.kept[k] = (r.kept[k] || 0) + p.kept[k]; });
    }
    r.in = r.inMain + r.inOther;
    r.keptTotal = Object.keys(r.kept).reduce(function (a, k) { return a + r.kept[k]; }, 0);
    r.left = r.in - r.spent - r.keptTotal;
    r.open = to === CUR;
    return r;
  }

  /* -------------------------------------------------------- the projection
   * Spent so far + plan still to come + the usual unplanned for the rest.
   * Before 3 closed periods: the current pace, labelled rough. Before day 5:
   * nothing. */
  function projection(how) {
    var p = period(CUR), m = E.compute(E.txs.filter(function (x) { return x.date <= S.today; }), E.items);
    var fixedLeft = 0, envLeft = 0, savingLeft = Math.max(0, E.SAVING - (p.kept[WISE] || 0));
    E.items.forEach(function (it) {
      var b = m.by[it.id];
      if (!b) return;
      if (it.kind === "fixed" && !b.n && !it.skip) fixedLeft += it.amount;
      if (it.kind === "variable") envLeft += Math.max(0, it.amount - b.used);
    });
    var len = PERIODS[CUR].len, left = Math.max(0, len - p.day);
    var unplSoFar = m.unplanned;
    var r = { p: p, day: p.day, len: len, daysLeft: left, fixedLeft: fixedLeft, envLeft: envLeft, savingLeft: savingLeft, free: m.free, unplSoFar: unplSoFar };
    var method = how || (p.day < 5 ? "none" : closedCount(CUR) < 3 ? "pace" : "usual");
    r.method = method;
    if (method === "none") return r;
    if (method === "usual") r.rest = usual(function (k) { return UNPL_REST[k]; }, CUR);
    else if (method === "pace") r.rest = Math.round(unplSoFar / p.day * left);
    else r.rest = 0;                                           // plan only
    if (S.late) r.rest = 0;
    r.spentAtClose = p.spent + fixedLeft + envLeft + r.rest;
    r.freeAtClose = m.free - r.rest;
    // A range instead of one figure (open decision 4): 25th and 75th percentile
    var rests = baseline(CUR).map(function (k) { return UNPL_REST[k]; }).sort(function (a, b) { return a - b; });
    r.low = m.free - rests[Math.floor((rests.length - 1) * 0.75)];
    r.high = m.free - rests[Math.floor((rests.length - 1) * 0.25)];
    return r;
  }

  /* The year: the 12 periods named after its months (assumed, decision 2). */
  function year() {
    var closed = range(S.first, CUR - 1), pr = projection(), cur = period(CUR);
    var curIn = cur.in, curSpent = pr.spentAtClose != null ? pr.spentAtClose : cur.spent, curKept = Math.max(cur.keptTotal, E.SAVING);
    var y = {
      closed: closed, cur: cur, pr: pr,
      soFar: { in: closed.in + cur.in, spent: closed.spent + cur.spent, kept: closed.keptTotal + cur.keptTotal },
      proj: { in: closed.in + curIn, spent: closed.spent + curSpent, kept: closed.keptTotal + curKept }
    };
    y.soFar.left = y.soFar.in - y.soFar.spent - y.soFar.kept;
    y.proj.left = y.proj.in - y.proj.spent - y.proj.kept;
    y.soFar.keptYear = y.soFar.kept + y.soFar.left;
    y.proj.keptYear = y.proj.kept + y.proj.left;
    return y;
  }

  // Normalised to 30 days (open decision 5, the alternative)
  function per30(i) { var p = period(i); return Math.round(p.spent * 30 / (i === CUR ? p.day : p.p.len)); }

  window.rahvoAn = {
    E: E, t: t, S: S, PERIODS: PERIODS, CUR: CUR, CATS: CATS, catOf: catOf, OTHER: OTHER, HISTORY_FROM: HISTORY_FROM,
    WISE: WISE, BROKER: BROKER, span: span, monthName: monthName, dayOf: dayOf, addDays: addDays,
    period: period, range: range, projection: projection, year: year, above: above, median: median,
    baseline: baseline, closedCount: closedCount, per30: per30, UNPL_REST: UNPL_REST
  };
})();
