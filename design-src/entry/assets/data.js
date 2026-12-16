/*
 * Rahvo mockups, issue #26: the language, the money format and the made-up
 * month the pages share, worked out with the rules of spec 04. Not app code.
 */
(function () {
  "use strict";

  /* ------------------------------------------------------------ language
   * ?lang=en|pt, then the last choice, then English. */
  var params = new URLSearchParams(location.search), KEY = "rahvo-mock-lang", lang = params.get("lang");
  if (lang !== "en" && lang !== "pt") { try { lang = localStorage.getItem(KEY); } catch (e) { lang = null; } }
  if (lang !== "pt") lang = "en";
  function t(en, pt) { return lang === "pt" ? pt : en; }
  function switchLang() {
    var other = t("pt", "en");
    try { localStorage.setItem(KEY, other); } catch (e) {}
    params.set("lang", other);
    location.search = params.toString();
  }

  /* --------------------------------------------------------------- money
   * Integers in cents. The app's rules: a real minus, "+" only on money in. */
  var LOCALE = t("en", "pt-BR");
  function fmt(n) { return new Intl.NumberFormat(LOCALE, { style: "currency", currency: "EUR" }).format(Math.abs(n) / 100); }
  function eur(n) { return (n < 0 ? "−" : "") + fmt(n); }
  function plus(n) { return (n > 0 ? "+" : "") + eur(n); }
  function typed(n) { return (n / 100).toFixed(2).replace(".", t(".", ",")); }
  function parse(s) {
    var c = String(s).replace(/\s/g, "");
    if (!/^\d[\d.,]*$/.test(c)) return null;
    var d = /[.,](\d{1,2})$/.exec(c);
    var units = (d ? c.slice(0, d.index) : c).replace(/[.,]/g, "");
    return Math.round(Number(units + "." + (d ? d[1] : "0")) * 100);
  }
  function day(iso, weekday) {
    var o = { day: "numeric", month: "short", timeZone: "UTC" };
    if (weekday) o.weekday = "long";
    return new Intl.DateTimeFormat(t("en-GB", "pt-BR"), o).format(new Date(iso + "T00:00:00Z")).replace(/\./g, "");
  }

  /* ---------------------------------------------------------------- data
   * December 2026: 27 Nov to 26 Dec, today is 18 Dec. The month of the
   * approved design (#5), to the cent. Names and figures are invented. */
  var TODAY = "2026-12-18", YESTERDAY = "2026-12-17", START = "2026-11-27", CARRIED = -8000, SAVING = 30000, D = "2026-12-";
  var ACCOUNTS = [
    { id: "checking", name: t("Checking", "Conta corrente") }, { id: "card", name: t("Card", "Cartão") },
    { id: "cash", name: t("Cash", "Dinheiro"), hand: true }, { id: "meal", name: t("Meal card", "Vale-refeição"), hand: true }
  ];
  function fixed(id, name, amount, due) { return { id: id, kind: "fixed", name: name, amount: amount, due: due }; }
  function variable(id, name, amount) { return { id: id, kind: "variable", name: name, amount: amount, due: null }; }
  var items = [
    fixed("rent", t("Rent", "Aluguel"), 85000, 1), fixed("power", t("Electricity and water", "Luz e água"), 14000, 3),
    fixed("phone", t("Phone", "Celular"), 2500, 5), fixed("pass", t("Transport pass", "Passe de transporte"), 5500, 8),
    fixed("gym", t("Gym", "Academia"), 3500, 15), fixed("stream", "Streaming", 1500, 18),
    fixed("insurance", t("Home insurance", "Seguro da casa"), 12000, 22),
    variable("groceries", t("Groceries", "Mercado"), 40000), variable("eating", t("Eating out", "Comer fora"), 12000),
    variable("transport", t("Transport", "Transporte"), 6000), variable("personal", t("Personal", "Pessoal"), 8000)
  ];
  var count = 0;
  function X(date, name, amount, item, acc, more) {
    return Object.assign({ id: "t" + (++count), date: date, name: name, amount: amount, item: item || null, acc: acc || "card",
      flow: amount > 0 ? "income" : "expense", history: [] }, more);
  }
  var market = t("Supermarket", "Supermercado"), lunch = t("Lunch", "Almoço");
  var txs = [
    X("2026-11-27", "Northwind Ltd", 245000, null, "checking", { salary: true }),
    X("2026-11-28", t("To Wise Jar", "Para o cofrinho da Wise"), -20000, null, "checking", { flow: "saving" }),
    X("2026-11-28", market, -4120, "groceries"),
    X("2026-11-29", t("Pizzeria", "Pizzaria"), -2800, "eating"),
    X(D + "01", t("Rent", "Aluguel"), -85000, "rent", "checking"),
    X(D + "01", t("Bakery", "Padaria"), -1875, "groceries"),
    X(D + "02", t("Train", "Trem"), -800, "transport"),
    X(D + "03", t("City utilities", "Companhia de luz e água"), -13240, "power", "checking"),
    X(D + "03", market, -3210, "groceries"),
    X(D + "04", t("Pharmacy", "Farmácia"), -1890),
    X(D + "04", lunch, -1450, "eating", "meal"),
    X(D + "05", t("Phone", "Celular"), -2500, "phone", "checking"),
    X(D + "05", t("Greengrocer", "Hortifrúti"), -1240, "groceries"),
    X(D + "06", t("Haircut", "Corte de cabelo"), -1400, "personal", "cash"),
    X(D + "06", t("Dinner with friends", "Jantar com amigos"), -3280, "eating"),
    X(D + "07", t("Bookshop", "Livraria"), -2400),
    X(D + "07", market, -3685, "groceries"),
    X(D + "08", t("Transport pass", "Passe de transporte"), -5500, "pass", "checking"),
    X(D + "09", t("Marketplace sale", "Venda de usados"), 4500, null, "checking"),
    X(D + "09", t("Butcher", "Açougue"), -1530, "groceries"),
    X(D + "10", lunch, -1120, "eating", "meal"),
    X(D + "10", t("Bus tickets", "Passagens de ônibus"), -650, "transport"),
    X(D + "11", market, -2890, "groceries"),
    X(D + "12", market, -2340, "groceries"),
    X(D + "12", t("Birthday gift", "Presente de aniversário"), -3900, null, "cash"),
    X(D + "13", t("Street market", "Feira"), -1230, "groceries", "cash"),
    X(D + "13", t("Restaurant", "Restaurante"), -3850, "eating"),
    X(D + "14", t("Taxi", "Táxi"), -750, "transport"),
    X(D + "14", t("Cosmetics", "Cosméticos"), -2100, "personal"),
    X(D + "15", t("Gym", "Academia"), -3500, "gym", "checking"),
    X(D + "15", market, -2960, "groceries"),
    X(D + "16", t("Parking", "Estacionamento"), -650, null, "cash", { id: "parking" }),
    X(D + "17", t("Bakery", "Padaria"), -1750, "groceries"),
    X(D + "17", lunch, -1650, "eating", "meal"),
    X(D + "18", "Streaming", -1500, "stream", "card", { id: "imported" })
  ];
  var WRITTEN = t("Written by you", "Lançada por você");
  function acc(id) { return ACCOUNTS.filter(function (a) { return a.id === id; })[0]; }
  txs.forEach(function (x) {
    if (acc(x.acc).hand) x.history = [{ at: day(x.date) + ", 19:42", what: WRITTEN + " · " + eur(x.amount) }];
    if (x.id === "parking") x.history = [
      { at: day(D + "16") + ", 19:42", what: WRITTEN + " · " + eur(-560) },
      { at: day(D + "17") + ", 08:10", what: t("Amount changed", "Valor alterado") + " · " + eur(-560) + " → " + eur(-650) }];
  });

  /* --------------------------------------------------- spec 04, in short
   * Fixed: planned until paid, then the actual. Variable: reserved in full.
   * What goes over counts once, on Overrun. */
  function compute(txs, items) {
    var m = { income: 0, fixed: 0, variable: 0, unplanned: 0, over: 0, by: {} };
    items.forEach(function (i) { if (!i.later) m.by[i.id] = { used: 0, n: 0 }; });
    txs.forEach(function (x) {
      if (x.gone || x.date < START || x.flow === "transfer" || x.flow === "ignored" || x.flow === "saving") return;
      var b = x.item && m.by[x.item];
      if (b) { b.used -= x.amount; b.n++; b.last = x.date; }
      else if (x.amount > 0) m.income += x.amount;
      else m.unplanned -= x.amount;
    });
    items.forEach(function (i) {
      var b = m.by[i.id];
      if (!b) return;
      b.over = Math.max(0, b.used - i.amount);
      m.over += b.over;
      m[i.kind] += i.kind === "variable" ? i.amount : b.n ? Math.min(b.used, i.amount) : i.skip ? 0 : i.amount;
    });
    m.toSpend = m.income + CARRIED - m.fixed - SAVING - m.variable;
    m.free = m.toSpend - m.unplanned - m.over;
    return m;
  }

  window.rahvoEntry = { lang: lang, t: t, switchLang: switchLang, eur: eur, plus: plus, typed: typed, parse: parse, day: day,
    TODAY: TODAY, YESTERDAY: YESTERDAY, START: START, CARRIED: CARRIED, SAVING: SAVING, ACCOUNTS: ACCOUNTS, WRITTEN: WRITTEN,
    items: items, txs: txs, acc: acc, compute: compute };
})();
