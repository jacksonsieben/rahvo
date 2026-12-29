/*
 * Rahvo mockups: plan items that don't come every month (issue #132). Not app
 * code.
 *
 * <body data-view="…" data-start="…"> picks the screen and its state. All
 * figures are worked out from the made-up plan below, so the plan, the month,
 * every "what this changes" and the year add up. Names and figures are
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
  function whole(n) { return eur(n).replace(/[.,]00(?=\D*$)/, ""); }
  function typed(n) { return (n / 100).toFixed(2).replace(".", t(".", ",")); }
  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }

  /* --------------------------------------------------------------- dates */
  function D(iso) { return new Date(iso + "T00:00:00Z"); }
  function iso(d) { return d.toISOString().slice(0, 10); }
  function addDays(s, n) { var d = D(s); d.setUTCDate(d.getUTCDate() + n); return iso(d); }
  function day(s, opts) {
    var o = { day: "numeric", month: "short", timeZone: "UTC" };
    if (opts === "year") o.year = "numeric";
    else if (opts) o.weekday = "short";
    return new Intl.DateTimeFormat(t("en-GB", "pt-BR"), o).format(D(s)).replace(/\./g, "").replace(/ de /g, " ");
  }
  function weeks(a, b) { return Math.round((D(b) - D(a)) / 864e5 / 7); }
  /* Periods run from the 27th (payday) to the 26th and are named after the
     month they mostly cover. Index 0 is December 2026 (27 Nov – 26 Dec). */
  var TODAY = "2026-12-18";
  function periodOf(s) {
    var y = +s.slice(0, 4), m = +s.slice(5, 7), d = +s.slice(8, 10);
    if (d >= 27) m += 1;
    return (y - 2026) * 12 + (m - 12);
  }
  function monthName(k, long) {
    var d = new Date(Date.UTC(2026, 11 + k, 1));
    var s = new Intl.DateTimeFormat(t("en-GB", "pt-BR"), { month: long ? "long" : "short", timeZone: "UTC" }).format(d).replace(".", "");
    return long ? s : s.slice(0, 3);
  }
  function cap(s) { return s.charAt(0).toUpperCase() + s.slice(1); }

  /* ---------------------------------------------------------------- data
   * The approved December: 27 Nov – 26 Dec, day 22 of 30, today 18 Dec. The
   * monthly plan is the one of the month design; four items come at another
   * pace. Shares are worked out by the catch-up rule: what is still to put
   * aside ÷ the periods left up to the one it falls in, that one included. */
  var IT = {
    insurance: { id: "insurance", name: t("Car insurance", "Seguro do carro"), a: 42000, rh: "year", next: "2027-01-12", last: "2026-01-12", spread: true,
      put: 35000, share: 3500, raw: "SEGUROS ALFA" },
    domain: { id: "domain", name: t("Website domain", "Domínio do site"), a: 1500, rh: "year", next: "2027-03-14", last: "2026-04-02", spread: true,
      put: 1000, share: 125, raw: "REGISTO WEB" },
    barber: { id: "barber", name: t("Barber", "Barbeiro"), a: 2200, rh: "about", n: 6, m: 8, last: "2026-12-16", spread: false, raw: "BARBEARIA DO BAIRRO",
      paid: [["2026-07-17", 2000], ["2026-09-04", 2000], ["2026-10-30", 2200], ["2026-12-16", 2200]] },
    dentist: { id: "dentist", name: t("Dentist", "Dentista"), a: 9000, rh: "once", next: "2026-12-21", spread: false }
  };
  IT.barber.next = addDays(IT.barber.last, IT.barber.n * 7);
  IT.barber.until = addDays(IT.barber.last, IT.barber.m * 7);

  var MONTHLY = { rent: 85000, paid5: 26240, home: 12000 };
  var MONTHLY_TOTAL = MONTHLY.rent + MONTHLY.paid5 + MONTHLY.home;
  var BASE = { income: 249500, carried: -8000, saving: 30000, variable: 63000, unplanned: 2740, overrun: 2150, days: 9 };
  /* What the four items take from December's Fixed line, by how they count:
     all = in the month each falls in; spread = a part every month (the barber
     too, about 30.4 / 49 of €22); mixed = by interval (recommended). */
  var BARBER_SHARE = 1365;
  var DEC_OF = {
    all: IT.barber.a + IT.dentist.a,
    spread: BARBER_SHARE + IT.dentist.a + IT.insurance.share + IT.domain.share,
    mixed: IT.barber.a + IT.dentist.a + IT.insurance.share + IT.domain.share
  };
  function month(o) {
    var m = Object.assign({}, BASE, { extra: DEC_OF.mixed }, o || {});
    m.fixed = MONTHLY_TOTAL + m.extra;
    m.fts = m.income + m.carried - m.fixed - m.saving - m.variable;
    m.free = m.fts - m.unplanned - m.overrun;
    return m;
  }

  /* The next twelve periods: where each item falls. ■ on a date, ◗ around
     then (approximate), · a part put aside. */
  function falls(it) {
    var out = {};
    if (it.rh === "year") out[periodOf(it.next)] = "on";
    if (it.rh === "once") out[periodOf(it.next)] = "on";
    if (it.rh === "about") {
      out[periodOf(it.last)] = "paid";
      var mid = addDays(it.last, (it.n + it.m) / 2 * 7);
      for (var k = 0; k < 9; k++) {
        var p = periodOf(addDays(mid, -7));
        if (p > 11) break;
        out[p] = "around";
        mid = addDays(mid, (it.n + it.m) / 2 * 7);
      }
    }
    return out;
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
  function money(n) { return '<span class="amount">' + eur(n) + "</span>"; }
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
  function section(title, inner, right) {
    return '<section><div class="section-title"><h2>' + title + "</h2>" + (right || "") + "</div>" + inner + "</section>";
  }
  function list(rows) { return '<div class="card card--flush"><ul class="list">' + rows.join("") + "</ul></div>"; }
  function sub(text) { return '<li class="rc-sub" aria-hidden="false"><p class="cd-day">' + text + "</p></li>"; }
  /* Twelve cells: the shares put aside so far ■, the rest ○ */
  function putCells(it) {
    var n = Math.round(12 * (it.put + it.share) / it.a), b = "";
    for (var x = 0; x < 12; x++) b += x < n ? DM.cell("square", x, 0, T.square) : DM.cell("ring", x, 0, "var(--ink-3)");
    return '<svg class="cd-inst" viewBox="0 0 12 1" style="width:' + 12 * 12 + 'px" aria-hidden="true">' + b + "</svg>";
  }
  /* An open decision: its options side by side. o = [{ tag, rec, title, body, pros }] */
  function alts(n, title, intro, options) {
    return '<section class="cd-alts" aria-label="' + t("Decision ", "Decisão ") + n + '"><header><p class="overline">' + t("Decision ", "Decisão ") + n + t(" of issue #132", " da issue #132") + "</p><h2>" + title + "</h2>" + (intro ? "<p>" + intro + "</p>" : "") +
      '</header><div class="cd-alts__grid">' + options.map(function (o) {
        return '<div class="cd-alt' + (o.rec ? " rc-rec" : "") + '"><div class="cd-alt__tag"><span>' + o.tag + "</span>" + (o.rec ? chip("brand", t("Recommended", "Recomendada")) : "") + "</div><b>" + o.title + "</b>" + (o.body || "") +
          (o.pros ? '<ul class="cd-pros">' + o.pros.map(function (p) { return "<li>" + p + "</li>"; }).join("") + "</ul>" : "") + "</div>";
      }).join("") + "</div></section>";
  }

  /* How an item repeats, said in a few words */
  function rhythm(it) {
    if (it.rh === "year") return t("Every year", "Todo ano");
    if (it.rh === "about") return t("About every " + it.n + "–" + it.m + " weeks", "Mais ou menos a cada " + it.n + "–" + it.m + " semanas");
    if (it.rh === "once") return t("Just once", "Uma vez só");
    if (it.rh === "weeks") return t("Every " + it.n + " weeks", "A cada " + it.n + " semanas");
    return t("Every month", "Todo mês");
  }
  function when(it) {
    if (it.rh === "about") return t("next ", "próximo ") + day(it.next) + " – " + day(it.until);
    return day(it.next);
  }

  /* ---------------------------------------------- the next twelve months */
  function yearGrid(items, opts) {
    opts = opts || {};
    var head = '<span class="rc-year__name"></span>', totals = [], k;
    for (k = 0; k < 12; k++) { head += '<span class="rc-year__m">' + monthName(k) + "</span>"; totals.push(0); }
    var rows = items.map(function (it) {
      var f = falls(it), cells = "";
      for (var k = 0; k < 12; k++) {
        var c = f[k], shape = null, fill = null, label = "";
        if (c === "on" || c === "paid") { shape = "square"; fill = T.square; totals[k] += it.a; label = t("falls here", "cai aqui"); }
        else if (c === "around") { shape = "half"; fill = T.half; totals[k] += it.a; label = t("around here", "por volta daqui"); }
        else if (it.spread && opts.spread !== false && periodOf(it.next) > k) { shape = "circle"; fill = "var(--ink-3)"; label = t("a part put aside", "uma parte reservada"); }
        cells += '<span class="rc-year__c"' + (label ? ' title="' + monthName(k, true) + ": " + label + '"' : "") + ">" +
          (shape ? '<svg viewBox="0 0 1 1" aria-hidden="true">' + (shape === "circle" ? DM.cell("circle", 0, 0, fill).replace('r=".42"', 'r=".18"') : DM.cell(shape, 0, 0, fill)) + "</svg>" : "") + "</span>";
      }
      return '<div class="rc-year__row"><span class="rc-year__name"><b>' + esc(it.name) + "</b><small>" + whole(it.a) + " · " + rhythm(it).toLowerCase() + "</small></span>" + cells + "</div>";
    }).join("");
    var foot = '<span class="rc-year__name"><small>' + t("Falls in the month, €", "Cai no mês, €") + "</small></span>" + totals.map(function (v) { return '<span class="rc-year__t">' + (v ? Math.round(v / 100) : "") + "</span>"; }).join("");
    return '<div class="card rc-year" role="img" aria-label="' + t("When each item falls, over the next twelve months", "Quando cada item cai, nos próximos doze meses") + '"><div class="rc-year__row rc-year__head">' + head + "</div>" + rows + '<div class="rc-year__row rc-year__foot">' + foot + "</div>" +
      '<p class="rc-year__key">' + mark("square") + t(" on a date", " numa data") + " &nbsp; " + mark("half") + t(" around then", " por volta disso") + " &nbsp; " + '<svg class="dm" viewBox="0 0 1 1" style="height:16px;width:16px" aria-hidden="true">' + DM.cell("circle", 0, 0, "var(--ink-3)").replace('r=".42"', 'r=".18"') + "</svg>" + t(" a part put aside", " uma parte reservada") + "</p></div>";
  }

  /* ------------------------------------------------------- screen: the plan */
  function planRow(it, href) {
    var meta, trail, lead;
    if (it.spread) {
      meta = rhythm(it) + " · " + day(it.next) + " · " + eur(it.put + it.share) + t(" of ", " de ") + eur(it.a) + t(" put aside", " reservados") + "</span>" + putCells(it) + "<span>";
      trail = '<span class="amount">' + eur(it.share) + '</span><span class="rc-trail">' + t("this month", "neste mês") + "</span>";
      lead = mark("half", T.square);
    } else if (it.rh === "about") {
      meta = rhythm(it) + " · " + t("paid ", "pago em ") + day(it.last) + " · " + when(it);
      trail = money(it.a); lead = mark("square");
    } else {
      meta = rhythm(it) + " · " + day(it.next, true) + " · " + t("to come", "a vir");
      trail = money(it.a); lead = mark("ring", T.square);
    }
    return row(lead, esc(it.name), meta, trail, href);
  }
  function planHTML() {
    var m = month();
    var fixed = list([
      row(mark("square"), t("Rent", "Aluguel"), t("Every month · paid 1 Dec", "Todo mês · pago 1 dez"), money(MONTHLY.rent)),
      row(mark("square"), t("5 more, every month", "Mais 5, todo mês"), t("Electricity, phone, pass, gym, streaming · paid", "Luz, celular, passe, academia, streaming · pagos"), money(MONTHLY.paid5)),
      row(mark("ring", T.square), t("Home insurance", "Seguro da casa"), t("Every month · due 22 Dec · to come", "Todo mês · vence 22 dez · a vir"), money(MONTHLY.home)),
      sub(t("Not every month", "Não é todo mês")),
      planRow(IT.insurance, "item-year.html"), planRow(IT.domain, "item-year.html"), planRow(IT.barber, "item-weeks.html"), planRow(IT.dentist, "item-once.html")]);
    var saving = list([row(mark("vbar"), t("Emergency fund", "Reserva de emergência"), t("Every month · Savings account · done 2 Dec", "Todo mês · Poupança · feito 2 dez"), money(20000)),
      row(mark("ring", T.vbar), "Wise Jar", t("Every month · to come", "Todo mês · a vir"), money(10000))]);
    var variable = list([row(mark("triangle"), t("Groceries", "Mercado"), t("Every month · " + eur(24100) + " of " + eur(35000), "Todo mês · " + eur(24100) + " de " + eur(35000)), money(35000)),
      row(mark("triangle"), t("3 more envelopes", "Mais 3 envelopes"), t("Eating out, transport, personal", "Comer fora, transporte, pessoal"), money(28000))]);
    var leaves = '<section class="card"><p class="overline">' + t("What the plan leaves in December", "O que o plano deixa em dezembro") + "</p>" + sums([
      [t("Income received", "Receita recebida"), plus(m.income)], [t("Carried from November", "Trazido de novembro"), plus(m.carried)],
      [t("Fixed", "Fixos"), eur(-m.fixed)], [t("Saving", "Poupança"), eur(-m.saving)], [t("Variable", "Variáveis"), eur(-m.variable)],
      [t("Free to spend", "Livre para gastar"), eur(m.fts), true]]) +
      '<p class="mo-detail__foot">' + t("Fixed holds what falls this month (the barber, the dentist) and the parts put aside for what falls later (the insurance, the domain).", "Fixos tem o que cai neste mês (o barbeiro, o dentista) e as partes reservadas para o que cai depois (o seguro, o domínio).") + "</p></section>";
    return '<div class="cd-col">' +
      section(t("Fixed", "Fixos"), fixed, '<span class="amount">' + eur(m.fixed) + "</span>") +
      section(t("Saving", "Poupança"), saving, '<span class="amount">' + eur(m.saving) + "</span>") +
      section(t("Variable", "Variáveis"), variable, '<span class="amount">' + eur(m.variable) + "</span>") +
      section(t("Next twelve months", "Próximos doze meses"), yearGrid([IT.insurance, IT.domain, IT.barber, IT.dentist])) +
      leaves + '<div class="rc-adds"><a class="btn btn--secondary" href="item-year.html">' + t("Add a fixed item", "Adicionar fixo") + '</a><a class="btn btn--secondary" href="item-once.html">' + t("Add a one-off expense", "Adicionar gasto único") + "</a></div></div>";
  }

  /* ------------------------------------------------------------ the forms */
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
  function number(id, value) { return input(id, value, ' inputmode="numeric" class="input rc-n"'); }
  var REPEATS = function () {
    return [["month", t("Every month", "Todo mês")], ["year", t("Every year", "Todo ano")], ["months", t("Every few months", "A cada tantos meses")],
      ["weeks", t("Every few weeks", "A cada tantas semanas")], ["about", t("About every few weeks", "Mais ou menos a cada tantas semanas")], ["once", t("Just once", "Uma vez só")]];
  };
  /* The scenario each form starts from: December without the item. */
  var FORMS = {
    year: { title: t("New fixed item", "Novo item fixo"), name: IT.domain.name, a: IT.domain.a, rh: "year", on: "2027-03-14", spread: true,
      without: month({ extra: DEC_OF.mixed - IT.domain.share }), share: 375 },
    weeks: { title: t("New fixed item", "Novo item fixo"), name: IT.barber.name, a: IT.barber.a, rh: "about", on: IT.barber.last, spread: false,
      without: month({ extra: DEC_OF.mixed - IT.barber.a, unplanned: BASE.unplanned + IT.barber.a }) },
    once: { title: t("New one-off expense", "Novo gasto único"), name: IT.dentist.name, a: IT.dentist.a, rh: "once", on: IT.dentist.next, spread: false,
      without: month({ extra: DEC_OF.mixed - IT.dentist.a }) }
  };
  function repeatFields(f) {
    var rh = f.rh;
    if (rh === "month") return field("due", t("Day of the month · optional", "Dia do mês · opcional"), number("due", "14"), t("As today: every month, roughly on this day.", "Como hoje: todo mês, mais ou menos neste dia."));
    if (rh === "once") return field("on", t("On", "Em"), input("on", f.on, ' type="date"'), t("It is reserved from now until it is paid, then leaves the plan.", "Fica reservado de agora até ser pago, depois sai do plano."));
    if (rh === "about") return '<div class="cd-two rc-range">' + field("n", t("Every", "A cada"), number("n", "6")) + field("m", t("to … weeks", "a … semanas"), number("m", "8")) + "</div>" +
      field("last", t("Last time", "Última vez"), input("last", f.on, ' type="date"'), t("From your transactions: " + IT.barber.raw + ", " + eur(IT.barber.a) + ", " + day(IT.barber.last, true) + ". Next: between " + day(IT.barber.next) + " and " + day(IT.barber.until) + ", counted from each payment.",
        "Das suas transações: " + IT.barber.raw + ", " + eur(IT.barber.a) + ", " + day(IT.barber.last, true) + ". Próximo: entre " + day(IT.barber.next) + " e " + day(IT.barber.until) + ", contado a partir de cada pagamento."));
    var every = rh === "months" ? field("n", t("Every … months", "A cada … meses"), number("n", "3")) : rh === "weeks" ? field("n", t("Every … weeks", "A cada … semanas"), number("n", "2")) : "";
    return (every ? '<div class="cd-two">' + every + field("on", t("Next on", "Próximo em"), input("on", f.on, ' type="date"')) + "</div>" : field("on", t("Next on", "Próximo em"), input("on", f.on, ' type="date"'),
      t("Then on the same day every year. A payment a little early or late still counts as this one.", "Depois no mesmo dia todo ano. Um pagamento um pouco antes ou depois ainda conta como este.")));
  }
  function countField(f) {
    if (f.rh === "month" || f.rh === "once") return "";
    var shareText = f.rh === "year" ? t(eur(f.share) + " a month until " + day(f.on) + ", then " + eur(Math.round(f.a / 12)) + " a month", eur(f.share) + " por mês até " + day(f.on) + ", depois " + eur(Math.round(f.a / 12)) + " por mês")
      : t("About " + eur(BARBER_SHARE) + " a month", "Cerca de " + eur(BARBER_SHARE) + " por mês");
    var inText = f.rh === "year" ? t(eur(f.a) + " in " + cap(monthName(periodOf(f.on), true)) + ", nothing the other months", eur(f.a) + " em " + monthName(periodOf(f.on), true) + ", nada nos outros meses")
      : t(eur(f.a) + " in the months it falls in, about 7 a year", eur(f.a) + " nos meses em que cai, cerca de 7 por ano");
    return radios("count", f.spread ? "spread" : "in", [
      ["spread", t("Put a part aside every month", "Reservar uma parte todo mês"), shareText],
      ["in", t("All in the month it falls in", "Tudo no mês em que cai"), inText]], t("How it counts in the month", "Como conta no mês")) +
      '<p class="field__hint">' + t("Decision 1. Default: a part every month when it comes every 3 months or less often; all in its month otherwise.", "Decisão 1. Padrão: uma parte todo mês quando vem a cada 3 meses ou menos vezes; tudo no seu mês nos outros casos.") + "</p>";
  }
  function preview(f) {
    var w = f.without, now = Object.assign({}, w), rows;
    var add = f.rh === "year" ? (f.spread ? f.share : 0) : f.a;
    now = month({ extra: w.extra + add, unplanned: f.rh === "about" ? BASE.unplanned : w.unplanned });
    rows = [[t("Fixed", "Fixos"), change(-w.fixed, -now.fixed)]];
    if (f.rh === "about") rows.push([t("Unplanned so far", "Não planejado até agora"), change(-w.unplanned, -now.unplanned)]);
    rows.push([t("Free now", "Livre agora"), change(w.free, now.free), true]);
    var why = f.rh === "about" ? t("The payment of 16 Dec is now the barber's: it leaves Unplanned for Fixed. Free now doesn't move; next time it is planned.", "O pagamento de 16 dez agora é do barbeiro: sai de Não planejado para Fixos. O Livre agora não muda; da próxima vez já está planejado.")
      : f.rh === "once" ? t("Reserved until it is paid, like rent. Once paid, it leaves the plan; nothing is left for January.", "Reservado até ser pago, como o aluguel. Depois de pago, sai do plano; nada fica para janeiro.")
      : f.spread ? t("December, January, February and March each put " + eur(f.share) + " aside, so March pays the domain with nothing left to find. From April, " + eur(125) + " a month.", "Dezembro, janeiro, fevereiro e março reservam " + eur(f.share) + " cada, então março paga o domínio sem nada a achar. A partir de abril, " + eur(125) + " por mês.")
      : t("Nothing this month: March takes " + eur(f.a) + ".", "Nada neste mês: março leva " + eur(f.a) + ".");
    return '<div class="cd-preview"><p class="overline">' + t("What this changes in December", "O que isto muda em dezembro") + "</p>" + sums(rows) + "<p>" + why + "</p></div>";
  }
  function itemForm(f) {
    var inner = field("name", t("Name", "Nome"), input("name", f.name)) + amountField("amount", t("Amount", "Valor"), typed(f.a)) +
      field("repeat", t("Repeats", "Repete"), select("repeat", REPEATS(), f.rh)) + repeatFields(f) + countField(f) +
      field("cat", t("Its payments · optional", "Os pagamentos · opcional"), select("cat", [["c", f.rh === "about" ? t("Personal care · and " + IT.barber.raw, "Cuidados pessoais · e " + IT.barber.raw) : f.rh === "once" ? t("Health", "Saúde") : t("Subscriptions · and " + IT.domain.raw, "Assinaturas · e " + IT.domain.raw)]], "c"),
        t("Like any plan item: a category, a rule or the payer. Or link the payment by hand.", "Como qualquer item do plano: uma categoria, uma regra ou o recebedor. Ou ligue o pagamento à mão.")) +
      preview(f);
    return '<form class="card cd-form en-form" id="rc-form" onsubmit="return false"><div class="en-head"><div><p class="overline">' + t("Plan · December", "Plano · dezembro") + '</p><h2 id="panel-t">' + f.title + "</h2></div></div>" + inner +
      '<div class="en-acts"><div class="en-acts__row"><a class="btn btn--secondary" href="plan.html">' + t("Cancel", "Cancelar") + '</a><button class="btn" type="submit">' + t("Add to the plan", "Adicionar ao plano") + "</button></div></div></form>";
  }
  function formHTML(start) {
    var f = FORMS[start];
    var where = '<p class="cd-where">' + t("In the app this form opens where entry/ puts its forms: a bottom sheet on the phone, the panel beside the plan on the desktop. Here it sits on the page, beside the decision it depends on. Change “Repeats” to see the other fields.",
      "No app este formulário abre onde entry/ põe os formulários: um painel que sobe no celular, o painel ao lado do plano no desktop. Aqui ele fica na página, ao lado da decisão de que depende. Mude “Repete” para ver os outros campos.") + "</p>";
    var extra = "";
    if (start === "weeks") extra = section(t("Payments like it", "Pagamentos parecidos"), list(IT.barber.paid.slice().reverse().map(function (p, i, arr) {
      var gap = i < arr.length - 1 ? weeks(arr[i + 1][0], p[0]) : null;
      return row(mark("square"), IT.barber.raw, day(p[0], true) + (gap ? " · " + t(gap + " weeks after the one before", gap + " semanas depois da anterior") : ""), money(-p[1]));
    })) + '<p class="mo-detail__foot">' + t("Gaps of 7, 8 and 7 weeks: Rahvo offers 6 to 8. Each payment moves the next window.", "Intervalos de 7, 8 e 7 semanas: o Rahvo propõe 6 a 8. Cada pagamento move a próxima janela.") + "</p>");
    var dec = start === "year" ? decision1Compact() : start === "weeks" ? decision2() : decision3once();
    return '<div class="cd-col">' + where + '<div id="rc-form-wrap">' + itemForm(f) + "</div>" + extra + "</div>" + dec;
  }

  /* ----------------------------------------------- decision 1: how it counts */
  function strip(vals, max) {
    return '<div class="rc-months">' + vals.map(function (v, i) {
      var n = v ? Math.max(1, Math.round(v / max * 8)) : 0, b = "";
      for (var y = 0; y < 8; y++) b += 7 - y < n ? DM.cell("square", 0, y, T.square) : DM.cell("circle", 0, y, "var(--dot)").replace('r=".42"', 'r=".16"');
      return '<div><svg viewBox="0 0 1 8" preserveAspectRatio="xMidYMax meet" aria-hidden="true">' + b + "</svg><b>" + (v ? Math.round(v / 100) : "—") + "</b><span>" + monthName(i) + "</span></div>";
    }).join("") + "</div>";
  }
  function decision1Compact() {
    return alts(1, t("How it counts in the month", "Como conta no mês"), t("The domain is small; the same choice for the car insurance is on the page “How it counts”.", "O domínio é pequeno; a mesma escolha para o seguro do carro está na página “Como conta”."), d1options(true));
  }
  function d1options(short) {
    var ins = IT.insurance, A = [], B = [];
    for (var k = 0; k < 12; k++) { A.push(k === 1 ? ins.a : 0); B.push(ins.a / 12); }
    var a = month({ extra: DEC_OF.all }), b = month({ extra: DEC_OF.spread }), c = month({ extra: DEC_OF.mixed });
    /* January: the insurance is paid, the domain puts its part aside, the
       barber falls in February */
    function janFixed(extra) { return MONTHLY_TOTAL + extra; }
    return [
      { tag: "A", title: t("All in the month it falls in", "Tudo no mês em que cai"), body: (short ? "" : strip(A, ins.a)) +
        sums([[t("Fixed in December", "Fixos em dezembro"), eur(-a.fixed)], [t("Free now, 18 Dec", "Livre agora, 18 dez"), eur(a.free)], [t("Fixed in January", "Fixos em janeiro"), eur(-janFixed(ins.a))]]),
        pros: [t("Simplest: the month shows the money that leaves in it.", "O mais simples: o mês mostra o dinheiro que sai nele."), t("January takes " + whole(ins.a) + " at once; December looks freer than it is.", "Janeiro leva " + whole(ins.a) + " de uma vez; dezembro parece mais livre do que é.")] },
      { tag: "B", title: t("A part every month, for every item", "Uma parte todo mês, para todo item"), body: (short ? "" : strip(B, ins.a)) +
        sums([[t("Fixed in December", "Fixos em dezembro"), eur(-b.fixed)], [t("Free now, 18 Dec", "Livre agora, 18 dez"), eur(b.free)], [t("Fixed in January", "Fixos em janeiro"), eur(-janFixed(ins.share + IT.domain.share + BARBER_SHARE))]]),
        pros: [t("No surprise: every month carries its share, " + eur(ins.share) + " for the insurance.", "Sem susto: cada mês leva a sua parte, " + eur(ins.share) + " do seguro."), t("Even the barber becomes " + eur(BARBER_SHARE) + " a month: a part put aside for something paid every few weeks is noise.", "Até o barbeiro vira " + eur(BARBER_SHARE) + " por mês: reservar uma parte do que se paga a cada poucas semanas é ruído.")] },
      { tag: "C", rec: true, title: t("Chosen per item; by default, a part every month when it comes every 3 months or less often", "Escolhido por item; por padrão, uma parte todo mês quando vem a cada 3 meses ou menos vezes"), body: (short ? "" : strip(B, ins.a)) +
        sums([[t("Fixed in December", "Fixos em dezembro"), eur(-c.fixed)], [t("Free now, 18 Dec", "Livre agora, 18 dez"), eur(c.free)], [t("Fixed in January", "Fixos em janeiro"), eur(-janFixed(ins.share + IT.domain.share))]]),
        pros: [t("The insurance and the domain are spread; the barber and the dentist count when they happen.", "O seguro e o domínio são espalhados; o barbeiro e o dentista contam quando acontecem."), t("One field in the form, already set; most people never touch it.", "Um campo no formulário, já preenchido; a maioria nunca mexe."), t("Two behaviours to explain: the item's row always says which.", "Dois comportamentos para explicar: a linha do item sempre diz qual.")] }];
  }
  function countHTML() {
    var ins = IT.insurance;
    var rules = '<section class="card rc-rules"><p class="overline">' + t("A part every month: the rules", "Uma parte todo mês: as regras") + "</p><ol>" +
      "<li>" + t("Each month puts aside <b>what is still missing ÷ the months left</b> up to the one it falls in, that one included. Added late, an item catches up; when the price changes, the parts change.", "Cada mês reserva <b>o que ainda falta ÷ os meses que restam</b> até aquele em que cai, ele incluído. Adicionado tarde, o item recupera; quando o preço muda, as partes mudam.") + "</li>" +
      "<li>" + t("The part counts on the item's line (Fixed) and is <b>not given back at close</b>: it is committed, like rent. Nothing moves in the bank; it is a figure, not an account.", "A parte conta na linha do item (Fixos) e <b>não volta no fechamento</b>: está comprometida, como o aluguel. Nada se move no banco; é um número, não uma conta.") + "</li>" +
      "<li>" + t("When it is paid, what was put aside in earlier months covers it and counts nowhere again. Paid more: the rest is overrun. Paid less: what is left over comes back to Free now that month.", "Quando é pago, o que foi reservado nos meses anteriores cobre o pagamento e não conta de novo. Pagou mais: o resto é excesso. Pagou menos: a sobra volta ao Livre agora naquele mês.") + "</li>" +
      "<li>" + t("Ending the item, or skipping that time, gives back what was put aside, that month.", "Encerrar o item, ou pular aquela vez, devolve o que foi reservado, naquele mês.") + "</li></ol>" +
      '<p class="mo-detail__foot">' + t("Car insurance: " + whole(ins.a) + ", paid 12 Jan 2026. February to December put aside " + eur(ins.put + ins.share) + "; January puts aside the last " + eur(ins.share) + " and pays " + whole(ins.a) + ": its Fixed line has " + eur(ins.share) + " of it.",
        "Seguro do carro: " + whole(ins.a) + ", pago em 12 jan 2026. De fevereiro a dezembro foram reservados " + eur(ins.put + ins.share) + "; janeiro reserva os últimos " + eur(ins.share) + " e paga " + whole(ins.a) + ": a linha de Fixos dele tem " + eur(ins.share) + ".") + "</p></section>";
    return '<div class="cd-col"><p class="cd-where">' + t("The central choice. The car insurance, " + whole(ins.a) + " every year on 12 Jan, seen over the next twelve months, and December and January as they would read with the four items that don't come every month.", "A escolha central. O seguro do carro, " + whole(ins.a) + " todo ano em 12 jan, visto nos próximos doze meses, e dezembro e janeiro como ficariam com os quatro itens que não são todo mês.") + "</p></div>" +
      alts(1, t("How it counts in the month: only when it falls, or a part every month", "Como conta no mês: só quando cai, ou uma parte todo mês"), "", d1options(false)) + '<div class="cd-col">' + rules + "</div>";
  }

  /* -------------------------------------------------- decision 2: intervals */
  function decision2() {
    return alts(2, t("Which rhythms", "Quais ritmos"), t("What “Repeats” offers. Every month stays the default, as today.", "O que “Repete” oferece. Todo mês continua o padrão, como hoje."), [
      { tag: "A", rec: true, title: t("Months, weeks, about every few weeks, and once", "Meses, semanas, mais ou menos a cada tantas semanas, e uma vez"), body: '<ul class="rc-opts">' + REPEATS().map(function (r) { return "<li>" + r[1] + "</li>"; }).join("") + "</ul>",
        pros: [t("Every example of the issue fits: domain, barber, the one-off.", "Todo exemplo da issue cabe: domínio, barbeiro, o gasto único."), t("Months follow the calendar (the domain renews on its date); weeks follow you (from the last payment).", "Meses seguem o calendário (o domínio renova na data dele); semanas seguem você (a partir do último pagamento).")] },
      { tag: "B", title: t("Months and once only", "Só meses e uma vez"), body: '<ul class="rc-opts"><li>' + t("Every month", "Todo mês") + "</li><li>" + t("Every year", "Todo ano") + "</li><li>" + t("Every few months", "A cada tantos meses") + "</li><li>" + t("Just once", "Uma vez só") + "</li></ul>",
        pros: [t("Less to build and to explain.", "Menos para construir e explicar."), t("The barber becomes “every 2 months”: some months it is flagged late, others it comes twice.", "O barbeiro vira “a cada 2 meses”: em alguns meses fica atrasado, em outros vem duas vezes.")] },
      { tag: "C", title: t("A, and Rahvo learns the range", "A, e o Rahvo aprende o intervalo"), body: "<p>" + t("No “6 to 8” to type: “about every few weeks” takes its range from the gaps between payments (the shortest and longest of the last 4).", "Sem “6 a 8” para digitar: “mais ou menos a cada tantas semanas” tira o intervalo das distâncias entre pagamentos (a menor e a maior das últimas 4).") + "</p>",
        pros: [t("Nothing to guess.", "Nada para adivinhar."), t("Needs 3 payments first; until then it asks anyway. Proposed here as the suggestion of decision 4 instead.", "Precisa de 3 pagamentos antes; até lá pergunta do mesmo jeito. Proposto aqui como a sugestão da decisão 4.")] }]);
  }

  /* ---------------------------------------------- decision 3: the next date */
  function tl(points) {
    return '<ol class="rc-tl">' + points.map(function (p) {
      return '<li class="rc-tl--' + p[0] + '"><span class="rc-tl__m" aria-hidden="true">' + mark(p[0] === "due" ? "ring" : p[0] === "paid" ? "square" : p[0] === "next" ? "ring" : p[0] === "late" ? "diamond" : "half", p[0] === "late" ? T.diamond : T.square) + "</span><b>" + p[1] + "</b><span>" + p[2] + "</span></li>";
    }).join("") + "</ol>";
  }
  function decision3once() {
    return alts(3, t("Not paid on its date", "Não pago na data"), t("The dentist, 21 Dec, once. What happens when December closes and it hasn't been paid.", "O dentista, 21 dez, uma vez. O que acontece quando dezembro fecha e ele não foi pago."), [
      { tag: "A", rec: true, title: t("It stays expected, in January", "Continua esperado, em janeiro"), body: list([row(mark("diamond", T.diamond), IT.dentist.name, t("Once · planned 21 Dec · not paid yet · reserved in January", "Uma vez · planejado 21 dez · ainda não pago · reservado em janeiro"), money(IT.dentist.a))]),
        pros: [t("A bill not yet paid is still owed: January keeps it reserved and flags it until you link the payment, move the date or say it won't happen.", "Uma conta ainda não paga continua devida: janeiro a mantém reservada e sinaliza até você ligar o pagamento, mudar a data ou dizer que não vai acontecer."), t("The same for any occurrence of an item that doesn't come every month.", "O mesmo para qualquer ocorrência de um item que não é todo mês.")] },
      { tag: "B", title: t("It counts 0 and ends, like a monthly item", "Conta 0 e acaba, como um item mensal"), body: list([row(mark("ring", T.square), IT.dentist.name, t("Once · 21 Dec · never paid · flagged at close", "Uma vez · 21 dez · nunca pago · sinalizado no fechamento"), '<span class="amount">' + eur(0) + "</span>")]),
        pros: [t("Same rule as the fixed items of today.", "A mesma regra dos fixos de hoje."), t("Paid on 3 Jan, it lands in January as Unplanned: the plan forgot it.", "Pago em 3 jan, cai em janeiro como Não planejado: o plano esqueceu.")] }]);
  }
  function nextHTML() {
    var dom = '<section class="card rc-case"><p class="overline">' + t("Every year · counted on the calendar", "Todo ano · contado no calendário") + "</p><h2>" + esc(IT.domain.name) + "</h2>" +
      tl([["due", day("2026-03-14", "year"), t("Due", "Vence")], ["paid", day("2026-04-02", "year"), t("Paid, 19 days late: it is March's, the nearest one", "Pago, 19 dias atrasado: é o de março, o mais próximo")], ["next", day("2027-03-14", "year"), t("Next: still the 14th of March", "Próximo: continua 14 de março")]]) +
      '<p class="mo-detail__foot">' + t("A payment belongs to the occurrence nearest to it, up to half the interval away: paid early or late, it fills that one, and the next stays on its date.", "Um pagamento pertence à ocorrência mais próxima, até metade do intervalo de distância: pago antes ou depois, preenche aquela, e a próxima fica na sua data.") + "</p></section>";
    var bar = '<section class="card rc-case"><p class="overline">' + t("About every 6–8 weeks · counted from each payment", "Mais ou menos a cada 6–8 semanas · contado a partir de cada pagamento") + "</p><h2>" + esc(IT.barber.name) + "</h2>" +
      tl([["paid", day("2026-10-30"), t("Paid", "Pago")], ["paid", day("2026-12-16"), t("Paid, 7 weeks later", "Pago, 7 semanas depois")], ["window", day(IT.barber.next) + " – " + day(IT.barber.until), t("Next: in February; January plans nothing for it", "Próximo: em fevereiro; janeiro não planeja nada para ele")]]) +
      '<p class="mo-detail__foot">' + t("A window that spans two months is planned in the first. If it hasn't come when that month closes, it moves into the next, not flagged: it isn't late until the window ends.", "Uma janela que pega dois meses é planejada no primeiro. Se não veio quando esse mês fecha, passa para o seguinte, sem sinal: não está atrasado até a janela acabar.") + "</p>" +
      banner("warn", "diamond", t("17 Feb · Barber: 9 weeks since the last time.", "17 fev · Barbeiro: 9 semanas desde a última vez."), t("Usually every 6–8. Still planned in February.", "Normalmente a cada 6–8. Continua planejado em fevereiro."), act(t("Link a payment", "Ligar um pagamento")) + act(t("Not this time", "Não desta vez")) + act(t("Change the rhythm", "Mudar o ritmo"), "item-weeks.html")) + "</section>";
    var once = '<section class="card rc-case"><p class="overline">' + t("Just once", "Uma vez só") + "</p><h2>" + esc(IT.dentist.name) + "</h2>" +
      tl([["due", day("2026-12-21"), t("Planned", "Planejado")], ["late", day("2026-12-24"), t("Not paid three days later: flagged", "Não pago três dias depois: sinalizado")]]) +
      banner("warn", "diamond", t("Dentist, planned on 21 Dec, isn't paid yet.", "Dentista, planejado em 21 dez, ainda não foi pago."), t("Still reserved: " + eur(IT.dentist.a) + ".", "Continua reservado: " + eur(IT.dentist.a) + "."), act(t("Link the payment", "Ligar o pagamento")) + act(t("Move the date", "Mudar a data"), "item-once.html") + act(t("It won't happen", "Não vai acontecer"))) + "</section>";
    return '<div class="cd-col"><p class="cd-where">' + t("Where the next date comes from, and what happens when a payment comes early, late or not at all. Three items, three rhythms.", "De onde vem a próxima data, e o que acontece quando um pagamento vem antes, depois ou não vem. Três itens, três ritmos.") + "</p>" + dom + bar + once + "</div>" +
      alts(3, t("The next date of an item counted in months", "A próxima data de um item contado em meses"), t("Items counted in weeks always count from the last payment (the barber). The question is the domain, paid 19 days late.", "Itens contados em semanas sempre contam a partir do último pagamento (o barbeiro). A questão é o domínio, pago 19 dias atrasado."), [
        { tag: "A", rec: true, title: t("On the calendar: next 14 Mar 2027", "No calendário: próximo 14 mar 2027"), body: tl([["paid", day("2026-04-02", "year"), t("Paid late", "Pago atrasado")], ["next", day("2027-03-14", "year"), t("Next", "Próximo")]]),
          pros: [t("A renewal, a tax, an insurance keep their date whatever day the bank books them.", "Uma renovação, um imposto, um seguro mantêm a data qualquer que seja o dia em que o banco lança."), t("A date you move by hand moves the ones after it.", "Uma data que você muda à mão move as seguintes.")] },
        { tag: "B", title: t("From the last payment: next 2 Apr 2027", "A partir do último pagamento: próximo 2 abr 2027"), body: tl([["paid", day("2026-04-02", "year"), t("Paid late", "Pago atrasado")], ["next", day("2027-04-02", "year"), t("Next", "Próximo")]]),
          pros: [t("One rule for every rhythm.", "Uma regra para todo ritmo."), t("Each late payment pushes the next: after a few years the domain is planned in May and flagged late every year.", "Cada pagamento atrasado empurra o próximo: depois de alguns anos o domínio é planejado em maio e sinalizado atrasado todo ano.")] }]) +
      decision3once();
  }

  /* ---------------------------------------------- decision 4: suggestions */
  function suggestHTML() {
    var b = IT.barber;
    var card = '<section class="card cd-review"><p class="overline">' + t("Looks like it repeats", "Parece que se repete") + "</p><h2>" + b.raw + "</h2>" +
      list(b.paid.slice().reverse().map(function (p, i, arr) { var gap = i < arr.length - 1 ? weeks(arr[i + 1][0], p[0]) : null; return row(mark("quarter"), day(p[0], "year"), (gap ? t(gap + " weeks after the one before · ", gap + " semanas depois da anterior · ") : "") + t("Unplanned", "Não planejado"), money(-p[1])); })) +
      '<p class="small muted">' + t("4 payments, " + eur(2000) + " to " + eur(2200) + ", every 7 to 8 weeks. Add it to the plan as <b>about every 6–8 weeks, " + eur(2200) + "</b>? The next one would be planned between " + day(b.next) + " and " + day(b.until) + ".",
        "4 pagamentos, de " + eur(2000) + " a " + eur(2200) + ", a cada 7 a 8 semanas. Adicionar ao plano como <b>mais ou menos a cada 6–8 semanas, " + eur(2200) + "</b>? O próximo seria planejado entre " + day(b.next) + " e " + day(b.until) + ".") + "</p>" +
      '<div class="cd-acts"><a class="btn" href="item-weeks.html">' + t("Add to the plan…", "Adicionar ao plano…") + '</a><button type="button" class="btn btn--secondary">' + t("Not a plan item", "Não é item do plano") + "</button></div></section>";
    var dom = '<section class="card cd-review"><p class="overline">' + t("Looks like it repeats", "Parece que se repete") + "</p><h2>" + IT.domain.raw + "</h2>" +
      list([row(mark("quarter"), day("2026-04-02", "year"), t("Unplanned", "Não planejado"), money(-1500)), row(mark("quarter"), day("2025-03-14", "year"), t("Unplanned · 54 weeks before", "Não planejado · 54 semanas antes"), money(-1400))]) +
      '<p class="small muted">' + t("Twice, a year apart. Add it as <b>every year, " + eur(1500) + ", next 14 Mar</b>?", "Duas vezes, com um ano de distância. Adicionar como <b>todo ano, " + eur(1500) + ", próximo 14 mar</b>?") + "</p>" +
      '<div class="cd-acts"><a class="btn" href="item-year.html">' + t("Add to the plan…", "Adicionar ao plano…") + '</a><button type="button" class="btn btn--secondary">' + t("Not a plan item", "Não é item do plano") + "</button></div></section>";
    return '<div class="cd-col"><p class="cd-where">' + t("In Review, with the other questions Rahvo can't answer alone. “Add to the plan…” opens the form already filled in; nothing is added without you.", "Na Revisão, com as outras perguntas que o Rahvo não responde sozinho. “Adicionar ao plano…” abre o formulário já preenchido; nada é adicionado sem você.") + "</p>" + card + dom + "</div>" +
      alts(4, t("Suggest these items from what was already paid?", "Sugerir estes itens a partir do que já foi pago?"), t("Same payer (or the same description, as for the salary), similar amounts (±25%), regular gaps (the longest at most 1.5 × the shortest), and linked to no plan item.", "Mesmo recebedor (ou a mesma descrição, como no salário), valores parecidos (±25%), intervalos regulares (o maior no máximo 1,5 × o menor), e ligado a nenhum item do plano."), [
        { tag: "A", rec: true, title: t("Yes, in Review, built after the items themselves", "Sim, na Revisão, construído depois dos itens"), body: "<p>" + t("3 payments for a rhythm in weeks, 2 a year apart for a yearly one. Answered once: “Not a plan item” is remembered for that payer.", "3 pagamentos para um ritmo em semanas, 2 com um ano de distância para um anual. Respondido uma vez: “Não é item do plano” fica guardado para aquele recebedor.") + "</p>",
          pros: [t("The barber is in the plan before it surprises anyone.", "O barbeiro entra no plano antes de surpreender alguém."), t("A separate issue: the items work without it.", "Uma issue separada: os itens funcionam sem isso."), t("A bank keeps 90 days to 2 years: a yearly item is often seen only once. Those stay by hand.", "Um banco guarda de 90 dias a 2 anos: um item anual muitas vezes aparece uma vez só. Esses ficam à mão.")] },
        { tag: "B", title: t("Only when you link a payment by hand", "Só quando você liga um pagamento à mão"), body: "<p>" + t("Linking the third barber payment to Unplanned asks “Every 6–8 weeks? Add it to the plan”.", "Ao ligar o terceiro pagamento do barbeiro, pergunta “A cada 6–8 semanas? Adicionar ao plano”.") + "</p>",
          pros: [t("No list of guesses.", "Nenhuma lista de palpites."), t("Only for what you already look at.", "Só para o que você já olha.")] },
        { tag: "C", title: t("No suggestions", "Sem sugestões"), body: "<p>" + t("By hand only, as the plan is today.", "Só à mão, como o plano é hoje.") + "</p>", pros: [t("Nothing to build.", "Nada a construir."), t("Whoever doesn't know the feature never finds it.", "Quem não conhece o recurso nunca o encontra.")] }]);
  }

  /* ---------------------------------------------- decision 5: month, analytics */
  function czRow(op, label, meta, val, cls) {
    return '<li><div class="cz__row' + (cls ? " " + cls : "") + '"><span class="cz__op" aria-hidden="true">' + op + '</span><span class="cz__body"><span class="cz__label">' + label + '</span><span class="cz__meta">' + meta + "</span></span>" +
      '<span class="cz__val amount' + (val < 0 && /total|sub/.test(cls || "") ? " amount--bad" : "") + (op === "+" && val > 0 ? " amount--in" : "") + '">' + (op === "+" && val > 0 ? plus(val) : eur(val)) + "</span></div></li>";
  }
  function cascade(m, comingRow) {
    return '<ol class="cz cz--static card card--flush">' +
      czRow("+", t("Income received", "Receita recebida"), t("Salary + 1 other", "Salário + 1 outra"), m.income) +
      czRow("+", t("Carried from November", "Trazido de novembro"), t("All of its result", "Todo o resultado"), m.carried) +
      czRow("−", t("Fixed", "Fixos"), t("7 of 9 done · 2 parts put aside", "7 de 9 feitos · 2 partes reservadas"), -m.fixed) +
      czRow("−", t("Saving", "Poupança"), t("1 of 2 done", "1 de 2 feitos"), -m.saving) +
      czRow("−", t("Variable", "Variáveis"), t("4 envelopes", "4 envelopes"), -m.variable) +
      czRow("=", t("Free to spend", "Livre para gastar"), t("What the plan leaves", "O que o plano deixa"), m.fts, "cz__row--sub") +
      czRow("−", t("Unplanned so far", "Não planejado até agora"), t("2 expenses with no plan item", "2 gastos sem item do plano"), -m.unplanned) +
      czRow("−", t("Overrun", "Excesso"), t("Eating out over", "Comer fora acima"), -m.overrun) +
      czRow("=", t("Free now", "Livre agora"), m.days + t(" days to salary", " dias até o salário"), m.free, "cz__row--total") +
      (comingRow || "") + "</ol>";
  }
  function monthHTML() {
    var m = month(), ins = IT.insurance;
    var hero = '<section class="card hero mo-hero"><div class="mo-hero__btn"><span class="overline">' + t("Free now", "Livre agora") + '</span><span class="mo-hero__fig">' + figure(m.free, 44) + "</span></div>" +
      '<ul class="mo-hero__facts"><li><b>' + m.days + t(" days", " dias") + "</b>" + t("to salary · 27 Dec", "até o salário · 27 dez") + "</li><li><b>" + eur(Math.round(m.free / m.days)) + "</b>" + t("a day", "por dia") + "</li></ul></section>";
    var sig = banner("", "half", t("Coming up in January: " + ins.name + ", " + whole(ins.a) + " on 12 Jan.", "Vem aí em janeiro: " + ins.name + ", " + whole(ins.a) + " em 12 jan."),
      t(eur(ins.put + ins.share) + " is already put aside; January puts aside the last " + eur(ins.share) + ".", eur(ins.put + ins.share) + " já estão reservados; janeiro reserva os últimos " + eur(ins.share) + "."), act(t("See the plan", "Ver o plano"), "plan.html"));
    var detail = section(t("Fixed · what is behind it", "Fixos · o que tem por trás"), list([
      row(mark("square"), t("Rent and 5 more", "Aluguel e mais 5"), t("Every month · paid", "Todo mês · pagos"), money(MONTHLY.rent + MONTHLY.paid5)),
      row(mark("ring", T.square), t("Home insurance", "Seguro da casa"), t("Every month · due 22 Dec · to come", "Todo mês · vence 22 dez · a vir"), money(MONTHLY.home)),
      sub(t("Not every month", "Não é todo mês")),
      row(mark("square"), esc(IT.barber.name), rhythm(IT.barber) + " · " + t("paid ", "pago em ") + day(IT.barber.last) + " · " + t("next in February", "próximo em fevereiro"), money(IT.barber.a), "next.html"),
      row(mark("ring", T.square), esc(IT.dentist.name), rhythm(IT.dentist) + " · " + day(IT.dentist.next, true) + " · " + t("to come", "a vir"), money(IT.dentist.a), "item-once.html"),
      row(mark("half", T.square), esc(ins.name), t("A part put aside · " + eur(ins.put + ins.share) + " of " + eur(ins.a) + " · due 12 Jan", "Parte reservada · " + eur(ins.put + ins.share) + " de " + eur(ins.a) + " · vence 12 jan") + "</span>" + putCells(ins) + "<span>", money(ins.share), "count.html"),
      row(mark("half", T.square), esc(IT.domain.name), t("A part put aside · " + eur(IT.domain.put + IT.domain.share) + " of " + eur(IT.domain.a) + " · due 14 Mar", "Parte reservada · " + eur(IT.domain.put + IT.domain.share) + " de " + eur(IT.domain.a) + " · vence 14 mar"), money(IT.domain.share), "item-year.html")
    ]) + '<p class="mo-detail__foot">' + t("Coming up next month: " + ins.name + " " + whole(ins.a) + ", almost all put aside. The barber comes back in February.", "Vem aí no mês que vem: " + ins.name + " " + whole(ins.a) + ", quase todo reservado. O barbeiro volta em fevereiro.") + "</p>");
    var a = month({ extra: DEC_OF.all });
    return '<div class="cd-col">' + hero + '<div class="mo-signals">' + sig + "</div>" + cascade(m) + '<p class="cz__key">' + t("Recommended C of decision 1: the dentist and the barber count in their month; the insurance and the domain a part every month.", "C recomendada da decisão 1: o dentista e o barbeiro contam no seu mês; o seguro e o domínio uma parte todo mês.") + "</p>" + detail + "</div>" +
      alts(5, t("“Coming up” in the month", "“Vem aí” no mês"), t("What says, in December, that January holds " + whole(ins.a) + ".", "O que diz, em dezembro, que janeiro tem " + whole(ins.a) + "."), [
        { tag: "A", rec: true, title: t("A signal in the last 10 days, and a line in Fixed's detail", "Um sinal nos últimos 10 dias, e uma linha no detalhe de Fixos"), body: sig,
          pros: [t("Only for what falls next month and is at least " + whole(5000) + "; said once, closed with a tap.", "Só para o que cai no mês que vem e é de pelo menos " + whole(5000) + "; dito uma vez, fechado com um toque."), t("The cascade gets no new line.", "A cascata não ganha linha nova.")] },
        { tag: "B", title: t("A line under the cascade, not subtracted", "Uma linha sob a cascata, sem subtrair"), body: "<p>" + t("Drawn with A of decision 1, where it matters most: nothing put aside.", "Desenhado com A da decisão 1, onde mais importa: nada reservado.") + "</p>" + cascade(a, czRow("·", t("Coming up in January", "Vem aí em janeiro"), t("not counted in December", "não conta em dezembro"), -ins.a, "cz__row--none")).replace("cz--static card card--flush", "cz--static card card--flush rc-mini"),
          pros: [t("Always in view.", "Sempre à vista."), t("A figure in the cascade that doesn't add up with the others: the month stops explaining itself.", "Um número na cascata que não soma com os outros: o mês deixa de se explicar.")] },
        { tag: "C", title: t("Nowhere in the month", "Em lugar nenhum no mês"), body: "<p>" + t("Only the plan's “Next twelve months” and Analytics.", "Só os “Próximos doze meses” do plano e as Análises.") + "</p>",
          pros: [t("A calm month screen.", "Uma tela do mês calma."), t("With A of decision 1, January's " + whole(ins.a) + " comes as a surprise.", "Com A da decisão 1, os " + whole(ins.a) + " de janeiro chegam de surpresa.")] }]);
  }
  function analyticsHTML() {
    var items = [IT.insurance, IT.domain, IT.barber, IT.dentist], by = {};
    items.forEach(function (it) { var f = falls(it); Object.keys(f).forEach(function (k) { if (+k >= 1) (by[k] = by[k] || []).push([it, f[k]]); }); });
    var rows = [];
    Object.keys(by).map(Number).sort(function (a, b) { return a - b; }).slice(0, 4).forEach(function (k) {
      rows.push(sub(cap(monthName(k, true))));
      by[k].forEach(function (x) {
        var it = x[0], meta = x[1] === "around" ? t("around then · ", "por volta disso · ") + rhythm(it).toLowerCase() : rhythm(it) + " · " + day(it.next) + (it.spread ? t(" · " + eur(it.put + it.share) + " put aside", " · " + eur(it.put + it.share) + " reservados") : "");
        rows.push(row(mark(x[1] === "around" ? "half" : "square"), esc(it.name), meta, money(it.a)));
      });
    });
    var coming = section(t("Coming up", "Vem aí"), list(rows) + '<p class="mo-detail__foot">' + t("The next four months with something that doesn't come every month. The plan has all twelve.", "Os próximos quatro meses com algo que não é todo mês. O plano tem os doze.") + "</p>", '<a class="mo-act" href="plan.html">' + t("Plan", "Plano") + "</a>");
    var ins = IT.insurance;
    var A = [], B = [];
    for (var k = 1; k < 7; k++) {
      var extra = 0; items.forEach(function (it) { var f = falls(it)[k]; if (f) extra += it.a; });
      A.push(extra);
      B.push(ins.share + IT.domain.share + BARBER_SHARE);
    }
    function proj(vals) {
      var max = Math.max.apply(null, A);
      return '<div class="rc-months rc-months--6">' + vals.map(function (v, i) {
        var n = v ? Math.max(1, Math.round(v / max * 8)) : 0, b = "";
        for (var y = 0; y < 8; y++) b += 7 - y < n ? DM.cell("square", 0, y, T.square) : DM.cell("circle", 0, y, "var(--dot)").replace('r=".42"', 'r=".16"');
        return '<div><svg viewBox="0 0 1 8" preserveAspectRatio="xMidYMax meet" aria-hidden="true">' + b + "</svg><b>" + (v ? whole(Math.round(v / 100) * 100).replace(/\s/g, "") : "—") + "</b><span>" + monthName(i + 1) + "</span></div>";
      }).join("") + "</div>";
    }
    return '<div class="cd-col"><p class="cd-where">' + t("Analytics, below the year. Spec 06's decision 13 said a yearly bill is not projected unless it is a plan item; now it can be one.", "Análises, abaixo do ano. A decisão 13 do spec 06 dizia que uma conta anual não é projetada se não for item do plano; agora pode ser.") + "</p>" + coming + "</div>" +
      alts(5, t("Where the year projection puts them", "Onde a projeção do ano os coloca"), t("What the four items add to the projected spending, January to June. The rest of the projection (the plan of every month and the usual unplanned) is the same in both.", "O que os quatro itens somam aos gastos projetados, de janeiro a junho. O resto da projeção (o plano de todo mês e o não planejado de costume) é igual nas duas."), [
        { tag: "A", rec: true, title: t("In the month each falls in", "No mês em que cada um cai"), body: proj(A),
          pros: [t("Analytics counts money that left; the projection says when it will.", "Análises conta o dinheiro que saiu; a projeção diz quando vai sair."), t("The same whichever way decision 1 goes: a part put aside is not spent.", "O mesmo qualquer que seja a decisão 1: uma parte reservada não é gasto.")] },
        { tag: "B", title: t("As a share every month", "Como uma parte todo mês"), body: proj(B),
          pros: [t("A smooth line.", "Uma linha lisa."), t("January's projection misses " + whole(ins.a - ins.share) + " that will leave in January.", "A projeção de janeiro perde " + whole(ins.a - ins.share) + " que vão sair em janeiro.")] }]);
  }

  /* ---------------------------------------------------- the page around */
  var NOTES = {
    plan: [t("The plan stays by type: Fixed, Saving, Variable. Items that don't come every month sit under their type, below “Not every month”.", "O plano continua por tipo: Fixos, Poupança, Variáveis. Os itens que não são todo mês ficam no seu tipo, abaixo de “Não é todo mês”."),
      t("Each row says its rhythm and its next date. A part put aside shows as twelve cells, ■ put aside, ○ still to put aside.", "Cada linha diz o seu ritmo e a próxima data. Uma parte reservada aparece como doze células, ■ reservado, ○ ainda a reservar."),
      t("“Next twelve months”: one row per item, one column per month. The bottom row is what falls in each month.", "“Próximos doze meses”: uma linha por item, uma coluna por mês. A última linha é o que cai em cada mês.")],
    form: [t("The plan item form of entry/, with one more field, “Repeats”, under the amount. Every month stays the default: the plan of today doesn't change.", "O formulário de item do plano de entry/, com um campo a mais, “Repete”, sob o valor. Todo mês continua o padrão: o plano de hoje não muda."),
      t("The fields under it follow the choice. “What this changes” works December out again before saving, as for every plan change.", "Os campos abaixo seguem a escolha. “O que isto muda” recalcula dezembro antes de salvar, como em toda mudança do plano.")],
    count: [t("Decision 1, the one the others depend on.", "A decisão 1, aquela de que as outras dependem.")],
    next: [t("Months follow the calendar, weeks follow the last payment, once is a date. A payment fills the occurrence nearest to it.", "Meses seguem o calendário, semanas seguem o último pagamento, uma vez é uma data. Um pagamento preenche a ocorrência mais próxima dele.")],
    review: [t("Suggestions go to Review like the other questions. “Add to the plan…” opens the form filled in.", "Sugestões vão para a Revisão como as outras perguntas. “Adicionar ao plano…” abre o formulário preenchido.")],
    month: [t("The month gets no new line. Fixed holds what falls this month and the parts put aside; its detail separates the two.", "O mês não ganha linha nova. Fixos tem o que cai neste mês e as partes reservadas; o detalhe separa as duas coisas."),
      t("◗ marks a part put aside, ■ an item paid, ○ one to come.", "◗ marca uma parte reservada, ■ um item pago, ○ um a vir.")],
    analytics: [t("A list of what is coming, and the year projection with each payment in its month.", "Uma lista do que vem aí, e a projeção do ano com cada pagamento no seu mês.")]
  };
  var TITLES = {
    plan: [t("Plan", "Plano"), t("December · 27 Nov – 26 Dec · day 22 of 30", "Dezembro · 27 nov – 26 dez · dia 22 de 30")],
    form: [t("Plan", "Plano"), t("December · 27 Nov – 26 Dec", "Dezembro · 27 nov – 26 dez")],
    count: [t("How it counts", "Como conta"), t("A part every month, or all in its month", "Uma parte todo mês, ou tudo no seu mês")],
    next: [t("Next date", "Próxima data"), t("Early, late, or not at all", "Antes, depois, ou nunca")],
    review: [t("Review", "Revisão"), t("What Rahvo couldn't decide alone", "O que o Rahvo não conseguiu decidir sozinho")],
    month: [t("December", "Dezembro"), t("27 Nov – 26 Dec · day 22 of 30", "27 nov – 26 dez · dia 22 de 30")],
    analytics: [t("Analytics", "Análises"), t("December 2026", "Dezembro 2026")]
  };
  function frame(view, start) {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "month.html", transactions: "../entry/transactions.html", review: "suggest.html", accounts: "../entry/accounts.html", settings: "../shell/settings.html" };
    var tt = TITLES[view], word = tt[0], title = document.querySelector(".topbar__title");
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
    var back = { form: "plan.html", plan: "month.html", count: "plan.html", next: "plan.html" }[view];
    if (back) title.insertAdjacentHTML("beforebegin", '<a class="icon-btn cd-back" href="' + back + '" aria-label="' + t("Back", "Voltar") + '">' + window.rahvoIcon("back") + "</a>");
    document.querySelector(".mo-sub").textContent = tt[1];
    document.querySelector(".dn ul").innerHTML = NOTES[view].map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button";
    b.textContent = t("EN → PT", "PT → EN");
    b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", switchLang);
    document.querySelector(".mock").appendChild(b);
  }

  function render(view, start) {
    if (view === "plan") return planHTML();
    if (view === "form") return formHTML(start);
    if (view === "count") return countHTML();
    if (view === "next") return nextHTML();
    if (view === "review") return suggestHTML();
    if (view === "month") return monthHTML();
    if (view === "analytics") return analyticsHTML();
    return "";
  }

  /* The form follows "Repeats": the fields under it change with the choice. */
  function wireForm(start) {
    var wrap = document.getElementById("rc-form-wrap");
    if (!wrap) return;
    wrap.addEventListener("change", function (e) {
      var f = Object.assign({}, FORMS[start]);
      if (e.target.id === "repeat") {
        f.rh = e.target.value;
        if (f.rh !== FORMS[start].rh) { f.spread = f.rh === "year" || f.rh === "months"; if (f.rh === "once") f.on = "2026-12-21"; }
      } else if (e.target.name === "count") {
        f.rh = wrap.querySelector("#repeat").value;
        f.spread = e.target.value === "spread";
      } else return;
      if (f.rh !== "year" && f.rh !== "about" && f.rh !== "once") {
        /* Months, weeks and every month: the preview would need figures this
           mockup doesn't work out; it says so instead. */
        wrap.innerHTML = itemForm(f).replace(/<div class="cd-preview">[\s\S]*?<\/div>(?=<div class="en-acts">)/, '<div class="cd-preview"><p class="overline">' + t("What this changes in December", "O que isto muda em dezembro") + "</p><p>" + t("Worked out as for the other rhythms; this mockup draws only every year, about every few weeks and once.", "Calculado como nos outros ritmos; este mockup desenha só todo ano, mais ou menos a cada tantas semanas e uma vez.") + "</p></div>");
      } else {
        if (f.rh !== FORMS[start].rh) { var base = f.rh === "year" ? FORMS.year : f.rh === "about" ? FORMS.weeks : FORMS.once; f = Object.assign({}, base, { name: FORMS[start].name, a: FORMS[start].a, title: FORMS[start].title, spread: e.target.name === "count" ? f.spread : base.spread }); }
        wrap.innerHTML = itemForm(f);
      }
    });
  }

  window.rahvoRecurring = { t: t, lang: lang, switchLang: switchLang };
  document.addEventListener("DOMContentLoaded", function () {
    var view = document.body.dataset.view, start = document.body.dataset.start;
    if (!view) return;
    frame(view, start);
    document.getElementById("cd-main").innerHTML = render(view, start);
    if (view === "form") wireForm(start);
    /* Links keep the language */
    document.addEventListener("click", function (e) {
      var a = e.target.closest('a[href*=".html"]');
      if (a && a.getAttribute("href").indexOf("?") < 0) { var h = a.getAttribute("href").split("#"); a.setAttribute("href", h[0] + "?lang=" + lang + (h[1] ? "#" + h[1] : "")); }
    });
  });
})();
