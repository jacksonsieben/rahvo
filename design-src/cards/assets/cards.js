/*
 * Rahvo mockups: credit cards (issue #48, spec 07). Not app code.
 *
 * <body data-view="…" data-start="…"> picks the screen and its state. All
 * figures are worked out from the made-up lines below, so every statement,
 * every month and every "what this changes" adds up. Names and figures are
 * invented. ?lang=en|pt picks the language.
 */
(function () {
  "use strict";
  var DM = window.rahvoDM, T = DM.tint;

  /* ------------------------------------------------------------ language */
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
   * Integers in cents. A real minus; "+" only on money in. */
  var LOCALE = t("en", "pt-BR");
  function fmt(n) { return new Intl.NumberFormat(LOCALE, { style: "currency", currency: "EUR" }).format(Math.abs(n) / 100); }
  function eur(n) { return (n < 0 ? "−" : "") + fmt(n); }
  function plus(n) { return (n > 0 ? "+" : "") + eur(n); }
  function typed(n) { return (n / 100).toFixed(2).replace(".", t(".", ",")); }
  function day(iso, weekday) {
    var o = { day: "numeric", month: "short", timeZone: "UTC" };
    if (weekday) o.weekday = weekday === true ? "long" : "short";
    return new Intl.DateTimeFormat(t("en-GB", "pt-BR"), o).format(new Date(iso + "T00:00:00Z")).replace(/\./g, "");
  }
  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function sumOf(list) { return list.reduce(function (a, x) { return a + x.a; }, 0); }

  /* ---------------------------------------------------------------- data
   * The month of the approved design: December runs 27 Nov – 26 Dec (the
   * salary comes around the 27th). The card closes on the 27th and is due
   * on the 10th, so December's statement (28 Nov – 27 Dec) is paid in
   * January. 27 Dec 2026 is a Sunday. */
  var CARD = { name: t("Gold card", "Cartão Gold"), pan: "•••• 4021", limit: 200000, closing: 27, due: 10, pays: t("Checking", "Conta corrente") };
  var market = t("Supermarket", "Supermercado"), bakery = t("Bakery", "Padaria");
  var G = { groceries: t("Groceries", "Mercado"), eating: t("Eating out", "Comer fora"), transport: t("Transport", "Transporte"),
    personal: t("Personal", "Pessoal"), stream: "Streaming", none: t("Not in the plan", "Fora do plano") };
  function L(d, n, a, more) { return Object.assign({ d: d, n: n, a: a, k: a > 0 ? "refund" : "buy", item: "none" }, more); }
  var LAPTOP = { id: "laptop", name: t("Laptop · Tech store", "Notebook · Loja de informática"), total: 60000, count: 6, bought: "2026-10-02", shape: "B",
    firsts: ["2026-10-27", "2026-11-27", "2026-12-27", "2027-01-27", "2027-02-27", "2027-03-27"] };
  var COURSE = { id: "course", name: t("Online course", "Curso online"), raw: "CURSO ONLINE", total: 16000, count: 4, bought: "2026-11-05", shape: "A",
    firsts: ["2026-11-27", "2026-12-27", "2027-01-27", "2027-02-27"] };
  var DEC = [
    L("2026-11-29", t("Pizzeria", "Pizzaria"), -2800, { item: "eating" }),
    L("2026-12-01", bakery, -1875, { item: "groceries" }),
    L("2026-12-03", market, -3210, { item: "groceries" }),
    L("2026-12-05", "CURSO ONLINE 02/04", -4000, { k: "inst", plan: COURSE, of: 2 }),
    L("2026-12-07", t("Bookshop", "Livraria"), -2400),
    L("2026-12-07", market, -3685, { item: "groceries" }),
    L("2026-12-09", t("Shoe shop · refund", "Sapataria · estorno"), 1500),
    L("2026-12-12", market, -2340, { item: "groceries" }),
    L("2026-12-13", t("Restaurant", "Restaurante"), -3850, { item: "eating" }),
    L("2026-12-14", t("Taxi", "Táxi"), -750, { item: "transport" }),
    L("2026-12-14", t("Cosmetics", "Cosméticos"), -2100, { item: "personal" }),
    L("2026-12-17", bakery, -1750, { item: "groceries" }),
    L("2026-12-18", "Streaming", -1500, { item: "stream" }),
    L("2026-12-27", LAPTOP.name, -10000, { k: "inst", plan: LAPTOP, of: 3 })
  ];
  var DEC_LATE = [
    L("2026-12-21", t("Pharmacy", "Farmácia"), -1290),
    L("2026-12-23", t("Christmas dinner", "Ceia de Natal"), -6420, { item: "eating" }),
    L("2026-12-26", t("Florist", "Floricultura"), -2200, { booked: "2026-12-28" })
  ];
  var JAN = [
    L("2026-12-28", bakery, -1240, { item: "groceries" }),
    L("2027-01-03", market, -4410, { item: "groceries" }),
    L("2027-01-05", "CURSO ONLINE 03/04", -4000, { k: "inst", plan: COURSE, of: 3 })
  ];
  var NOV_TOTAL = 38210, BANK_DEC = 49910, PARTLY = 26670;
  var DEC_ALL = DEC.concat(DEC_LATE), DEC_TOTAL = -sumOf(DEC_ALL), DEC_SO_FAR = -sumOf(DEC);

  /* The states of the card screen: what day it is and what has happened. */
  var STATES = {
    open: { today: "2026-12-18", focus: "dec-open", owed: DEC_SO_FAR },
    closed: { today: "2026-12-29", focus: "dec", status: "due", jan: JAN.slice(0, 1) },
    paid: { today: "2027-01-09", focus: "dec", status: "paid", paid: DEC_TOTAL, jan: JAN.slice(0, 2) },
    partial: { today: "2027-01-11", focus: "dec", status: "partial", paid: PARTLY, jan: JAN.slice(0, 2) },
    overdue: { today: "2027-01-12", focus: "dec", status: "overdue", paid: 0, jan: JAN.slice(0, 2) }
  };
  function owed(s) {
    if (s.owed != null) return s.owed;
    return DEC_TOTAL - (s.paid || 0) - sumOf(s.jan);
  }

  /* The month of 18 Dec, with the card in it (spec 04 and spec 07). The
     approved December, with Personal at €50, plus two card instalments. */
  var MONTH = { income: 249500, carried: -8000, fixedBase: 123240, saving: 30000, variable: 63000, unplanned: 4940, overrun: 2150, days: 9 };
  var INST_NOW = 10000 + 4000, INST_NEXT = 10000 + 4000;
  function month(o) {
    var m = Object.assign({}, MONTH, o || {});
    m.fixed = m.fixedBase + (m.inst == null ? INST_NOW : m.inst);
    m.fts = m.income + m.carried - m.fixed - m.saving - m.variable;
    m.free = m.fts - m.unplanned - m.overrun;
    return m;
  }

  /* ------------------------------------------------------------ fragments */
  function mark(shape, fill, size) {
    size = size || 16;
    return '<svg class="dm" viewBox="0 0 1 1" style="height:' + size + "px;width:" + size + 'px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || T[shape]) + "</svg>";
  }
  function chip(kind, text) { return '<span class="chip chip--' + kind + '">' + text + "</span>"; }
  function row(lead, title, meta, trail, href, cls) {
    var tag = href ? "a" : "div";
    return "<li><" + tag + ' class="lrow' + (cls ? " " + cls : "") + '"' + (href ? ' href="' + href + '"' : "") + '><span class="lrow__lead mo-lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title +
      '</span><span class="lrow__meta d-block">' + meta + "</span></span>" + (trail != null ? '<span class="lrow__trail">' + trail + "</span>" : "") +
      (href ? '<span class="lrow__chev" aria-hidden="true">' + window.rahvoIcon("chevron") + "</span>" : "") + "</" + tag + "></li>";
  }
  function amt(n, inFlow) { return '<span class="amount' + (n > 0 && inFlow !== false ? " amount--in" : "") + '">' + plus(n) + "</span>"; }
  function sums(rows) {
    return '<dl class="mo-sum">' + rows.map(function (r) { return "<div" + (r[2] ? ' class="is-total"' : "") + "><dt>" + r[0] + '</dt><dd class="amount">' + r[1] + "</dd></div>"; }).join("") + "</dl>";
  }
  function change(a, b) { return a === b ? eur(a) : "<s>" + eur(a) + " →</s> <b>" + eur(b) + "</b>"; }
  function banner(kind, shape, title, text, acts) {
    return '<div class="banner mo-signal' + (kind ? " banner--" + kind : "") + '" role="status"><span class="mo-signal__mark" aria-hidden="true">' + mark(shape, "currentColor") + "</span>" +
      '<div class="grow"><b>' + title + "</b> " + text + (acts ? '<div class="mo-signal__acts">' + acts + "</div>" : "") + "</div></div>";
  }
  function act(label, href) { return href ? '<a class="mo-act" href="' + href + '">' + label + "</a>" : '<button type="button" class="mo-act">' + label + "</button>"; }
  function figure(n, h) {
    var s = fmt(n), sign = n < 0 ? "−" : "";
    var num = new Intl.NumberFormat("en", { minimumFractionDigits: 2 }).format(Math.abs(n) / 100).split(".");
    return '<span class="figure" role="img" aria-label="' + sign + s + '">' +
      '<span class="figure__cur">' + DM.svg(sign + "€", { height: Math.round(h * .5) + "px" }) + "</span>" +
      '<span class="figure__int">' + DM.svg(num[0], { height: h + "px", shape: "square" }) + "</span>" +
      '<span class="figure__dec">' + DM.svg("." + num[1], { height: Math.round(h * .5) + "px" }) + "</span></span>";
  }
  /* n cells: done ■, now ◗, to come ○ */
  function instCells(count, done, now) {
    var b = "";
    for (var x = 0; x < count; x++) b += x < done ? DM.cell("square", x, 0, T.square) : x === done && now ? DM.cell("half", x, 0, T.half) : DM.cell("ring", x, 0, "var(--ink-3)");
    return '<svg class="cd-inst" viewBox="0 0 ' + count + ' 1" style="width:' + count * 14 + 'px" aria-hidden="true">' + b + "</svg>";
  }
  function limitCells(used, limit) {
    var k = Math.round(Math.min(1, used / limit) * 40), b = "";
    for (var x = 0; x < 40; x++) b += x < k ? DM.cell("square", x, 0, "var(--ink)") : DM.cell("circle", x, 0, "var(--dot)").replace('r=".42"', 'r=".18"');
    return '<svg class="cd-limit" viewBox="0 0 40 1" aria-hidden="true">' + b + "</svg>";
  }
  function section(title, inner, right) {
    return '<section><div class="section-title"><h2>' + title + "</h2>" + (right || "") + "</div>" + inner + "</section>";
  }
  function list(rows) { return '<div class="card card--flush"><ul class="list">' + rows.join("") + "</ul></div>"; }
  /* An open decision: its options side by side. o = [{ tag, assumed, title, body, pros }] */
  function alts(n, title, intro, options) {
    return '<section class="cd-alts" aria-label="' + t("Open decision ", "Decisão em aberto ") + n + '"><header><p class="overline">' + (typeof n === "number" ? t("Open decision ", "Decisão em aberto ") + n + t(" of spec 07", " do spec 07") : t("Open question of this design · ", "Pergunta em aberto deste design · ") + n) + "</p><h2>" + title + "</h2>" + (intro ? "<p>" + intro + "</p>" : "") +
      '</header><div class="cd-alts__grid">' + options.map(function (o) {
        return '<div class="cd-alt"><div class="cd-alt__tag"><span>' + o.tag + "</span>" + (o.assumed ? chip("brand", o.assumed === true ? t("Assumed by the spec", "Assumida pelo spec") : o.assumed) : "") + "</div><b>" + o.title + "</b>" + (o.body || "") +
          (o.pros ? '<ul class="cd-pros">' + o.pros.map(function (p) { return "<li>" + p + "</li>"; }).join("") + "</ul>" : "") + "</div>";
      }).join("") + "</div></section>";
  }

  /* --------------------------------------------------- statement lines */
  function lineShape(x) { return x.k === "inst" ? "square" : x.k === "refund" ? "circle" : x.k === "pay" ? "bar" : x.k === "carry" ? "ring" : x.item !== "none" ? "triangle" : "quarter"; }
  function lineMeta(x) {
    if (x.k === "inst") return t("Instalment " + x.of + " of " + x.plan.count + " · ", "Parcela " + x.of + " de " + x.plan.count + " · ") + (x.plan.shape === "B" ? t("billed on the closing day · Fixed", "cobrada no fechamento · Fixos") : t("Fixed", "Fixos"));
    if (x.k === "refund") return t("Refund · lowers spending", "Estorno · reduz os gastos");
    if (x.k === "pay") return x.meta;
    if (x.k === "carry") return x.meta;
    var m = G[x.item];
    if (x.booked) m += " · " + t("bought ", "comprado em ") + day(x.d, "short") + " · " + t("booked ", "lançado em ") + day(x.booked, "short");
    return m;
  }
  function lineTitle(x) { return x.k === "inst" && x.plan.shape === "A" ? esc(x.n) + ' <span class="cd-sub">· ' + esc(x.plan.name) + "</span>" : esc(x.n); }
  function linesHTML(lines, today) {
    var out = "", last = "";
    lines.slice().sort(function (a, b) { return a.d < b.d ? 1 : a.d > b.d ? -1 : 0; }).forEach(function (x) {
      if (x.d !== last) {
        out += (last ? "</ul>" : "") + '<p class="cd-day">' + (today && x.d > today ? t("On the closing day · ", "No fechamento · ") + day(x.d) : day(x.d, true)) + '</p><ul class="list">';
        last = x.d;
      }
      var href = x.k === "inst" ? (x.plan.shape === "B" ? "instalments.html" : "suggest.html") : null;
      out += row(mark(lineShape(x)), lineTitle(x), lineMeta(x), amt(x.a, x.k !== "pay" || true), href);
    });
    return out + (last ? "</ul>" : "");
  }

  /* --------------------------------------------- screen: the card account */
  function statusChip(st, s) {
    if (st === "open") return chip("brand", t("Open · so far", "Aberta · até agora"));
    if (st === "due") return chip("warn", t("Due ", "Vence em ") + day("2027-01-10"));
    if (st === "paid") return chip("ok", t("Paid ", "Paga em ") + day("2027-01-08"));
    if (st === "partial") return chip("warn", t("Partly paid", "Paga em parte"));
    return chip("bad", t("Overdue since ", "Vencida desde ") + day("2027-01-10"));
  }
  function ownHead(s) {
    var o = owed(s);
    return '<section class="card"><div class="cd-owed"><div><p class="overline">' + t("You owe", "Você deve") + '</p><div style="margin-top:12px">' + figure(o, 40) + "</div></div></div>" +
      limitCells(o, CARD.limit) +
      '<ul class="cd-facts"><li><b>' + eur(CARD.limit) + "</b>" + t("limit", "limite") + "</li><li><b>" + eur(CARD.limit - o) + "</b>" + t("available", "disponível") + "</li>" +
      "<li><b>" + t("27th", "dia 27") + "</b>" + t("closes", "fecha") + "</li><li><b>" + t("10th", "dia 10") + "</b>" + t("due", "vence") + "</li><li><b>" + CARD.pays + "</b>" + t("pays it", "paga") + "</li></ul>" +
      '<p class="mo-detail__foot">' + t("What you owe now, from the bank. The limit is shown, never counted.", "O que você deve agora, segundo o banco. O limite é mostrado, nunca somado.") + ' <a href="card-new.html">' + t("Card settings", "Ajustes do cartão") + "</a></p></section>";
  }
  function decStatement(s) {
    var st = s.status, purchases = DEC_ALL.filter(function (x) { return x.k === "buy"; }), refunds = DEC_ALL.filter(function (x) { return x.k === "refund"; }), inst = DEC_ALL.filter(function (x) { return x.k === "inst"; });
    var left = DEC_TOTAL - (s.paid || 0);
    var rows = [[t("Purchases · ", "Compras · ") + purchases.length, eur(sumOf(purchases))], [t("Instalments billed · ", "Parcelas cobradas · ") + inst.length, eur(sumOf(inst))],
      [t("Refunds", "Estornos"), plus(sumOf(refunds))], [t("Unpaid from November", "Não pago de novembro"), eur(0)], [t("Statement total", "Total da fatura"), eur(DEC_TOTAL), true]];
    if (st !== "due") rows.push([t("Paid by 27 Jan", "Pago até 27 jan"), s.paid ? plus(s.paid) : "—"], [st === "paid" ? t("Left", "Resta") : t("Left to pay", "Falta pagar"), '<span class="' + (left > 0 && st !== "due" ? "amount--bad" : "") + '">' + eur(left) + "</span>", true]);
    var payLines = s.paid ? [L("2027-01-08", t("Payment from Checking", "Pagamento da conta corrente"), s.paid, { k: "pay", meta: t("Transfer · paired with “LIQUIDACAO CARTAO” on Checking · counts nowhere", "Transferência · pareada com “LIQUIDACAO CARTAO” na conta corrente · não conta em lugar nenhum") })] : [];
    return '<section class="card cd-stmt"><div class="cd-stmt__head"><p class="overline">' + t("Statement · 28 Nov – 27 Dec", "Fatura · 28 nov – 27 dez") + '</p><div class="cd-stmt__row"><h2>' + t("December statement", "Fatura de dezembro") + "</h2>" + statusChip(st) + "</div>" +
      '<div class="cd-stmt__row"><span class="cd-stmt__total amount">' + eur(DEC_TOTAL) + '</span><span class="small muted">' + t("Closed 27 Dec · due 10 Jan", "Fechou 27 dez · vence 10 jan") + "</span></div></div>" +
      sums(rows) +
      (payLines.length ? '<p class="cd-day">' + t("Payments", "Pagamentos") + '</p><ul class="list">' + payLines.map(function (x) { return row(mark("bar", "var(--ink)"), esc(x.n) + " · " + day(x.d), x.meta, amt(x.a), "payment.html"); }).join("") + "</ul>" : "") +
      linesHTML(DEC_ALL) +
      '<div class="cd-stmt__foot">' + act(t("Move this closing date", "Mudar esta data de fechamento"), "closing-date.html") + act(t("Split a purchase in instalments", "Parcelar uma compra"), "split.html") + "</div></section>";
  }
  function openDec() {
    return '<section class="card cd-stmt"><div class="cd-stmt__head"><p class="overline">' + t("Statement · 28 Nov – 27 Dec", "Fatura · 28 nov – 27 dez") + '</p><div class="cd-stmt__row"><h2>' + t("December statement", "Fatura de dezembro") + "</h2>" + statusChip("open") + "</div>" +
      '<div class="cd-stmt__row"><span class="cd-stmt__total amount">' + eur(DEC_SO_FAR) + '</span><span class="small muted">' + t("Closes Sun 27 Dec · due 10 Jan", "Fecha dom 27 dez · vence 10 jan") + "</span></div></div>" +
      linesHTML(DEC, "2026-12-18") +
      '<div class="cd-stmt__foot">' + act(t("Split a purchase in instalments", "Parcelar uma compra"), "split.html") + "</div></section>";
  }
  function compact(title, meta, total, chipHTML, href) {
    return '<div class="card card--flush"><ul class="list">' + row(mark("ring", "var(--ink-2)"), title + " " + chipHTML, meta, '<span class="amount">' + eur(total) + "</span>", href) + "</ul></div>";
  }
  function instalmentsList(today) {
    var lap = today > "2026-12-27" ? 3 : 2, cou = today > "2026-12-27" ? 2 : 1;
    return section(t("Instalments", "Parcelamentos"), list([
      row(mark("square"), esc(LAPTOP.name), t("€600.00 in 6 · ", "€ 600,00 em 6 · ").replace("€600.00", eur(LAPTOP.total)).replace("€ 600,00", eur(LAPTOP.total)) + (lap) + t(" billed · split by you", " cobradas · parcelado por você") + "</span>" + instCells(6, lap, true) + "<span>", '<span class="amount">' + eur(LAPTOP.total - lap * 10000) + '</span><span class="d-block small muted">' + t("to come", "a vir") + "</span>", "instalments.html"),
      row(mark("square"), esc(COURSE.name), eur(COURSE.total) + t(" in 4 · ", " em 4 · ") + cou + t(" billed · found in “02/04”", " cobradas · achado em “02/04”") + "</span>" + instCells(4, cou, true) + "<span>", '<span class="amount">' + eur(COURSE.total - (cou + 1) * 4000 + 4000) + '</span><span class="d-block small muted">' + t("to come", "a vir") + "</span>", "suggest.html")
    ]));
  }
  function cardHTML(s) {
    var out = ownHead(s), st = s.status;
    if (st === "due") out += banner("", "circle", t("December's statement closed.", "A fatura de dezembro fechou."),
      t(eur(DEC_TOTAL) + ", due on 10 Jan. The bank says " + eur(BANK_DEC) + ": Rahvo is " + eur(BANK_DEC - DEC_TOTAL) + " off.", eur(DEC_TOTAL) + ", vence em 10 jan. O banco diz " + eur(BANK_DEC) + ": o Rahvo está " + eur(BANK_DEC - DEC_TOTAL) + " diferente."),
      act(t("See what's different", "Ver a diferença"), "closing-date.html"));
    if (st === "partial") out += banner("warn", "half", t("December's card statement was not paid in full:", "A fatura de dezembro não foi paga inteira:"),
      t(eur(DEC_TOTAL - PARTLY) + " rolls over at interest. The purchases behind it already counted, in December; carrying the debt doesn't count them again.", eur(DEC_TOTAL - PARTLY) + " passa para a próxima com juros. As compras por trás já contaram, em dezembro; carregar a dívida não as conta de novo."),
      act(t("Pay the rest", "Pagar o resto")) + act(t("See January's statement", "Ver a fatura de janeiro")));
    if (st === "overdue") out += banner("bad", "diamond", t("December's statement is overdue.", "A fatura de dezembro está vencida."),
      t(eur(DEC_TOTAL) + " was due on 10 Jan and no payment has reached the card.", eur(DEC_TOTAL) + " vencia em 10 jan e nenhum pagamento chegou ao cartão."),
      act(t("I paid it from an account Rahvo doesn't see", "Paguei de uma conta que o Rahvo não vê")) + act(t("Find the payment", "Achar o pagamento"), "payment.html"));
    if (s.focus === "dec-open") {
      out += section(t("Open statement", "Fatura aberta"), openDec());
      out += section(t("Last closed", "Última fechada"), compact(t("November statement", "Fatura de novembro"), t("28 Oct – 27 Nov · paid 9 Dec from Checking", "28 out – 27 nov · paga em 9 dez pela conta corrente"), NOV_TOTAL, chip("ok", t("Paid", "Paga")), "paid.html"));
    } else {
      var jan = -sumOf(s.jan);
      out += section(t("Last closed", "Última fechada"), decStatement(s));
      out += section(t("Open statement", "Fatura aberta"), compact(t("January statement", "Fatura de janeiro"), t("28 Dec – 27 Jan · so far · ", "28 dez – 27 jan · até agora · ") + s.jan.length + (s.jan.length === 1 ? t(" line", " lançamento") : t(" lines", " lançamentos")) + (st === "partial" ? t(" + unpaid from December", " + não pago de dezembro") : ""), jan + (st === "partial" ? DEC_TOTAL - PARTLY : 0), chip("brand", t("Open", "Aberta"))));
    }
    out += instalmentsList(s.today);
    return out;
  }

  /* Alternatives that belong to a card state */
  function cardAlts(st) {
    var florist = DEC_LATE[2];
    if (st === "open") return alts(10, t("Two cards on one statement", "Dois cartões na mesma fatura"),
      t("A main card and an extra card for someone else, billed together.", "Um cartão titular e um adicional para outra pessoa, cobrados juntos."), [
        { tag: "A", assumed: true, title: t("One account per statement", "Uma conta por fatura"), body: list([
          row(mark("triangle"), market, G.groceries + " · " + t("extra card •••• 7713", "adicional •••• 7713"), amt(-3685)),
          row(mark("triangle"), bakery, G.groceries + " · " + t("main card", "titular"), amt(-1750))]),
          pros: [t("The statement is the bank's statement: one total, one payment.", "A fatura é a do banco: um total, um pagamento."), t("Who bought it is only in the description, when the bank puts the card number there.", "Quem comprou só aparece na descrição, quando o banco põe o número do cartão nela.")] },
        { tag: "B", title: t("One account per card, a shared statement", "Uma conta por cartão, fatura compartilhada"), body: list([
          row(mark("ring", "var(--ink-2)"), CARD.name + " · " + t("main", "titular"), t("Statement shared with the extra card", "Fatura compartilhada com o adicional"), '<span class="amount">' + eur(-28500) + "</span>"),
          row(mark("ring", "var(--ink-2)"), CARD.name + " · " + t("extra", "adicional"), t("Statement shared with the main card", "Fatura compartilhada com o titular"), '<span class="amount">' + eur(-10260) + "</span>")]),
          pros: [t("Each person's spending on its own account.", "Os gastos de cada pessoa na própria conta."), t("A statement that spans accounts, and one payment to split between them: more to build.", "Uma fatura que atravessa contas, e um pagamento a dividir entre elas: mais para construir.")] }]);
    if (st === "closed") return alts(2, t("Which date puts a card purchase in a month", "Qual data coloca uma compra no cartão num mês"),
      t("The florist was paid on Saturday 26 Dec, the last day of December's period; the bank booked it on Monday 28 Dec, after the salary.", "A floricultura foi paga no sábado, 26 dez, último dia do período de dezembro; o banco lançou na segunda, 28 dez, depois do salário."), [
        { tag: "A", assumed: true, title: t("The purchase date", "A data da compra"), body: list([row(mark("quarter"), esc(florist.n), t("Counts in December · 27 Nov – 26 Dec", "Conta em dezembro · 27 nov – 26 dez"), amt(florist.a))]),
          pros: [t("The money was spent in December: the month says so.", "O dinheiro foi gasto em dezembro: o mês diz isso."), t("Uses the bank's transaction_date when it gives one, else the booking date.", "Usa o transaction_date do banco quando ele dá, senão a data de lançamento.")] },
        { tag: "B", title: t("The booking date, as every other account", "A data de lançamento, como toda outra conta"), body: list([row(mark("quarter"), esc(florist.n), t("Counts in January · from 27 Dec", "Conta em janeiro · a partir de 27 dez"), amt(florist.a))]),
          pros: [t("One rule for every account (spec 01).", "Uma regra para todas as contas (spec 01)."), t("A purchase on the 26th lands after the salary of the 27th, in a month it wasn't made in.", "Uma compra no dia 26 cai depois do salário do dia 27, num mês em que não foi feita.")] }]);
    if (st === "partial") return alts(8, t("Revolving credit", "Crédito rotativo"), t("December's statement was " + eur(DEC_TOTAL) + "; " + eur(PARTLY) + " was paid.", "A fatura de dezembro foi de " + eur(DEC_TOTAL) + "; foram pagos " + eur(PARTLY) + "."), [
        { tag: "A", assumed: true, title: t("Supported: the rest rolls over", "Suportado: o resto passa para a próxima"), body: list([
          row(mark("ring", "var(--ink-2)"), t("Unpaid from December", "Não pago de dezembro"), t("On January's statement · counts nowhere: the purchases already counted", "Na fatura de janeiro · não conta em lugar nenhum: as compras já contaram"), '<span class="amount">' + eur(PARTLY - DEC_TOTAL) + "</span>"),
          row(mark("quarter"), t("Interest", "Juros"), t("When the bank books it · Unplanned", "Quando o banco lançar · Não planejado"), "—")]) +
          banner("warn", "half", t("On the month:", "No mês:"), t("December's card statement was not paid in full: " + eur(DEC_TOTAL - PARTLY) + " rolls over at interest.", "A fatura de dezembro não foi paga inteira: " + eur(DEC_TOTAL - PARTLY) + " passa para a próxima com juros.")),
          pros: [t("January's total matches what the bank will ask.", "O total de janeiro bate com o que o banco vai cobrar."), t("Common in Portugal and Brazil.", "Comum em Portugal e no Brasil.")] },
        { tag: "B", title: t("Out of M5: only a flag", "Fora do M5: só um aviso"), body: list([
          row(mark("diamond"), t("December · not paid in full", "Dezembro · não paga inteira"), t(eur(DEC_TOTAL - PARTLY) + " left · Rahvo assumes statements are paid in full", "Restam " + eur(DEC_TOTAL - PARTLY) + " · o Rahvo supõe faturas pagas inteiras"), chip("warn", t("Flag", "Aviso")))]),
          pros: [t("Less to build now.", "Menos para construir agora."), t("January's statement leaves out the debt: its total is lower than the bank's.", "A fatura de janeiro deixa a dívida de fora: o total fica abaixo do banco.")] }]);
    return "";
  }

  /* --------------------------------------------------- screen: accounts */
  function accountsHTML() {
    var bank = list([
      row('<span aria-hidden="true">BK</span>', t("Your bank", "Seu banco"), t("3 accounts · synced 5 min ago", "3 contas · sincronizado há 5 min"), chip("ok", t("Active", "Ativa")))]);
    var cards = list([
      row(mark("square", "var(--ink)"), CARD.name + ' <span class="cd-sub">' + CARD.pan + "</span>", t("Synced · December closes 27 Dec · " + eur(DEC_SO_FAR) + " so far", "Sincronizado · dezembro fecha 27 dez · " + eur(DEC_SO_FAR) + " até agora") + "</span>" + limitCells(DEC_SO_FAR, CARD.limit) + "<span>",
        '<span class="amount d-block">' + eur(-DEC_SO_FAR) + '</span><span class="d-block small muted">' + t("owed", "devido") + "</span>", "card.html"),
      row(mark("square", "var(--ink)"), '<span class="en-hand" role="img" aria-label="' + t("Kept by hand", "Mantido à mão") + '">' + window.rahvoIcon("pen") + "</span>" + t("Store card", "Cartão da loja"), t("By hand · one line per statement · next closes 5 Jan · due 15 Jan", "À mão · um lançamento por fatura · a próxima fecha 5 jan · vence 15 jan"),
        '<span class="amount d-block">' + eur(-8600) + '</span><span class="d-block small muted">' + t("owed", "devido") + "</span>")]);
    var accs = list([
      row(mark("circle"), t("Checking", "Conta corrente"), t("Synced · pays the Gold card", "Sincronizada · paga o Cartão Gold"), '<span class="amount">' + eur(124018) + "</span>"),
      row(mark("circle"), "Wise · Jar", t("Synced · savings", "Sincronizada · poupança"), '<span class="amount">' + eur(180000) + "</span>")]);
    var hand = list([
      row(mark("square"), t("Cash", "Dinheiro"), t("Kept by hand · 4 transactions", "Mantida à mão · 4 transações"), '<span class="amount">' + eur(4210) + "</span>"),
      row(mark("square"), t("Meal card", "Vale-refeição"), t("Kept by hand · 3 transactions", "Mantida à mão · 3 transações"), '<span class="amount">' + eur(6780) + "</span>")]);
    return '<div class="cd-col">' + section(t("Bank connections", "Conexões com bancos"), bank) + section(t("Accounts", "Contas"), accs) +
      section(t("Credit cards", "Cartões de crédito"), cards, '<a class="mo-act" href="card-new.html">' + t("Add a card", "Adicionar cartão") + "</a>") +
      section(t("Kept by hand", "Mantidas à mão"), hand) +
      banner("", "circle", t("Your bank didn't share a card?", "Seu banco não compartilhou um cartão?"), t("Many banks share only checking and savings. Add the card by hand: the statement, the payment and the instalments work the same.", "Muitos bancos só compartilham conta corrente e poupança. Adicione o cartão à mão: a fatura, o pagamento e as parcelas funcionam igual."), act(t("Add a card by hand", "Adicionar cartão à mão"), "card-new.html")) + "</div>";
  }

  /* ------------------------------------------------------ forms */
  function field(id, label, control, hint) {
    return '<div class="field"><label class="field__label" for="' + id + '">' + label + "</label>" + control + (hint ? '<span class="field__hint">' + hint + "</span>" : "") + "</div>";
  }
  function input(id, value, more) { return '<input class="input" id="' + id + '" name="' + id + '" value="' + esc(value) + '"' + (more || "") + ">"; }
  function select(id, options, value) { return '<select class="input" id="' + id + '" name="' + id + '">' + options.map(function (o) { return '<option value="' + o[0] + '"' + (o[0] === value ? " selected" : "") + ">" + esc(o[1]) + "</option>"; }).join("") + "</select>"; }
  function radios(name, value, options, legend) {
    return '<fieldset class="en-set"><legend class="field__label">' + legend + '</legend><div class="en-radio">' + options.map(function (o) {
      return '<label><input type="radio" name="' + name + '" value="' + o[0] + '"' + (o[0] === value ? " checked" : "") + "><span><b>" + o[1] + "</b><span>" + o[2] + "</span></span></label>";
    }).join("") + "</div></fieldset>";
  }
  function amountField(id, label, value, hint) {
    return field(id, label, '<span class="en-amount d-block"><span class="en-amount__cur" aria-hidden="true">€</span>' + input(id, value, ' inputmode="decimal" autocomplete="off"') + "</span>", hint);
  }
  function formCard(over, title, inner, primary, where) {
    return '<form class="card cd-form en-form" onsubmit="return false"><div class="en-head"><div><p class="overline">' + over + '</p><h2 id="panel-t">' + title + "</h2></div></div>" + inner +
      '<div class="en-acts"><div class="en-acts__row"><a class="btn btn--secondary" href="' + (where || "card.html") + '">' + t("Cancel", "Cancelar") + '</a><button class="btn" type="submit">' + primary + "</button></div></div></form>";
  }
  function cardNewHTML() {
    var days = [];
    for (var i = 1; i <= 31; i++) days.push([String(i), String(i)]);
    var form = formCard(t("Kept by hand", "Mantido à mão"), t("New credit card", "Novo cartão de crédito"),
      field("name", t("Name", "Nome"), input("name", t("Store card", "Cartão da loja"))) +
      '<div class="cd-two">' + field("cur", t("Currency", "Moeda"), select("cur", [["EUR", "EUR · euro"], ["BRL", "BRL · real"], ["USD", "USD · dollar"]], "EUR")) +
      amountField("limit", t("Limit · optional", "Limite · opcional"), typed(150000)) + "</div>" +
      '<div class="cd-two">' + field("closing", t("Closes on day", "Fecha no dia"), select("closing", days, "5")) + field("due", t("Due on day", "Vence no dia"), select("due", days, "15")) + "</div>" +
      '<p class="field__hint">' + t("A short month uses its last day. One statement's date can be moved later, when the bank closes on another day.", "Um mês curto usa o último dia. A data de uma fatura pode ser mudada depois, quando o banco fecha em outro dia.") + "</p>" +
      field("pays", t("Usually paid from · optional", "Normalmente paga por · opcional"), select("pays", [["checking", t("Checking", "Conta corrente")], ["none", t("I'll say each time", "Vou dizer a cada vez")]], "checking"),
        t("Helps Rahvo recognise the payment, so it isn't counted as spending.", "Ajuda o Rahvo a reconhecer o pagamento, para não contar como gasto.")) +
      amountField("owed", t("How much do you owe on it today? · optional", "Quanto você deve nele hoje? · opcional"), typed(8600), t("Without it the card shows no balance, only its statements.", "Sem isso o cartão não mostra saldo, só as faturas.")),
      t("Add card", "Adicionar cartão"), "accounts.html");
    return '<div class="cd-col"><p class="cd-where">' + t("In the app this form opens in the modal of Accounts (entry/account.html). Here it sits on the page, beside the open decision it depends on.", "No app este formulário abre no modal de Contas (entry/account.html). Aqui ele fica na página, ao lado da decisão em aberto de que depende.") + "</p>" + form + "</div>" +
      alts(11, t("A card kept by hand: each purchase, or each statement", "Cartão à mão: cada compra, ou cada fatura"), t("The last field of the form, or no field at all.", "O último campo do formulário, ou nenhum campo."), [
        { tag: "A", assumed: true, title: t("Both ways are allowed", "Os dois jeitos são permitidos"), body: radios("how", "each", [
          ["each", t("Each purchase", "Cada compra"), t("Categories and envelopes work; more to type.", "Categorias e envelopes funcionam; mais para digitar.")],
          ["stmt", t("Each statement as one line", "Cada fatura como um lançamento"), t("The total on the closing day. Coarser; the payment still pairs with it.", "O total no dia do fechamento. Mais grosso; o pagamento ainda pareia com ele.")]], t("How will you write it?", "Como você vai lançar?")),
          pros: [t("A card with many small purchases stays practical.", "Um cartão com muitas compras pequenas continua prático."), t("A statement line counts as one Unplanned expense of the whole total.", "Uma linha de fatura conta como um gasto Não planejado do total inteiro.")] },
        { tag: "B", title: t("Only each purchase", "Só cada compra"), body: '<p class="field__hint">' + t("No field: every purchase is typed on the card, with an optional “split in N”.", "Sem campo: cada compra é lançada no cartão, com “parcelar em N” opcional.") + "</p>",
          pros: [t("Categories and analytics stay meaningful.", "Categorias e análises continuam fazendo sentido."), t("A card used a lot is a chore to keep by hand.", "Um cartão muito usado dá trabalho para manter à mão.")] }]);
  }
  function closingHTML() {
    var moved = DEC_TOTAL + 1240;
    return '<div class="cd-col"><p class="cd-where">' + t("Opens from “Move this closing date” on a statement: a bottom sheet on the phone, the panel on the desktop, as the forms of entry/.", "Abre por “Mudar esta data de fechamento” numa fatura: um painel que sobe no celular, o painel ao lado no desktop, como os formulários de entry/.") + "</p>" +
      formCard(t("December statement · " + CARD.name, "Fatura de dezembro · " + CARD.name), t("Move this closing date", "Mudar esta data de fechamento"),
        '<div class="cd-two">' + field("was", t("Usually closes", "Normalmente fecha"), input("was", t("Sun 27 Dec", "dom 27 dez"), " disabled")) + field("on", t("This time it closed on", "Desta vez fechou em"), input("on", "2026-12-28", ' type="date"')) + "</div>" +
        '<p class="field__hint">' + t("The bank closed on Monday, after the weekend. Only this statement moves; January's starts the day after.", "O banco fechou na segunda, depois do fim de semana. Só esta fatura muda; a de janeiro começa no dia seguinte.") + "</p>" +
        '<div class="cd-preview"><p class="overline">' + t("What this changes", "O que isto muda") + "</p>" + sums([
          [bakery + " · " + day("2026-12-28") + " · " + eur(-1240), t("January → <b>December</b>", "Janeiro → <b>dezembro</b>")],
          [t("December statement", "Fatura de dezembro"), change(DEC_TOTAL, moved)],
          [t("Off from the bank (" + eur(BANK_DEC) + ")", "Diferença do banco (" + eur(BANK_DEC) + ")"), change(BANK_DEC - DEC_TOTAL, BANK_DEC - moved)]]) +
        "<p>" + t("The month doesn't change: a purchase counts on the day it was made, whatever statement it is on.", "O mês não muda: uma compra conta no dia em que foi feita, seja qual for a fatura.") + "</p></div>",
        t("Move it", "Mudar"), "closed.html") + "</div>";
  }
  function splitHTML() {
    var form = formCard(t("Split in instalments · " + CARD.name, "Parcelar · " + CARD.name), esc(LAPTOP.name),
      '<p class="mo-detail__fig" style="margin:0">' + amt(-LAPTOP.total) + '</p><p class="small muted">' + t("Bought Fri 2 Oct · on October's statement", "Comprado sex 2 out · na fatura de outubro") + "</p>" +
      '<div class="cd-two">' + field("count", t("In how many?", "Em quantas?"), input("count", "6", ' inputmode="numeric"')) +
      field("first", t("First on the statement of", "Primeira na fatura de"), select("first", [["oct", t("27 Oct", "27 out")], ["nov", t("27 Nov", "27 nov")]], "oct")) + "</div>" +
      amountField("total", t("What you'll pay in the end", "Quanto vai pagar no fim"), typed(60000), t("More than the purchase if the bank charges interest inside the instalments.", "Mais que a compra se o banco cobra juros dentro das parcelas.")) +
      '<div class="cd-preview"><p class="overline">' + t("What this changes", "O que isto muda") + "</p>" + instCells(6, 0, false) + sums([
        [t("6 instalments, Oct – Mar", "6 parcelas, out – mar"), eur(-10000) + t(" each", " cada")],
        [t("October · Fixed", "Outubro · Fixos"), change(-60000, -10000)],
        [t("November to March · Fixed", "Novembro a março · Fixos"), change(0, -10000) + t(" a month", " por mês")],
        [t("Already committed next month", "Já comprometido no mês que vem"), change(-4000, -14000)]]) +
      "<p>" + t("The €600.00 stays on the card and in its statement; the month counts the six €100.00 instead of it, never both.", "Os € 600,00 continuam no cartão e na fatura; o mês conta as seis de € 100,00 no lugar, nunca os dois.") + "</p></div>",
      t("Split in 6", "Parcelar em 6"), "card.html");
    return '<div class="cd-col"><p class="cd-where">' + t("Opens from the purchase (“Split in instalments”), in the sheet or panel of entry/. Shape B: the bank booked the whole €600.00 once.", "Abre pela compra (“Parcelar”), no painel de entry/. Forma B: o banco lançou os € 600,00 de uma vez.") + "</p>" + form + "</div>" +
      alts(4, t("Finding a purchase that was split (shape B)", "Achar uma compra parcelada (forma B)"), t("The bank's data rarely says it: the split is chosen afterwards, in the bank's app.", "Os dados do banco raramente dizem: o parcelamento é escolhido depois, no app do banco."), [
        { tag: "A", assumed: true, title: t("You mark it", "Você marca"), body: list([row(mark("quarter"), esc(LAPTOP.name), t("2 Oct · Not in the plan", "2 out · Fora do plano"), amt(-60000))]) + '<div class="cd-acts">' + act(t("Split in instalments", "Parcelar")) + "</div>",
          pros: [t("Rahvo never guesses.", "O Rahvo nunca adivinha."), t("Forgotten, the €600.00 counts in October in full.", "Esquecido, os € 600,00 contam inteiros em outubro.")] },
        { tag: "B", title: t("Rahvo suggests it from the statement", "O Rahvo sugere pela fatura"), body: banner("", "circle", t("Was a purchase split?", "Alguma compra foi parcelada?"),
          t("The bank's October statement is " + eur(14820) + ", but its purchases add up to " + eur(64820) + ". The " + eur(60000) + " laptop could be in instalments.", "A fatura de outubro do banco é " + eur(14820) + ", mas as compras somam " + eur(64820) + ". O notebook de " + eur(60000) + " pode estar parcelado."),
          act(t("Split it", "Parcelar")) + act(t("No", "Não"))),
          pros: [t("Catches the split you forgot.", "Pega o parcelamento que você esqueceu."), t("Needs the bank's statement balance (PRCD), which not every bank gives.", "Precisa do saldo da fatura do banco (PRCD), que nem todo banco dá.")] }]);
  }

  /* ------------------------------------------------ screen: instalment plan */
  function planHTML() {
    var p = LAPTOP, rows = p.firsts.map(function (d, i) {
      var state = i < 2 ? "done" : i === 2 ? "now" : "next";
      return row(mark(state === "done" ? "square" : state === "now" ? "half" : "ring", state === "next" ? "var(--ink-3)" : null), t("Instalment ", "Parcela ") + (i + 1) + t(" of 6", " de 6"),
        t("Statement of ", "Fatura de ") + day(d) + " · " + (state === "done" ? t("billed", "cobrada") : state === "now" ? t("on the open statement", "na fatura aberta") : t("to come · committed", "a vir · comprometida")),
        '<span class="amount">' + eur(-10000) + "</span>");
    });
    return '<div class="cd-col"><section class="card"><p class="overline">' + t("Instalment plan · " + CARD.name, "Parcelamento · " + CARD.name) + '</p><h2 style="margin-top:4px">' + esc(p.name) + "</h2>" +
      '<p class="mo-detail__fig">' + eur(-p.total) + ' <span class="small muted">' + t("in 6 × " + eur(10000), "em 6 × " + eur(10000)) + "</span></p>" + instCells(6, 2, true) +
      '<dl class="en-fields" style="margin-top:16px">' + [[t("Bought", "Comprado"), day(p.bought, "long")], [t("Purchase", "Compra"), t("One line of " + eur(60000) + " on October's statement", "Um lançamento de " + eur(60000) + " na fatura de outubro")],
        [t("First instalment", "Primeira parcela"), t("Statement of 27 Oct", "Fatura de 27 out")], [t("Counts on", "Conta em"), t("Fixed · " + eur(10000) + " a month, Oct to Mar", "Fixos · " + eur(10000) + " por mês, out a mar")],
        [t("Interest", "Juros"), t("None: you'll pay what it cost", "Nenhum: vai pagar o que custou")], [t("Made by", "Feito por"), t("You · split by hand on 3 Oct", "Você · parcelado à mão em 3 out")]].map(function (r) { return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>"; }).join("") + "</dl></section>" +
      section(t("Statements", "Faturas"), list(rows), '<span class="amount">' + t("3 to come · ", "3 a vir · ") + eur(-30000) + "</span>") +
      '<section class="card"><p class="overline">' + t("Ending it", "Encerrar") + '</p><div class="mo-detail__acts">' +
      '<button class="btn btn--secondary btn--block" type="button">' + t("Paid off early: the rest on one statement", "Quitei antes: o resto numa fatura") + "</button>" +
      '<button class="btn btn--secondary btn--block" type="button">' + t("Refunded: end it at a statement", "Estornado: encerrar numa fatura") + "</button>" +
      '<button class="btn btn--danger btn--block" type="button">' + t("Undo the split", "Desfazer o parcelamento") + "</button></div>" +
      '<p class="mo-detail__foot">' + t("Paying off early counts what is left (" + eur(30000) + ") on the statement you choose. Undo puts the " + eur(60000) + " back in October, in full.", "Quitar antes conta o que falta (" + eur(30000) + ") na fatura que você escolher. Desfazer volta os " + eur(60000) + " para outubro, inteiros.") + "</p></section></div>" +
      alts("D1", t("Shape B on the statement", "Forma B na fatura"), t("The bank booked " + eur(60000) + " once, in October, but asks for " + eur(10000) + " on each statement. Spec 07 keeps the purchase in the card's statement; then the statement total and the bank's differ for six months.", "O banco lançou " + eur(60000) + " uma vez, em outubro, mas cobra " + eur(10000) + " em cada fatura. O spec 07 mantém a compra na fatura do cartão; aí o total da fatura e o do banco diferem por seis meses."), [
        { tag: "A", assumed: t("Proposed here", "Proposta aqui"), title: t("Each statement bills its instalment", "Cada fatura cobra a sua parcela"), body: list([
          row(mark("square"), t("Instalment 3 of 6", "Parcela 3 de 6"), t("December's statement", "Fatura de dezembro"), amt(-10000)),
          row(mark("ring", "var(--ink-3)"), esc(p.name), t("Purchase · October · folded into its plan", "Compra · outubro · dentro do parcelamento"), '<span class="amount cd-sub">' + eur(-60000) + "</span>")]),
          pros: [t("The statement total is what the bank asks; the payment matches it.", "O total da fatura é o que o banco cobra; o pagamento bate."), t("The card's balance still holds the whole debt.", "O saldo do cartão continua com a dívida inteira.")] },
        { tag: "B", assumed: t("As spec 07 reads", "Como o spec 07 diz"), title: t("The purchase in full where it was made", "A compra inteira onde foi feita"), body: list([
          row(mark("quarter"), esc(p.name), t("October's statement · " + eur(64820) + " in all", "Fatura de outubro · " + eur(64820) + " no total"), amt(-60000)),
          row(mark("diamond"), t("December's statement", "Fatura de dezembro"), t("Rahvo is " + eur(10000) + " off from the bank", "O Rahvo está " + eur(10000) + " diferente do banco"), chip("warn", t("Off", "Diferente")))]),
          pros: [t("Spec 07 as written: the statement is every line by purchase date.", "O spec 07 como está: a fatura é cada lançamento pela data da compra."), t("The statement-total matching signal fails for six payments.", "O sinal de igualdade com a fatura falha em seis pagamentos.")] }]);
  }

  /* ------------------------------------------------------- screen: review */
  function pairRows(a, b, link) {
    return '<div class="card card--flush cd-pair"><ul class="list">' + row(mark("bar", "var(--ink)"), a[0], a[1], amt(a[2], false)) + '</ul><p class="cd-pair__link">' + link + '</p><ul class="list">' + row(mark("bar", "var(--ink)"), b[0], b[1], amt(b[2], false)) + "</ul></div>";
  }
  function why(rows, total) {
    return '<ul class="cd-why">' + rows.map(function (r) { return "<li><span>" + r[0] + "</span><b>" + r[1] + "</b></li>"; }).join("") + '<li style="border-top:1px solid var(--line);padding-top:4px"><span>' + t("Score", "Pontuação") + "</span><b>" + total + "</b></li></ul>";
  }
  var DEBIT = [t("LIQUIDACAO CARTAO CREDITO", "LIQUIDACAO CARTAO CREDITO"), t("Checking · Fri 8 Jan", "Conta corrente · sex 8 jan"), -DEC_TOTAL];
  var CREDIT = [t("PAYMENT RECEIVED", "PAGAMENTO RECEBIDO"), CARD.name + t(" · Sat 9 Jan", " · sáb 9 jan"), DEC_TOTAL];
  function reviewHTML(st) {
    if (st === "suggest") {
      return '<div class="cd-col"><section class="card cd-review"><p class="overline">' + t("Instalments found · " + CARD.name, "Parcelas encontradas · " + CARD.name) + "</p><h2>" + t("Is this instalment 2 of 4?", "Esta é a parcela 2 de 4?") + "</h2>" +
        list([row(mark("quarter"), "CURSO ONLINE 02/04", CARD.name + " · " + day("2026-12-05", "short"), amt(-4000))]) +
        "<p>" + t("The description ends in “02/04”. If it is, it's a " + eur(16000) + " purchase in 4, and the last two are already committed.", "A descrição termina em “02/04”. Se for, é uma compra de " + eur(16000) + " em 4, e as duas últimas já estão comprometidas.") + "</p>" +
        '<div class="cd-preview"><p class="overline">' + t("What this changes", "O que isto muda") + "</p>" + instCells(4, 1, true) + sums([
          [t("Instalment 1 · November", "Parcela 1 · novembro"), t("found: “CURSO ONLINE 01/04”", "achada: “CURSO ONLINE 01/04”")],
          [t("This one · December · Fixed", "Esta · dezembro · Fixos"), eur(-4000)],
          [t("January and February · committed", "Janeiro e fevereiro · comprometidas"), eur(-4000) + t(" each", " cada")]]) +
        "<p>" + t("The next ones of the same shop, amount and “/04” join the plan on their own.", "As próximas da mesma loja, valor e “/04” entram no parcelamento sozinhas.") + "</p></div>" +
        '<div class="cd-acts"><button class="btn" type="button">' + t("Yes, 4 instalments", "Sim, 4 parcelas") + '</button><button class="btn btn--secondary" type="button">' + t("Not instalments", "Não é parcela") + "</button></div></section>" +
        section(t("Done", "Feito"), list([row(mark("square"), "CURSO ONLINE 03/04", t("Joined “Online course” on its own · 5 Jan", "Entrou em “Curso online” sozinha · 5 jan"), amt(-4000))])) + "</div>";
    }
    if (st === "payment") {
      return '<div class="cd-col"><p class="cd-where">' + t("Paying the statement is a transfer from checking to the card: both sides count nowhere in the month.", "Pagar a fatura é uma transferência da conta corrente para o cartão: os dois lados não contam em lugar nenhum no mês.") + "</p>" +
        section(t("Paired on its own · today", "Pareado sozinho · hoje"), pairRows(DEBIT, CREDIT, t("Statement payment · December", "Pagamento da fatura · dezembro")) +
        '<div class="card" style="margin-top:12px">' + why([[t("Same amount", "Mesmo valor"), "0.40"], [t("1 day apart", "1 dia de diferença"), "0.15"], [t("From the card's “paid from” account", "Da conta que “paga” o cartão"), "0.20"], [t("Equals December's statement", "Igual à fatura de dezembro"), "0.20"]], "0.95 · " + t("paired", "pareado")) +
        '<div class="cd-acts" style="margin-top:12px">' + act(t("Not a card payment: undo", "Não é pagamento: desfazer")) + "</div></div>") + "</div>" +
        alts(7, t("The two card signals", "Os dois sinais do cartão"), t("A card has no IBAN, so the IBAN signals of spec 03 rarely fire.", "Um cartão não tem IBAN, então os sinais de IBAN do spec 03 quase nunca disparam."), [
          { tag: "A", assumed: true, title: t("“Paid from” 0.20 and “equals a statement” 0.20", "“Paga por” 0,20 e “igual à fatura” 0,20"), body: list([row(mark("check" in T ? "square" : "square"), t("With “paid from” set", "Com “paga por” definido"), t("0.95 · paired, nothing to review", "0,95 · pareado, nada a revisar"), chip("ok", t("Auto", "Auto"))), row(mark("half"), t("Without it", "Sem ele"), t("0.75 · asked once, then a rule", "0,75 · perguntado uma vez, depois uma regra"), chip("warn", t("Asked", "Pergunta")))]),
            pros: [t("The usual payment never shows up in Review.", "O pagamento comum nunca aparece na Revisão."), t("Two more signals to version with the matcher.", "Mais dois sinais para versionar com o matcher.")] },
          { tag: "B", title: t("No new signals", "Nenhum sinal novo"), body: '<div class="card cd-review"><b>' + t("Is this one payment between your accounts?", "Isto é um pagamento entre suas contas?") + '</b><p class="small muted">' + t("0.55 · same amount, 1 day apart", "0,55 · mesmo valor, 1 dia de diferença") + '</p><div class="cd-acts"><button class="btn" type="button">' + t("Yes, and always", "Sim, e sempre") + '</button><button class="btn btn--secondary" type="button">' + t("No", "Não") + "</button></div></div>",
            pros: [t("Nothing new in the matcher.", "Nada novo no matcher."), t("The first payment of every card is asked; the rule does the rest.", "O primeiro pagamento de cada cartão é perguntado; a regra faz o resto.")] }]) +
        alts(6, t("The card books the payment a week later", "O cartão lança o pagamento uma semana depois"), t("Checking paid on 8 Jan; the card booked it on 15 Jan, 7 days later.", "A conta corrente pagou em 8 jan; o cartão lançou em 15 jan, 7 dias depois."), [
          { tag: "A", assumed: true, title: t("−1 / +5 days, as every transfer", "−1 / +5 dias, como toda transferência"), body: list([row(mark("quarter"), DEBIT[0], t("Checking · waits in Review: to whom?", "Conta corrente · espera na Revisão: para quem?"), amt(-DEC_TOTAL, false)), row(mark("circle"), CREDIT[0], CARD.name + t(" · waits in Review: from where?", " · espera na Revisão: de onde?"), amt(DEC_TOTAL))]),
            pros: [t("One window for every pair.", "Uma janela para todos os pares."), t("Slow issuers send both sides to Review every month, until you pair them.", "Emissores lentos mandam os dois lados para a Revisão todo mês, até você parear.")] },
          { tag: "B", title: t("Up to +10 days for credits on a card", "Até +10 dias para créditos num cartão"), body: list([row(mark("bar", "var(--ink)"), t("Statement payment · December", "Pagamento da fatura · dezembro"), t("8 Jan → 15 Jan · paired on its own", "8 jan → 15 jan · pareado sozinho"), chip("ok", t("Auto", "Auto")))]),
            pros: [t("Slow issuers just work.", "Emissores lentos simplesmente funcionam."), t("A wider window: a little more room for a wrong pair.", "Uma janela maior: um pouco mais de espaço para um par errado.")] }]);
    }
    /* no-card */
    var debit = [t("PAG CARTAO GOLD", "PAG CARTAO GOLD"), t("Checking · Fri 8 Jan · no card in Rahvo", "Conta corrente · sex 8 jan · nenhum cartão no Rahvo"), -DEC_TOTAL];
    return '<div class="cd-col"><p class="cd-where">' + t("The bank shares only checking, and no card account exists yet. If the payment counted as spending and the purchases were typed by hand too, the same money would count twice.", "O banco só compartilha a conta corrente, e ainda não existe conta de cartão. Se o pagamento contasse como gasto e as compras também fossem lançadas à mão, o mesmo dinheiro contaria duas vezes.") + "</p></div>" +
      alts(5, t("A card payment with no card account", "Pagamento de cartão sem conta de cartão"), "", [
        { tag: "A", assumed: true, title: t("Ask: add the card?", "Perguntar: adicionar o cartão?"), body: '<div class="card cd-review"><b>' + t("This looks like a credit card payment. Add the card?", "Isto parece pagamento de cartão de crédito. Adicionar o cartão?") + "</b>" +
          list([row(mark("quarter"), debit[0], debit[1], amt(debit[2], false))]) +
          '<p class="small muted">' + t("Until you answer it counts as Unplanned, marked “card?”.", "Até você responder conta como Não planejado, marcado “cartão?”.") + '</p><div class="cd-acts"><a class="btn" href="card-new.html">' + t("Add the card", "Adicionar o cartão") + '</a><button class="btn btn--secondary" type="button">' + t("It isn't a card", "Não é cartão") + "</button></div></div>",
          pros: [t("The purchases count, on their days, once the card exists.", "As compras contam, nos seus dias, quando o cartão existir."), t("One more question in Review.", "Mais uma pergunta na Revisão.")] },
        { tag: "B", title: t("An expense for good", "Um gasto de vez"), body: list([row(mark("quarter"), t("Card statement", "Fatura do cartão"), t("Checking · 8 Jan · Unplanned", "Conta corrente · 8 jan · Não planejado"), amt(-DEC_TOTAL, false))]),
          pros: [t("No question: the card is just a way of paying.", "Sem pergunta: o cartão é só um meio de pagamento."), t("December's dinner counts in January, as one " + eur(DEC_TOTAL) + " line; nothing says what it was.", "O jantar de dezembro conta em janeiro, como uma linha de " + eur(DEC_TOTAL) + "; nada diz o que foi.")] }]);
  }

  /* ------------------------------------------------------- screen: the month */
  function czRow(op, label, meta, val, shape, cls) {
    return '<li><div class="cz__row' + (cls ? " " + cls : "") + '"><span class="cz__op" aria-hidden="true">' + op + '</span><span class="cz__body"><span class="cz__label">' + label + '</span><span class="cz__meta">' + meta + "</span></span>" +
      '<span class="cz__val amount' + (val < 0 && /total|sub/.test(cls || "") ? " amount--bad" : "") + (op === "+" && val > 0 ? " amount--in" : "") + '">' + (op === "+" && val > 0 ? plus(val) : eur(val)) + "</span></div></li>";
  }
  function cascade(m, notes) {
    notes = notes || {};
    return '<ol class="cz cz--static card card--flush">' +
      czRow("+", t("Income received", "Receita recebida"), t("Salary + 1 other", "Salário + 1 outra"), m.income) +
      czRow("+", t("Carried from November", "Trazido de novembro"), t("All of its result", "Todo o resultado"), m.carried) +
      czRow("−", t("Fixed", "Fixos"), notes.fixed || t("6 of 7 paid · " + eur(12000) + " to come · 2 card instalments", "6 de 7 pagos · " + eur(12000) + " a vir · 2 parcelas do cartão"), -m.fixed) +
      czRow("−", t("Saving", "Poupança"), t("1 of 2 done", "1 de 2 feitos"), -m.saving) +
      czRow("−", t("Variable", "Variáveis"), notes.variable || t("4 envelopes", "4 envelopes"), -m.variable) +
      czRow("=", t("Free to spend", "Livre para gastar"), t("What the plan leaves", "O que o plano deixa"), m.fts, null, "cz__row--sub") +
      czRow("−", t("Unplanned so far", "Não planejado até agora"), notes.unplanned || t("3 expenses with no plan item", "3 gastos sem item do plano"), -m.unplanned) +
      czRow("−", t("Overrun", "Excesso"), notes.overrun || t("Eating out over", "Comer fora acima"), -m.overrun) +
      czRow("=", t("Free now", "Livre agora"), m.days + t(" days to salary", " dias até o salário"), m.free, null, "cz__row--total") + "</ol>";
  }
  function miniCascade(m, keys, notes) {
    notes = notes || {};
    var R = {
      fixed: ["−", t("Fixed", "Fixos"), notes.fixed || "", -m.fixed, ""], variable: ["−", t("Variable", "Variáveis"), notes.variable || "", -m.variable, ""],
      unplanned: ["−", t("Unplanned", "Não planejado"), notes.unplanned || "", -m.unplanned, ""], overrun: ["−", t("Overrun", "Excesso"), notes.overrun || "", -m.overrun, ""],
      free: ["=", t("Free now", "Livre agora"), notes.free || "", m.free, "cz__row--total"]
    };
    return '<ol class="cz cz--static card card--flush">' + keys.map(function (k) { var r = R[k]; return czRow(r[0], r[1], r[2], r[3], null, r[4]); }).join("") + "</ol>";
  }
  function monthHTML() {
    var m = month();
    var hero = '<section class="card hero mo-hero"><div class="mo-hero__btn"><span class="overline">' + t("Free now", "Livre agora") + '</span><span class="mo-hero__fig">' + figure(m.free, 44) + "</span></div>" +
      '<ul class="mo-hero__facts"><li><b>' + m.days + t(" days", " dias") + "</b>" + t("to salary · 27 Dec", "até o salário · 27 dez") + "</li><li><b>" + eur(Math.round(m.free / m.days)) + "</b>" + t("a day", "por dia") + "</li></ul></section>";
    var sig = banner("", "circle", t("The card is already counted.", "O cartão já está contado."),
      t("Free now " + eur(m.free) + " · " + eur(DEC_SO_FAR) + " on the " + CARD.name + " so far, due on 10 Jan. Your checking balance drops only when the statement is paid.", "Livre agora " + eur(m.free) + " · " + eur(DEC_SO_FAR) + " no " + CARD.name + " até agora, vence em 10 jan. O saldo da conta corrente só cai quando a fatura for paga."),
      act(t("See the card", "Ver o cartão"), "card.html"));
    var fixedDetail = section(t("Fixed · what is behind it", "Fixos · o que tem por trás"), list([
      row(mark("square"), t("Rent", "Aluguel"), t("Paid 1 Dec", "Pago 1 dez"), '<span class="amount">' + eur(-85000) + "</span>"),
      row(mark("square"), t("5 more paid", "Mais 5 pagos"), t("Electricity, phone, pass, gym, streaming", "Luz, celular, passe, academia, streaming"), '<span class="amount">' + eur(-26240) + "</span>"),
      row(mark("ring", T.square), t("Home insurance", "Seguro da casa"), t("Due 22 Dec · to come", "Vence 22 dez · a vir"), '<span class="amount">' + eur(-12000) + "</span>"),
      row(mark("square"), esc(LAPTOP.name), t("Card instalment 3 of 6 · December's statement", "Parcela 3 de 6 do cartão · fatura de dezembro") + "</span>" + instCells(6, 2, true) + "<span>", '<span class="amount">' + eur(-10000) + "</span>", "instalments.html"),
      row(mark("square"), esc(COURSE.name), t("Card instalment 2 of 4 · December's statement", "Parcela 2 de 4 do cartão · fatura de dezembro") + "</span>" + instCells(4, 1, true) + "<span>", '<span class="amount">' + eur(-4000) + "</span>", "suggest.html")
    ]) + '<p class="mo-detail__foot">' + t("Already committed next month: " + eur(INST_NEXT) + " in 2 card instalments. When January opens they are already there; nothing is typed.", "Já comprometido no mês que vem: " + eur(INST_NEXT) + " em 2 parcelas do cartão. Quando janeiro abrir elas já estarão lá; nada é digitado.") + "</p>");
    var b = month({ inst: 0, unplanned: MONTH.unplanned + 10000, overrun: MONTH.overrun + 2500 });
    return '<div class="cd-col">' + hero + '<div class="mo-signals">' + sig + "</div>" + cascade(m) + '<p class="cz__key">' + t("A card purchase counts on the day it was made, on its own line: the statement and its payment count nowhere.", "Uma compra no cartão conta no dia em que foi feita, na sua linha: a fatura e o pagamento não contam em lugar nenhum.") + "</p>" + fixedDetail + "</div>" +
      alts(3, t("Which line an instalment counts on", "Em que linha a parcela conta"), t("December holds two: the laptop (in no envelope) and the course (Personal).", "Dezembro tem duas: o notebook (em nenhum envelope) e o curso (Pessoal)."), [
        { tag: "A", assumed: true, title: t("Fixed: committed money", "Fixos: dinheiro comprometido"), body: miniCascade(m, ["fixed", "variable", "unplanned", "overrun", "free"], { fixed: t("incl. 2 instalments · " + eur(INST_NOW), "inclui 2 parcelas · " + eur(INST_NOW)), variable: t("Personal: " + eur(3500) + " of " + eur(5000), "Pessoal: " + eur(3500) + " de " + eur(5000)) }),
          pros: [t("Reads as what it is: money already promised, like rent.", "Lê-se como é: dinheiro já prometido, como o aluguel."), t("The course doesn't show in Personal.", "O curso não aparece em Pessoal.")] },
        { tag: "B", title: t("The line of its plan item", "A linha do seu item do plano"), body: miniCascade(b, ["fixed", "variable", "unplanned", "overrun", "free"], { fixed: t("no instalment this month", "nenhuma parcela neste mês"), variable: t("Personal: " + eur(7500) + " of " + eur(5000), "Pessoal: " + eur(7500) + " de " + eur(5000)), unplanned: t("incl. the laptop · " + eur(10000), "inclui o notebook · " + eur(10000)), overrun: t("Eating out, Personal", "Comer fora, Pessoal") }),
          pros: [t("Spending reads by what it was for.", "Os gastos se leem pelo que foram."), t("Only the instalments still to come sit on Fixed, in later months.", "Só as parcelas ainda por vir ficam em Fixos, nos meses seguintes.")] }]);
  }
  function monthsStrip(vals, max) {
    var names = ["2026-10-01", "2026-11-01", "2026-12-01", "2027-01-01", "2027-02-01", "2027-03-01"];
    return '<div class="cd-months">' + vals.map(function (v, i) {
      var n = Math.round(v / max * 6), b = "";
      for (var y = 0; y < 6; y++) b += 5 - y < n ? DM.cell("square", 0, y, T.square) : DM.cell("circle", 0, y, "var(--dot)").replace('r=".42"', 'r=".16"');
      return '<div><svg viewBox="0 0 1 6" preserveAspectRatio="xMidYMax meet" aria-hidden="true">' + b + "</svg><b>" + (v ? eur(-v).replace(/[.,]00$/, "") : "—") + "</b><span>" + new Intl.DateTimeFormat(t("en-GB", "pt-BR"), { month: "short", timeZone: "UTC" }).format(new Date(names[i] + "T00:00:00Z")).replace(".", "") + "</span></div>";
    }).join("") + "</div>";
  }
  function instMonthHTML() {
    var a = month(), b = month({ inst: 0, unplanned: MONTH.unplanned + 4000 });
    return '<div class="cd-col"><p class="cd-where">' + t("The central choice of spec 07. The " + eur(60000) + " laptop, bought on 2 Oct and split in 6, seen three ways: how much of it each month counts, and December as it would read.", "A escolha central do spec 07. O notebook de " + eur(60000) + ", comprado em 2 out e parcelado em 6, visto de três jeitos: quanto dele cada mês conta, e dezembro como ficaria.") + "</p></div>" +
      alts(1, t("Instalments in the month", "Parcelas no mês"), "", [
        { tag: "A", assumed: true, title: t("Each instalment in the month of its statement", "Cada parcela no mês da sua fatura"), body: monthsStrip([10000, 10000, 10000, 10000, 10000, 10000], 60000) +
          miniCascade(a, ["fixed", "unplanned", "free"], { fixed: t("laptop 3/6, course 2/4", "notebook 3/6, curso 2/4") }) +
          '<p class="small muted">' + t("Already committed next month: " + eur(INST_NEXT) + " in 2 card instalments.", "Já comprometido no mês que vem: " + eur(INST_NEXT) + " em 2 parcelas do cartão.") + "</p>",
          pros: [t("No month looks broken, and the next ones don't look free.", "Nenhum mês parece quebrado, e os seguintes não parecem livres."), t("Needs instalment plans, and marking shape B by hand.", "Precisa de parcelamentos, e de marcar a forma B à mão.")] },
        { tag: "B", title: t("The whole amount on the purchase day", "O valor inteiro no dia da compra"), body: monthsStrip([60000, 0, 0, 0, 0, 0], 60000) +
          miniCascade(b, ["fixed", "unplanned", "free"], { fixed: t("no instalments", "nenhuma parcela"), unplanned: t("incl. CURSO ONLINE 02/04", "inclui CURSO ONLINE 02/04") }) +
          '<p class="small muted">' + t("Nothing committed: next month looks " + eur(INST_NEXT) + " freer than it is.", "Nada comprometido: o mês que vem parece " + eur(INST_NEXT) + " mais livre do que é.") + "</p>",
          pros: [t("Spec 01 as written; nothing to build.", "O spec 01 como está; nada a construir."), t("Brazil's shape A still spreads on its own: each instalment is a bank line.", "A forma A do Brasil continua espalhada: cada parcela é um lançamento do banco.")] },
        { tag: "C", title: t("You choose, per purchase", "Você escolhe, por compra"), body: radios("count", "split", [
          ["split", t("In instalments", "Em parcelas"), t("6 × " + eur(10000) + ", Oct – Mar", "6 × " + eur(10000) + ", out – mar")],
          ["once", t("All on the purchase day", "Tudo no dia da compra"), t(eur(60000) + " in October", eur(60000) + " em outubro")]], t("Count it", "Contar")) +
          '<p class="small muted">' + t("A field of “Split in instalments”. Default: in instalments (A), or all at once (B).", "Um campo de “Parcelar”. Padrão: em parcelas (A), ou tudo de uma vez (B).") + "</p>",
          pros: [t("Fits both habits.", "Serve aos dois hábitos."), t("One more choice on every split; months differ by purchase.", "Mais uma escolha em cada parcelamento; os meses mudam por compra.")] }]);
  }

  /* ---------------------------------------------------- the page around */
  var NOTES = {
    accounts: [t("Cards get their own section, between the accounts and those kept by hand: what you owe is a debt, shown with a minus, never added to what you have.", "Os cartões ganham uma seção própria, entre as contas e as mantidas à mão: o que você deve é dívida, com sinal de menos, nunca somada ao que você tem."),
      t("Each card says when its statement closes and how much is on it, with the limit drawn as a row of cells. The limit is never counted.", "Cada cartão diz quando a fatura fecha e quanto tem nela, com o limite desenhado como uma fileira de células. O limite nunca é somado."),
      t("Decision 9 (what BPI and ActivoBank share) is open: until it is checked, cards are kept by hand, and a synced one is a bonus. Both are shown.", "A decisão 9 (o que BPI e ActivoBank compartilham) está em aberto: até ser verificada, os cartões são mantidos à mão, e um sincronizado é bônus. Os dois aparecem.")],
    card: [t("The card screen: what you owe on top, then the statement in focus, then the other one, then the instalments. Closing and due day always in view.", "A tela do cartão: o que você deve em cima, depois a fatura em foco, depois a outra, depois os parcelamentos. Dia de fechamento e de vencimento sempre à vista."),
      t("A statement is derived, never stored: lines by purchase date between two closing days, plus what was left unpaid. Its total and its status are computed.", "A fatura é derivada, nunca guardada: lançamentos pela data da compra entre dois fechamentos, mais o que ficou sem pagar. O total e o estado são calculados."),
      t("Shapes keep the month's meaning: ▲ envelope, ◔ not in the plan, ■ instalment (Fixed), ● refund, ▬ the payment, a transfer that counts nowhere.", "As formas mantêm o sentido do mês: ▲ envelope, ◔ fora do plano, ■ parcela (Fixos), ● estorno, ▬ o pagamento, uma transferência que não conta.")],
    form: [t("The forms follow entry/: fields one under the other, the amount largest, “what this changes” worked out before saving, the buttons always in reach.", "Os formulários seguem entry/: campos um embaixo do outro, o valor maior, “o que isto muda” calculado antes de salvar, os botões sempre à mão.")],
    plan: [t("An instalment plan is an interpretation: it can be ended or undone, and the purchase stays in the record.", "Um parcelamento é uma interpretação: pode ser encerrado ou desfeito, e a compra continua no registro."),
      t("One cell per instalment: ■ billed, ◗ on the open statement, ○ to come.", "Uma célula por parcela: ■ cobrada, ◗ na fatura aberta, ○ a vir.")],
    review: [t("Questions about a card go to Review, as the other pairs of spec 03. Each answer can become a rule.", "Perguntas sobre um cartão vão para a Revisão, como os outros pares do spec 03. Cada resposta pode virar uma regra.")],
    month: [t("The month gets no new line: a card purchase counts on its own line on the day it was made; instalments are on Fixed (assumed); the statement and its payment count nowhere.", "O mês não ganha linha nova: uma compra no cartão conta na sua linha no dia em que foi feita; as parcelas ficam em Fixos (assumido); a fatura e o pagamento não contam em lugar nenhum."),
      t("One signal explains why Free now is lower than the checking balance suggests.", "Um sinal explica por que o Livre agora é menor do que o saldo da conta corrente sugere.")]
  };
  var TITLES = {
    accounts: [t("Accounts", "Contas"), t("Where your money is", "Onde está o seu dinheiro")],
    card: [CARD.name, t("Credit card · Your bank · " + CARD.pan + " · synced 5 min ago", "Cartão de crédito · Seu banco · " + CARD.pan + " · sincronizado há 5 min")],
    form: [CARD.name, ""], plan: [t("Instalments", "Parcelas"), CARD.name],
    review: [t("Review", "Revisão"), t("What Rahvo couldn't decide alone", "O que o Rahvo não conseguiu decidir sozinho")],
    month: [t("December", "Dezembro"), t("27 Nov – 26 Dec · day 22 of 30", "27 nov – 26 dez · dia 22 de 30")]
  };
  var TODAY_OF = { open: "18 Dec", closed: "29 Dec", paid: "9 Jan", partial: "11 Jan", overdue: "12 Jan" };
  function frame(view, start) {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "month.html", transactions: "../entry/transactions.html", review: "suggest.html", accounts: "accounts.html", settings: "../shell/settings.html" };
    var tt = TITLES[view], word = tt[0], title = document.querySelector(".topbar__title");
    if (start === "card-new") word = t("New card", "Novo cartão");
    document.documentElement.lang = t("en", "pt-BR");
    document.title = "Rahvo · " + word;
    title.innerHTML = '<span class="sr-only">' + word + "</span>" + DM.svg(word.normalize("NFD").replace(/[̀-ͯ]/g, "").toUpperCase(), { shape: "perglyph", glyphShapes: ["square", "circle", "diamond", "triangle"], height: "1em" });
    Object.keys(names).forEach(function (k) {
      var a = document.querySelector(".nav__item--" + k);
      a.setAttribute("href", to[k]);
      a.lastElementChild.textContent = names[k];
    });
    document.querySelector(".nav").setAttribute("aria-label", t("Main", "Principal"));
    document.querySelector(".nav__logo").setAttribute("href", to.month);
    var gear = document.querySelector(".topbar__settings");
    if (gear) gear.outerHTML = '<a class="mo-account" href="../shell/settings.html" aria-label="' + t("Account and settings · Alex", "Conta e ajustes · Alex") + '"><span class="avatar" aria-hidden="true">A</span></a>';
    var back = { card: "accounts.html", form: start === "card-new" ? "accounts.html" : start === "closing-date" ? "closed.html" : "card.html", plan: "card.html" }[view];
    if (back) title.insertAdjacentHTML("beforebegin", '<a class="icon-btn cd-back" href="' + back + '" aria-label="' + t("Back", "Voltar") + '">' + window.rahvoIcon("back") + "</a>");
    var sub = tt[1];
    if (view === "card") sub += " · " + t("today ", "hoje ") + (lang === "pt" ? TODAY_OF[start].replace("Dec", "dez").replace("Jan", "jan") : TODAY_OF[start]);
    document.querySelector(".mo-sub").textContent = sub;
    document.querySelector(".dn ul").innerHTML = NOTES[view].map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button";
    b.textContent = t("EN → PT", "PT → EN");
    b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", switchLang);
    document.querySelector(".mock").appendChild(b);
  }

  function render(view, start) {
    if (view === "accounts") return accountsHTML();
    if (view === "card") return '<div class="cd-col">' + cardHTML(STATES[start]) + "</div>" + cardAlts(start === "open" ? "open" : STATES[start].status === "due" ? "closed" : start);
    if (view === "form") return start === "card-new" ? cardNewHTML() : start === "closing-date" ? closingHTML() : splitHTML();
    if (view === "plan") return planHTML();
    if (view === "review") return reviewHTML(start);
    if (view === "month") return start === "instalments" ? instMonthHTML() : monthHTML();
    return "";
  }

  window.rahvoCards = { t: t, lang: lang, switchLang: switchLang };
  document.addEventListener("DOMContentLoaded", function () {
    var view = document.body.dataset.view, start = document.body.dataset.start;
    if (!view) return;
    frame(view, start);
    document.getElementById("cd-main").innerHTML = render(view, start);
    /* Links keep the language */
    document.addEventListener("click", function (e) {
      var a = e.target.closest('a[href*=".html"]');
      if (a && a.getAttribute("href").indexOf("?") < 0) { var h = a.getAttribute("href").split("#"); a.setAttribute("href", h[0] + "?lang=" + lang + (h[1] ? "#" + h[1] : "")); }
    });
  });
})();
