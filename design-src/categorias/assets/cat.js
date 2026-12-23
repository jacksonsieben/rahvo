/*
 * Rahvo mockups, issue #46: categories (spec 05). The screens and panels.
 * What you change works while the page is open and is gone when it reloads.
 * Not app code. The data is in data.js, on top of ../entry/assets/data.js.
 *
 * <body data-view="…" data-start="…"> picks the screen and the state it opens
 * in; ?alt=a|b|c picks an alternative where spec 05 leaves a decision open.
 */
(function () {
  "use strict";
  var DM = window.rahvoDM, T = DM.tint, E = window.rahvoEntry, K = window.rahvoCat;
  var t = E.t, eur = E.eur, plus = E.plus, typed = E.typed, parse = E.parse, day = E.day, acc = E.acc, compute = E.compute;
  var cat = K.cat, kids = K.kids, markOf = K.markOf, coveredBy = K.coveredBy;
  var TODAY = E.TODAY, YESTERDAY = E.YESTERDAY, TXS = E.txs, ITEMS = E.items, CATS = K.cats, RULES = K.rules;
  var ALT = (new URLSearchParams(location.search).get("alt") || "a").toLowerCase();
  var ids = 0;

  function esc(s) { return String(s == null ? "" : s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function tx(id) { return TXS.filter(function (x) { return x.id === id; })[0]; }
  function item(id) { return ITEMS.filter(function (x) { return x.id === id; })[0]; }
  function rule(id) { return RULES.filter(function (r) { return r.id === id; })[0]; }
  function swap(list, old, next) { return list.map(function (z) { return z === old ? next : z; }); }
  function now() { return compute(TXS, ITEMS); }
  function n(k, one, many) { return k + " " + (k === 1 ? one : many); }
  function txn(k) { return n(k, t("transaction", "transação"), t("transactions", "transações")); }
  function pay(k) { return n(k, t("payment", "pagamento"), t("payments", "pagamentos")); }

  var view, start, main, aside, sheet, ui = { mode: null }, query = "", filter = "all", picked = [], selecting = false, kind = "expense", undo = null, showArchived = false;
  var wide = window.matchMedia("(min-width: 1100px)");
  function beside() { return wide.matches; }
  /* Spec 05, open decision 5, alternative B: a suggestion is never accepted on its own */
  function never() { return view === "transactions" && start === "" && ALT === "b"; }

  /* ------------------------------------------------------------ fragments */
  function mark(shape, size, fill) {
    var s = (size || 16) + "px";
    return '<svg class="dm" viewBox="0 0 1 1" style="height:' + s + ";width:" + s + '" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || T[shape]) + "</svg>";
  }
  var PLUS = DM.icon("plus", { shape: "square", height: "21px" });
  var PEN = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16v4ZM13.5 6.5l4 4"/></svg>';
  function shapeOf(x) {
    var i = item(x.item);
    if (x.flow === "saving") return "vbar";
    if (x.flow === "transfer" || x.flow === "ignored") return "bar";
    if (i) return i.kind === "fixed" ? "square" : "triangle";
    return x.flow === "income" ? "circle" : "quarter";
  }
  function whatFor(x) {
    var i = item(x.item);
    if (x.flow === "ignored") return t("Ignored", "Ignorada");
    if (x.flow === "transfer") return t("Between my accounts", "Entre minhas contas");
    if (x.flow === "saving") return t("Saving", "Poupança");
    if (i) return (i.kind === "variable" ? t("Envelope ", "Envelope ") : "") + i.name;
    return x.flow === "income" ? (x.salary ? t("Main income", "Renda principal") : t("Income", "Receita")) : t("Not in the plan", "Fora do plano");
  }
  function amt(x) { return '<span class="amount' + (x.amount > 0 && x.flow === "income" ? " amount--in" : "") + '">' + plus(x.amount) + "</span>"; }
  function path(c) { return c.parent ? cat(c.parent).name + " › " + c.name : c.name; }
  function chip(c, tag, cls) {
    return '<span class="ca-chip' + (cls || "") + '">' + mark(markOf(c), 10) + "<span>" + esc(c.name) + "</span>" + (tag ? "<i>" + tag + "</i>" : "") + "</span>";
  }
  var NONE = function () { return '<span class="ca-chip ca-chip--none"><span>' + t("Uncategorised", "Sem categoria") + "</span></span>"; };
  /* The chip of a transaction: what the list and the detail show */
  function state(x) {
    var a = x.as;
    if (x.flow === "transfer" || x.flow === "saving" || x.flow === "ignored") return "flow";
    if (!a) return "none";
    if (a.src === "suggestion") return a.conf >= K.THRESHOLD && !never() ? "auto" : "ask";
    return a.src;
  }
  function catChip(x) {
    var s = state(x), c = x.as && cat(x.as.cat);
    if (s === "flow") return "";
    if (s === "none") return NONE();
    if (s === "ask") return chip(c, "", " ca-chip--ask").replace("</span><", "?</span><");
    return chip(c, s === "auto" ? "auto" : s === "rule" ? t("rule", "regra") : "");
  }
  function row(attrs, lead, title, meta, trail, cls) {
    return '<li><button type="button" class="lrow en-row' + (cls || "") + '" ' + attrs + '><span class="lrow__lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title +
      '</span><span class="lrow__meta d-block">' + meta + "</span></span>" + (trail ? '<span class="lrow__trail">' + trail + "</span>" : "") + "</button></li>";
  }
  function line(lead, title, meta, trail, cls) {
    return '<li class="lrow' + (cls || "") + '"><span class="lrow__lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title + '</span><span class="lrow__meta d-block">' + meta + "</span></span>" + (trail ? '<span class="lrow__trail">' + trail + "</span>" : "") + "</li>";
  }
  function current(id) { return ui.id === id ? ' aria-current="true"' : ""; }
  function section(title, inner, trail) {
    return '<section><div class="section-title"><h2>' + title + "</h2>" + (trail || "") + '</div><div class="card card--flush"><ul class="list">' + inner + "</ul></div></section>";
  }

  /* Form controls, as in the entry mockups */
  function field(id, label, control, hint, err) {
    return '<div class="field"><label class="field__label" for="' + id + '">' + label + "</label>" + control +
      (err ? '<span class="field__error" id="' + id + '-e">' + err + "</span>" : hint ? '<span class="field__hint" id="' + id + '-h">' + hint + "</span>" : "") + "</div>";
  }
  function input(id, value, err, more) {
    return '<input class="input' + (err ? " input--error" : "") + '" id="' + id + '" name="' + id + '" value="' + esc(value) + '"' + (more || "") + (err ? ' aria-invalid="true" aria-describedby="' + id + '-e"' : "") + ">";
  }
  function radio(name, value, o, inner) { return '<label><input type="radio" name="' + name + '" value="' + o[0] + '"' + (o[0] === value ? " checked" : "") + ">" + inner + "</label>"; }
  function seg(name, value, options, label) {
    return '<div class="seg mo-seg" role="radiogroup" aria-label="' + label + '">' + options.map(function (o) { return radio(name, value, o, "<span>" + o[1] + "</span>"); }).join("") + "</div>";
  }
  function radios(name, value, options, legend) {
    return '<fieldset class="en-set"><legend class="field__label">' + legend + '</legend><div class="en-radio">' + options.map(function (o) {
      return radio(name, value, o, "<span><b>" + o[1] + "</b><span>" + o[2] + "</span></span>");
    }).join("") + "</div></fieldset>";
  }
  function select(id, inner, more) { return '<select class="input" id="' + id + '" name="' + id + '"' + (more || "") + ">" + inner + "</select>"; }
  function option(value, v, label, more) { return '<option value="' + v + '"' + (value === v ? " selected" : "") + (more || "") + ">" + esc(label) + "</option>"; }
  function catOptions(value, k, blank) {
    return (blank ? option(value, "none", blank) : "") + CATS.filter(function (c) { return !c.parent && !c.archived && (!k || c.kind === k); }).map(function (p) {
      var ch = kids(p.id).filter(function (c) { return !c.archived; });
      return ch.length ? '<optgroup label="' + esc(p.name) + '">' + option(value, p.id, p.name + " · " + t("other", "outros")) + ch.map(function (c) { return option(value, c.id, c.name); }).join("") + "</optgroup>" : option(value, p.id, p.name);
    }).join("");
  }
  function check(name, on, inner) { return '<label class="check ca-offer"><input type="checkbox" name="' + name + '"' + (on ? " checked" : "") + "><span>" + inner + "</span></label>"; }
  function btn(act, label, kind, more) {
    return '<button class="btn' + (kind ? " btn--" + kind : "") + '" ' + (act === "submit" ? 'type="submit"' : 'type="button" data-do="' + act + '"') + (more || "") + ">" + label + "</button>";
  }
  function pair(a, b) { return '<div class="en-acts__row">' + a + b + "</div>"; }
  function acts(inner) { return '<div class="en-acts">' + inner + "</div>"; }
  function head(over, title) {
    return '<div class="en-head"><div><p class="overline">' + over + '</p><h2 id="panel-t">' + title + "</h2></div>" +
      '<button class="icon-btn" type="button" data-do="close" aria-label="' + t("Close", "Fechar") + '">✕</button></div>';
  }
  function fields(rows) { return '<dl class="en-fields">' + rows.map(function (r) { return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>"; }).join("") + "</dl>"; }
  function sums(rows) {
    return '<dl class="mo-sum">' + rows.map(function (r) { return "<div" + (r[2] ? ' class="is-total"' : "") + "><dt>" + r[0] + '</dt><dd class="amount">' + r[1] + "</dd></div>"; }).join("") + "</dl>";
  }
  function change(a, b) { return a === b ? eur(a) : "<s>" + eur(a) + " →</s> <b>" + eur(b) + "</b>"; }
  function fx(title, inner, note) { return '<div class="en-fx"><p class="overline">' + title + "</p>" + inner + (note ? "<p>" + note + "</p>" : "") + "</div>"; }
  function banner(text, kind, icon) { return '<div class="banner' + (kind ? " banner--" + kind : "") + '">' + window.rahvoIcon(icon || "info") + "<span>" + text + "</span></div>"; }
  function note(text) { return '<p class="field__hint">' + text + "</p>"; }

  /* Why a transaction has its category (spec 05, Interface) */
  function why(x) {
    var a = x.as, r = a && a.rule && rule(a.rule), c = a && cat(a.cat), k = K.past[x.cp] || 3;
    if (!a) return "";
    if (a.src === "user") return t("Chosen by you. Rules and suggestions don't change it.", "Escolhida por você. Regras e sugestões não mudam isso.");
    if (a.src === "rule") return t("Rule: ", "Regra: ") + esc(ruleText(r)) + " → " + esc(c.name) + '. <a href="rules.html">' + t("See the rules", "Ver as regras") + "</a>";
    var pct = Math.round(a.conf * 100) + "%";
    var base = { iban: t("same account number as " + k + " earlier payments you gave " + c.name, "mesmo número de conta de " + k + " pagamentos anteriores que você marcou como " + c.name),
      name: t("same name as " + k + " earlier payments you gave " + c.name, "mesmo nome de " + k + " pagamentos anteriores que você marcou como " + c.name),
      name1: t("you gave this name " + c.name + " once before", "você marcou este nome como " + c.name + " uma vez"),
      mcc: t("the bank says it is a pharmacy (code 5912)", "o banco diz que é uma farmácia (código 5912)") }[a.why];
    return (a.conf >= K.THRESHOLD && !never() ? t("Suggested and accepted on its own: ", "Sugerida e aceita sozinha: ") : t("Suggested: ", "Sugerida: ")) + base + " · " + pct + ".";
  }
  function cond(w) {
    var v = esc(w[1]);
    return { cp: t("payments to ", "pagamentos para ") + "<b>" + v + "</b>", iban: t("account ", "conta ") + "<b>" + v + "</b>", desc: t("description contains ", "descrição contém ") + "<b>“" + v + "”</b>",
      sign: t("money in", "entrada de dinheiro"), above: t("amount above ", "valor acima de ") + "<b>" + eur(w[1]) + "</b>" }[w[0]];
  }
  function ruleText(r) { return r.label ? r.label + (r.when[1] && r.when[1][0] === "sign" ? t(", money in", ", entrada") : "") : r.when.map(cond).join(" · ").replace(/<[^>]+>/g, ""); }

  /* ------------------------------------------------- screen: transactions */
  function inFilter(x) {
    if (filter === "all") return true;
    var c = K.counted(x, never());
    if (filter === "none") return !c && x.flow !== "transfer" && x.flow !== "saving" && x.flow !== "ignored";
    return c === filter || (c && cat(c).parent === filter);
  }
  function listHTML() {
    var q = query.trim().toLowerCase(), out = "", last = "";
    TXS.filter(function (x) { return !x.gone && inFilter(x) && (x.name + " " + (x.cp || "") + " " + plus(x.amount)).toLowerCase().indexOf(q) > -1; })
      .sort(function (a, b) { return a.date < b.date ? 1 : a.date > b.date ? -1 : TXS.indexOf(b) - TXS.indexOf(a); }).forEach(function (x) {
        if (x.date !== last) {
          out += (last ? "</ul></div>" : "") + '<h2 class="en-day">' + (x.date === TODAY ? t("Today", "Hoje") + " · " + day(x.date) : x.date === YESTERDAY ? t("Yesterday", "Ontem") + " · " + day(x.date) : day(x.date, true)) + '</h2><div class="card card--flush"><ul class="list">';
          last = x.date;
        }
        var pen = acc(x.acc).hand ? '<span class="en-hand" role="img" aria-label="' + t("Written by hand", "Lançada à mão") + '">' + PEN + "</span>" : "";
        var lead = selecting ? '<span class="ca-tick' + (picked.indexOf(x.id) > -1 ? " is-on" : "") + '" aria-hidden="true"></span>' : mark(shapeOf(x));
        var chipHTML = catChip(x), meta = (chipHTML ? chipHTML + " " : "") + pen + esc(acc(x.acc).name) + (chipHTML ? "" : " · " + esc(whatFor(x)));
        out += row('data-tx="' + x.id + '"' + (selecting ? ' role="checkbox" aria-checked="' + (picked.indexOf(x.id) > -1) + '"' : current(x.id)), lead, esc(x.name), meta, amt(x), x.flow === "ignored" ? " en-off" : "");
      });
    return last ? out + "</ul></div>" : '<p class="en-foot">' + t("Nothing here. Every transaction in this view has a category.", "Nada aqui. Toda transação nesta vista tem categoria.") + "</p>";
  }
  function uncategorised() { return TXS.filter(function (x) { return !x.gone && x.flow === "expense" && !K.counted(x, never()); }).length; }
  function filters() {
    var u = uncategorised(), isCat = filter !== "all" && filter !== "none";
    return '<div class="ca-filters" role="group" aria-label="' + t("Show", "Mostrar") + '">' +
      '<button type="button" class="en-quick" data-filter="all" aria-pressed="' + (filter === "all") + '">' + t("All", "Todas") + "</button>" +
      '<button type="button" class="en-quick" data-filter="none" aria-pressed="' + (filter === "none") + '">' + t("Uncategorised", "Sem categoria") + " · " + u + "</button>" +
      '<label class="ca-filter-cat' + (isCat ? " is-on" : "") + '"><span class="sr-only">' + t("Category", "Categoria") + "</span>" + select("fcat", option(isCat ? filter : "", "", t("Category…", "Categoria…")) + catOptions(isCat ? filter : "", null)) + "</label></div>" +
      (isCat ? '<p class="en-foot">' + (kids(filter).length ? t("With its children: ", "Com as filhas: ") + kids(filter).map(function (c) { return esc(c.name); }).join(", ") + ". " : "") +
        t("Every total of a category opens this list.", "Todo total de uma categoria abre esta lista.") + "</p>" : "");
  }
  function transactionsHTML() {
    return (view === "review" ? "" : '<div class="field__control"><input class="input en-search" id="q" type="search" value="' + esc(query) + '" placeholder="' + t("Search description, payee or amount", "Buscar descrição, favorecido ou valor") + '" aria-label="' + t("Search transactions", "Buscar transações") + '">' +
      '<span class="icon-btn" style="left:0;right:auto;pointer-events:none">' + window.rahvoIcon("search") + "</span></div>") + filters() +
      (selecting ? '<div class="ca-selbar" role="region" aria-label="' + t("Selection", "Seleção") + '"><span>' + n(picked.length, t("selected", "selecionada"), t("selected", "selecionadas")) + "</span>" +
        btn("bulk-pick", t("Categorise", "Categorizar"), "", picked.length ? "" : " disabled") + btn("select", t("Cancel", "Cancelar"), "ghost") + "</div>" : "") +
      '<section class="en-days" id="list" aria-label="' + t("Transactions", "Transações") + '">' + listHTML() + "</section>";
  }

  /* --------------------------------------------- panel: one transaction */
  function catBlock(x) {
    var s = state(x), c = x.as && cat(x.as.cat), out = '<section class="ca-block"><p class="overline">' + t("Category", "Categoria") + "</p>";
    if (x.flow === "saving") {
      if (ALT !== "b" || start !== "saving") return out + '<p class="ca-big">' + t("None: a saving isn't spending", "Nenhuma: poupança não é gasto") + "</p>" +
        note(t("The month counts it as money kept. Analytics show it under “Kept: Wise Jar”, by the account it went to.", "O mês conta como dinheiro guardado. As análises mostram em “Guardado: cofrinho da Wise”, pela conta de destino.")) + "</section>";
      return out + field("scat", t("Category, for analytics (optional)", "Categoria, para as análises (opcional)"), select("scat", option("holiday", "none", t("None", "Nenhuma")) + option("holiday", "holiday", t("Holiday fund", "Fundo de férias")) + option("holiday", "emergency", t("Emergency fund", "Reserva de emergência"))),
        t("Still a saving in the month: Free now doesn't change. The category only groups it in analytics.", "Continua sendo poupança no mês: Livre agora não muda. A categoria só agrupa nas análises.")) + "</section>";
    }
    if (s === "flow") {
      out += '<p class="ca-big">' + t("None while it moves between your accounts", "Nenhuma enquanto passa entre suas contas") + "</p>";
      if (x.as && x.as.inert) out += '<p class="ca-was">' + t("Was ", "Era ") + chip(cat(x.as.cat), "", " ca-chip--off") + t(" while it was an expense.", " enquanto era um gasto.") + "</p>" +
        note(t("Kept, not counted. If the pair is undone (“Not a transfer”), it is an expense again and Rent comes back.", "Guardada, sem contar. Se o par for desfeito (“Não é transferência”), volta a ser gasto e Aluguel volta junto."));
      return out + "</section>";
    }
    if (s === "none") return out + '<p class="ca-big">' + NONE() + "</p>" + note(t("Nothing suggested: no earlier payment to " + esc(x.cp || x.name) + " has a category.", "Nada sugerido: nenhum pagamento anterior para " + esc(x.cp || x.name) + " tem categoria.")) +
      '<div class="ca-btns">' + btn("pick", t("Choose a category", "Escolher categoria")) + "</div></section>";
    if (s === "ask") return out + '<p class="ca-big">' + catChip(x) + "</p>" + note(why(x) + " " + t("Below 85%, so it isn't counted yet: the month counts it as uncategorised.", "Abaixo de 85%, então ainda não conta: o mês conta como sem categoria.")) +
      '<div class="ca-btns">' + btn("yes", t("Yes, ", "Sim, ") + esc(c.name)) + btn("pick", t("Pick another", "Escolher outra"), "secondary") + "</div></section>";
    out += '<p class="ca-big">' + chip(c, s === "auto" ? "auto" : s === "rule" ? t("rule", "regra") : "") + (c.parent ? '<span class="ca-path">' + esc(path(c)) + "</span>" : "") + "</p>" + note(why(x));
    if (start === "split" && ALT === "b") out += note(t("A receipt with groceries and things for the home? Split it: the record stays one transaction.", "Uma nota com mercado e coisas para casa? Divida: o registro continua uma transação só."));
    if (start === "split" && ALT !== "b") out += note(t("One category per transaction: choose the one most of it was.", "Uma categoria por transação: escolha a da maior parte."));
    return out + '<div class="ca-btns">' + (s === "auto" ? btn("yes", t("Right", "Está certa")) : "") + btn("pick", t("Change", "Mudar"), "secondary") +
      (start === "split" && ALT === "b" ? btn("split", t("Split", "Dividir"), "secondary") : "") + "</div></section>";
  }
  function planLine(x) {
    var c = K.counted(x, never()), i = item(x.item);
    if (!i) return esc(whatFor(x));
    return esc(whatFor(x)) + (c && coveredBy(c) === x.item ? '<span class="ca-sub">' + t("from the category", "pela categoria") + "</span>" : "");
  }
  function txDetail() {
    var x = tx(ui.id), hand = acc(x.acc).hand;
    return '<div class="en-form">' + head(hand ? t("Written by hand", "Lançada à mão") : t("From your bank", "Do seu banco"), esc(x.name)) + '<p class="mo-detail__fig" style="margin-top:0">' + amt(x) + "</p>" +
      catBlock(x) + fields([[t("Date", "Data"), day(x.date, true)], [t("Account", "Conta"), esc(acc(x.acc).name)]].concat(x.cp ? [[t("Payee", "Favorecido"), esc(x.cp)]] : []).concat([[t("Plan", "Plano"), planLine(x)]])) +
      (start === "saving" && ALT === "b" ? acts(btn("save-saving", t("Save", "Salvar"))) : '<div class="en-pad"></div>') + "</div>";
  }

  /* ------------------------------------------------ panel: the picker */
  function pickList(k, value) {
    var q = (ui.q || "").trim().toLowerCase(), out = "";
    CATS.filter(function (c) { return !c.parent && !c.archived && (!k || c.kind === k); }).forEach(function (p) {
      var ch = kids(p.id).filter(function (c) { return !c.archived; }), hit = function (c) { return c.name.toLowerCase().indexOf(q) > -1; };
      if (q && !hit(p) && !ch.some(hit)) return;
      out += pickRow(p, value, ch.length ? t("Other " + p.name.toLowerCase(), "Outros em " + p.name) : "");
      ch.filter(function (c) { return !q || hit(c) || hit(p); }).forEach(function (c) { out += pickRow(c, value); });
    });
    return out + (q ? "" : '<li><button type="button" class="lrow en-row ca-pick ca-pick--none" data-cat="none"' + (!value ? ' aria-current="true"' : "") + '><span class="lrow__body"><span class="lrow__title d-block">' + t("Uncategorised", "Sem categoria") + '</span><span class="lrow__meta d-block">' +
      t("Lets rules and suggestions decide again", "Deixa regras e sugestões decidirem de novo") + "</span></span></button></li>");
  }
  function pickRow(c, value, sub) {
    return '<li><button type="button" class="lrow en-row ca-pick' + (c.parent ? " ca-pick--child" : "") + '" data-cat="' + c.id + '"' + (value === c.id ? ' aria-current="true"' : "") + '><span class="lrow__lead">' + mark(markOf(c), 14) + '</span><span class="lrow__body"><span class="lrow__title d-block">' + esc(c.name) + "</span>" +
      (sub ? '<span class="lrow__meta d-block">' + t("or a child below", "ou uma filha abaixo") + "</span>" : "") + "</span>" + (value === c.id ? '<span class="lrow__trail">' + window.rahvoIcon("check") + "</span>" : "") + "</button></li>";
  }
  function picker() {
    var bulk = ui.bulk, x = bulk ? null : tx(ui.id), k = ALT === "b" && start === "pick" ? null : bulk ? "expense" : x.flow === "income" ? "income" : "expense", value = x && x.as && !x.as.inert && x.as.src !== "suggestion" ? x.as.cat : null;
    return '<div class="en-form">' + head(t("Category", "Categoria"), bulk ? t("Categorise " + txn(bulk.length), "Categorizar " + txn(bulk.length)) : esc(x.name) + " · " + plus(x.amount)) +
      '<div class="field__control"><input class="input en-search" id="cq" type="search" value="' + esc(ui.q || "") + '" placeholder="' + t("Find a category", "Buscar categoria") + '" aria-label="' + t("Find a category", "Buscar categoria") + '"><span class="icon-btn" style="left:0;right:auto;pointer-events:none">' + window.rahvoIcon("search") + "</span></div>" +
      (k ? note(k === "income" ? t("Money in: income categories only.", "Entrada: só categorias de receita.") : t("Money out: expense categories only. Archived ones aren't offered.", "Saída: só categorias de gasto. As arquivadas não aparecem.")) :
        note(t("Every category, whatever the direction: a category has no kind.", "Todas as categorias, qualquer que seja a direção: categoria não tem tipo."))) +
      (bulk ? note(t("Each one gets a category chosen by you. No rule is offered for a mixed selection.", "Cada uma recebe uma categoria escolhida por você. Nenhuma regra é oferecida para uma seleção misturada.")) : "") +
      '<div class="card card--flush ca-picklist"><ul class="list" id="picklist">' + pickList(k, value) + "</ul></div>" +
      '<p class="en-foot"><a href="categories.html">' + t("Manage categories", "Gerenciar categorias") + "</a></p><div class=\"en-pad\"></div></div>";
  }

  /* After a choice by hand: the rule it would make (principle 4) */
  function condFor(x) { return x.cp ? ["cp", x.cp] : ["desc", x.name]; }
  function offer() {
    var x = tx(ui.id), c = cat(ui.d.cat), w = ui.d.cond, k = w[1] === (x.cp || x.name) ? (K.past[x.cp] || 0) : 0;
    var words = w[0] === "cp" ? t("payments to ", "pagamentos para ") : t("transactions whose description contains ", "transações cuja descrição contém ");
    return '<form class="en-form" novalidate>' + head(t("Category", "Categoria"), esc(x.name) + " · " + plus(x.amount)) +
      '<p class="ca-big">' + chip(c) + '<span class="ca-path">' + t("chosen by you", "escolhida por você") + "</span></p>" +
      check("keep", ui.d.keep, t("From now on, ", "De agora em diante, ") + words + "<b>" + esc(w[1]) + "</b>" + t(" are ", " são ") + "<b>" + esc(c.name) + "</b>." +
        '<span class="field__hint d-block">' + (k ? t("This also changes " + txn(k) + " in the past (none chosen by you).", "Isto também muda " + txn(k) + " no passado (nenhuma escolhida por você).") : t("No other transaction matches yet.", "Nenhuma outra transação combina ainda.")) + "</span>") +
      (ui.d.edit ? '<div class="ca-cond">' + field("ckind", t("When", "Quando"), select("ckind", option(w[0], "cp", t("The payee is", "O favorecido é")) + option(w[0], "desc", t("The description contains", "A descrição contém")))) +
        field("cval", w[0] === "cp" ? t("Payee", "Favorecido") : t("Text", "Texto"), input("cval", w[1], "", ' autocomplete="off"'), t("Digits, dates and references are left out, so it matches the next one too.", "Números, datas e referências ficam de fora, para combinar com a próxima também.")) + "</div>"
        : '<p class="en-foot"><button type="button" class="mo-act" data-do="edit-cond">' + t("Change the condition", "Mudar a condição") + "</button></p>") +
      note(t("Your own choices are never changed by a rule.", "Suas escolhas nunca são mudadas por uma regra.")) +
      acts(btn("submit", t("Save", "Salvar")) + btn("back-pick", t("Pick another", "Escolher outra"), "ghost")) + "</form>";
  }

  /* Split (open decision 9, alternative B) */
  function splitter() {
    var x = tx(ui.id), d = ui.d, left = -x.amount - d.parts.reduce(function (a, p) { return a + (parse(p.amount) || 0); }, 0);
    return '<form class="en-form" novalidate>' + head(t("Split", "Dividir"), esc(x.name) + " · " + plus(x.amount)) +
      note(t("The record stays one transaction of " + eur(x.amount) + ". The split is an interpretation, like a category: it can be undone.", "O registro continua uma transação de " + eur(x.amount) + ". A divisão é uma interpretação, como a categoria: pode ser desfeita.")) +
      d.parts.map(function (p, k) {
        return '<div class="ca-part">' + field("pc" + k, t("Category", "Categoria"), select("pc" + k, catOptions(p.cat, "expense"))) + field("pa" + k, t("Amount", "Valor"), '<span class="en-amount d-block"><span class="en-amount__cur" aria-hidden="true">€</span>' + input("pa" + k, p.amount, "", ' inputmode="decimal"') + "</span>") + "</div>";
      }).join("") +
      '<p class="en-foot"><button type="button" class="mo-act" data-do="add-part">' + t("Add a part", "Adicionar parte") + "</button></p>" +
      fx(t("What is left", "O que falta"), sums([[t("Not split yet", "Ainda não dividido"), eur(left), true]]), left ? t("Every cent goes to a part before saving.", "Cada centavo vai para uma parte antes de salvar.") : t("All of it is split.", "Tudo dividido.")) +
      acts(btn("submit", t("Save the split", "Salvar a divisão"), "", left ? " disabled" : "")) + "</form>";
  }

  /* ------------------------------------------- panel: new transaction
   * Where the category goes in the form of #26. Three alternatives. */
  function planOpts(value) {
    function group(k, label) { return '<optgroup label="' + label + '">' + ITEMS.filter(function (i) { return i.kind === k; }).map(function (i) { return option(value, i.id, i.name); }).join("") + "</optgroup>"; }
    return option(value, "none", t("Not in the plan", "Fora do plano")) + group("variable", "Envelopes") + group("fixed", t("Fixed", "Fixos"));
  }
  function derived(d) { return d.cat === "transfer" || d.what === "transfer" ? null : ALT === "b" ? (item(d.what) ? d.what : null) : d.over ? (item(d.what) ? d.what : null) : coveredBy(d.cat); }
  function txForm() {
    var d = ui.d, cov = derived(d), i = item(cov), e = ui.err || {}, k = d.dir === "in" ? "income" : "expense";
    var catSel = select("cat", catOptions(d.cat, k, t("Uncategorised", "Sem categoria")) + (ALT === "b" ? "" : option(d.cat, "transfer", d.dir === "out" ? t("Not spending: to another account of mine", "Não é gasto: para outra conta minha") : t("Not income: from another account of mine", "Não é receita: de outra conta minha"))));
    var plan;
    if (ALT === "b") plan = field("what", t("Envelope or plan item", "Envelope ou item do plano"), select("what", planOpts(d.what) + option(d.what, "transfer", t("Moved to another account of mine", "Passei para outra conta minha"))),
      d.cat !== "none" && coveredBy(d.cat) && coveredBy(d.cat) !== d.what ? t("The plan has " + item(coveredBy(d.cat)).name + " for " + cat(d.cat).name + ".", "O plano tem " + item(coveredBy(d.cat)).name + " para " + cat(d.cat).name + ".") : "");
    else if (d.cat === "transfer") plan = "";
    else if (ALT === "c") plan = '<div class="ca-follow">' + mark(i ? (i.kind === "fixed" ? "square" : "triangle") : "quarter") + "<span>" + (i ? t("Counts against ", "Conta em ") + "<b>" + esc(i.name) + "</b>" : t("Counts as ", "Conta como ") + "<b>" + t("not in the plan", "fora do plano") + "</b>") +
      '<span class="d-block field__hint">' + (i ? t("The plan item that covers this category.", "O item do plano que cobre esta categoria.") : t("No plan item covers this category.", "Nenhum item do plano cobre esta categoria.")) + " " + t("To count it elsewhere, open it after adding.", "Para contar em outro, abra depois de adicionar.") + "</span></span></div>";
    else plan = d.over ? field("what", t("Counts against", "Conta em"), select("what", planOpts(d.what)), t("Chosen by you: it wins over the category's item.", "Escolhido por você: vale mais que o item da categoria.")) :
      '<div class="ca-follow">' + mark(i ? (i.kind === "fixed" ? "square" : "triangle") : "quarter") + "<span>" + t("Counts against ", "Conta em ") + "<b>" + (i ? esc(i.name) : t("not in the plan", "fora do plano")) + "</b>" +
      '<span class="d-block field__hint">' + (i ? t("From the category.", "Pela categoria.") : d.cat === "none" ? t("No category, no plan item.", "Sem categoria, sem item do plano.") : t("No plan item covers this category.", "Nenhum item do plano cobre esta categoria.")) + "</span></span>" +
      '<button type="button" class="mo-act" data-do="override">' + t("Change", "Mudar") + "</button></div>";
    return '<form class="en-form" novalidate>' + head(t("By hand", "À mão"), t("New transaction", "Nova transação")) +
      seg("dir", d.dir, [["out", t("Money out", "Saiu")], ["in", t("Money in", "Entrou")]], t("Direction", "Direção")) +
      field("amount", t("Amount", "Valor"), '<span class="en-amount d-block"><span class="en-amount__cur" aria-hidden="true">€</span>' + input("amount", d.amount, e.amount, ' inputmode="decimal" autocomplete="off"') + "</span>", "", e.amount) +
      field("name", t("Description", "Descrição"), input("name", d.name, e.name, ' maxlength="140" autocomplete="off"'), "", e.name) +
      field("cat", t("Category", "Categoria"), catSel, ALT === "c" ? "" : t("Optional. It says where the money went.", "Opcional. Diz para onde o dinheiro foi.")) + plan +
      '<div id="fx" aria-live="polite">' + fxTx() + "</div>" +
      field("date", t("Date", "Data"), '<span class="en-date"><button type="button" class="en-quick" aria-pressed="true">' + t("Today", "Hoje") + '</button><button type="button" class="en-quick" aria-pressed="false">' + t("Yesterday", "Ontem") + "</button>" + input("date", d.date, "", ' type="date" max="' + TODAY + '"') + "</span>") +
      field("acc", t("Account", "Conta"), select("acc", E.ACCOUNTS.filter(function (a) { return a.hand; }).map(function (a) { return option(d.acc, a.id, a.name); }).join(""))) +
      acts(btn("submit", t("Add transaction", "Adicionar transação"))) + "</form>";
  }
  function fxTx() {
    var d = ui.d, c = parse(d.amount);
    if (!c) return fx(t("What this changes", "O que isto muda"), "", t("Type an amount to see how December changes.", "Digite um valor para ver como dezembro muda."));
    var x = { id: "draft", date: d.date, amount: c * (d.dir === "out" ? -1 : 1), item: derived(d), acc: d.acc, flow: d.cat === "transfer" || d.what === "transfer" ? "transfer" : d.dir === "out" ? "expense" : "income" };
    var a = now(), b = compute(TXS.concat([x]), ITEMS), i = item(x.item), rows = [];
    if (i && i.kind === "variable") rows.push([esc(i.name) + " · " + t("of ", "de ") + eur(i.amount), change(a.by[i.id].used, b.by[i.id].used)]);
    if (a.unplanned !== b.unplanned) rows.push([t("Unplanned so far", "Não planejado até agora"), change(a.unplanned, b.unplanned)]);
    if (a.income !== b.income) rows.push([t("Income received", "Receita recebida"), change(a.income, b.income)]);
    rows.push([t("Free now", "Livre agora"), change(a.free, b.free)]);
    return fx(t("What this changes", "O que isto muda"), sums(rows), d.cat !== "none" && d.cat !== "transfer" ? t(cat(d.cat).name + " this month: ", cat(d.cat).name + " neste mês: ") + eur(catTotal(d.cat) + c) : "");
  }
  function catTotal(id) {
    return TXS.filter(function (x) { var c = K.counted(x); return !x.gone && x.date >= E.START && c && (c === id || cat(c).parent === id); }).reduce(function (s, x) { return s - x.amount; }, 0);
  }

  /* ------------------------------------------------- screen: categories */
  function catMeta(c) {
    var r = RULES.filter(function (x) { return x.cat === c.id; }).length, cov = Object.keys(K.covers).filter(function (k) { return K.covers[k].indexOf(c.id) > -1; })[0], bits = [];
    bits.push(c.n ? txn(c.n) : t("Not used yet", "Ainda não usada"));
    if (r) bits.push(n(r, t("rule", "regra"), t("rules", "regras")));
    if (cov) bits.push(esc(item(cov).name));
    return bits.join(" · ");
  }
  function catRow(c, depth) {
    var month = catTotal(c.id);
    return row('data-c="' + c.id + '"' + current(c.id), mark(markOf(c), depth ? 12 : 16), esc(c.name), catMeta(c), month ? '<span class="amount">' + eur(-month) + "</span>" : "", depth ? " ca-child ca-d" + depth : "");
  }
  function addRows() {
    return row('data-do="cat-new"', PLUS, t("Add a category", "Adicionar categoria"), kind === "income" ? t("Like Rental income, Bonus", "Como Aluguel recebido, Bônus") : t("Like Pets, Childcare", "Como Animais, Filhos")) +
      row('data-do="defaults"', mark("ring", 16), t("Add a default category", "Adicionar categoria padrão"), t("From the list Rahvo starts with", "Da lista com que o Rahvo começa"));
  }
  function deep() {
    // Open decision 1, alternative C: any depth. A sample with three levels.
    var extra = { home: [t("Furniture", "Móveis"), t("Repairs", "Reparos")], travel: [t("Flights", "Voos"), t("Hotels", "Hotéis")] };
    return ["housing", "groceries", "eating", "leisure", "health"].map(function (id) {
      var p = cat(id);
      return catRow(p, 0) + kids(id).map(function (c) {
        return catRow(c, 1) + (extra[c.id] || []).map(function (name) {
          return row("", mark(markOf(c), 10), esc(name), t("Inside ", "Dentro de ") + esc(p.name) + " › " + esc(c.name), "", " ca-child ca-d2");
        }).join("");
      }).join("");
    }).join("");
  }
  function categoriesHTML() {
    var tops = CATS.filter(function (c) { return !c.parent && !c.archived && c.kind === kind; }), archived = CATS.filter(function (c) { return c.archived; }), list;
    var tabs = '<nav class="ca-tabs" aria-label="' + t("Categories and rules", "Categorias e regras") + '"><a href="categories.html" aria-current="page">' + t("Categories", "Categorias") + '</a><a href="rules.html">' + t("Rules", "Regras") + "</a></nav>";
    if (start === "first" && ALT === "b") return tabs + '<section class="card lattice"><div class="empty"><div class="empty__art">' + DM.bitmap(["sss0ttt0ccc", "00000000000", "hhh0vvv0qqq", "00000000000", "bbbbbbbbbbb"], { tint: true, ghost: true, shape: "core", height: "60px" }) +
      "</div><h2>" + t("No categories yet", "Ainda não há categorias") + "</h2><p>" + t("Categories say where the money went. Make your own, or start from a short list and change it.", "Categorias dizem para onde o dinheiro foi. Crie as suas, ou comece de uma lista curta e mude.") + '</p><div class="ca-btns" style="justify-content:center">' +
      btn("cat-new", t("Add a category", "Adicionar categoria")) + btn("all-defaults", t("Start from the default list", "Começar da lista padrão"), "secondary") + "</div></div></section>";
    if (start === "first" && ALT === "c") return '<section class="card stack"><p class="overline">' + t("Step 3 of 3 · Categories", "Passo 3 de 3 · Categorias") + "</p><h2>" + t("Which of these do you use?", "Quais destas você usa?") + "</h2>" +
      '<p class="small muted">' + t("Untick what you don't need. You can add, rename or archive any of them later.", "Desmarque o que não precisa. Você pode adicionar, renomear ou arquivar qualquer uma depois.") + "</p>" +
      ["expense", "income"].map(function (k) {
        return '<p class="overline" style="margin-top:12px">' + (k === "expense" ? t("Money out", "Saída") : t("Money in", "Entrada")) + "</p>" + CATS.filter(function (c) { return !c.parent && c.def && c.kind === k; }).map(function (c) {
          var ch = kids(c.id);
          return check("d-" + c.id, true, mark(markOf(c), 12) + " <b>" + esc(c.name) + "</b>" + (ch.length ? '<span class="field__hint d-block">' + ch.map(function (x) { return esc(x.name); }).join(" · ") + "</span>" : ""));
        }).join("");
      }).join("") + '<div class="ca-btns">' + btn("first-done", t("Create these categories", "Criar estas categorias")) + btn("first-none", t("Start with none", "Começar sem nenhuma"), "ghost") + "</div></section>";
    var kinds = seg("kind", kind, [["expense", t("Money out", "Saída")], ["income", t("Money in", "Entrada")]], t("Kind", "Tipo"));
    if (start === "" && ALT === "b") {
      // Open decision 1, alternative B: flat categories, free tags
      list = CATS.filter(function (c) { return !c.archived && c.kind === kind && !kids(c.id).length; }).map(function (c) {
        var tag = c.parent ? '<span class="ca-tag">#' + esc(cat(c.parent).name.toLowerCase().replace(/ .*/, "")) + "</span>" : "";
        return row('data-c="' + c.id + '"', mark(markOf(c), 16), esc(c.name) + " " + tag, catMeta(c), catTotal(c.id) ? '<span class="amount">' + eur(-catTotal(c.id)) + "</span>" : "");
      }).join("");
      return tabs + kinds + note(t("One list, no parents. Tags group categories in analytics, and one category may carry several.", "Uma lista, sem mães. Etiquetas agrupam categorias nas análises, e uma categoria pode ter várias.")) + section(t("Categories", "Categorias"), list + addRows());
    }
    list = start === "" && ALT === "c" ? deep() : tops.map(function (p) { return catRow(p, 0) + kids(p.id).filter(function (c) { return !c.archived; }).map(function (c) { return catRow(c, 1); }).join(""); }).join("");
    return tabs + (start === "first" ? banner(t("Rahvo started you with a short list. They are yours: rename, move or archive any of them.", "O Rahvo começou com uma lista curta. Elas são suas: renomeie, mova ou arquive qualquer uma.")) : "") + kinds +
      section(kind === "expense" ? t("Where money goes", "Para onde o dinheiro vai") : t("Where money comes from", "De onde o dinheiro vem"), list + addRows(), '<span class="small muted">' + t("This month", "Este mês") + "</span>") +
      (start === "" && ALT === "c" ? note(t("Any depth: a child may have children. Totals add up through every level.", "Qualquer profundidade: uma filha pode ter filhas. Os totais somam por todos os níveis.")) : "") +
      (archived.length && kind === "expense" ? '<section><button type="button" class="mo-act" data-do="archived">' + (showArchived ? t("Hide archived", "Ocultar arquivadas") : t("Archived", "Arquivadas") + " (" + archived.length + ")") + "</button>" +
        (showArchived ? '<div class="card card--flush" style="margin-top:8px"><ul class="list">' + archived.map(function (c) {
          return row('data-c="' + c.id + '"', mark(markOf(c), 16, "var(--ink-3)"), esc(c.name) + ' <span class="chip">' + t("Archived", "Arquivada") + "</span>", txn(c.n) + " · " + t("1 rule still sets it", "1 regra ainda define"), "", " en-off");
        }).join("") + "</ul></div>" : "") + "</section>" : "");
  }

  /* ------------------------------------------ panels: one category */
  var SHAPES = ["square", "triangle", "quarter", "vbar", "circle", "half", "ring", "bar"];
  function catForm() {
    var d = ui.d, e = ui.err || {}, edit = ui.mode === "cat", c = edit && cat(ui.id), hasKids = edit && kids(c.id).length;
    var cov = edit && Object.keys(K.covers).filter(function (k) { return K.covers[k].indexOf(c.id) > -1; })[0], rs = edit ? RULES.filter(function (r) { return r.cat === c.id; }) : [];
    var parents = CATS.filter(function (p) { return !p.parent && !p.archived && p.kind === d.kind && (!edit || p.id !== c.id); });
    return '<form class="en-form" novalidate>' + head(edit ? (c.parent ? esc(cat(c.parent).name) : t("Category", "Categoria")) : t("Categories", "Categorias"), edit ? esc(c.name) : t("New category", "Nova categoria")) +
      field("name", t("Name", "Nome"), input("name", d.name, e.name, ' maxlength="60" autocomplete="off" placeholder="' + t("Pets", "Animais") + '"'), "", e.name) +
      (edit ? '<div class="field"><p class="field__label">' + t("Kind", "Tipo") + "</p><p>" + (d.kind === "expense" ? t("Money out", "Saída") : t("Money in", "Entrada")) + '</p><span class="field__hint">' + t("It can't change: it decides which transactions the category can label.", "Não muda: decide quais transações a categoria pode marcar.") + "</span></div>"
        : seg("kind", d.kind, [["expense", t("Money out", "Saída")], ["income", t("Money in", "Entrada")]], t("Kind", "Tipo"))) +
      field("parent", t("Inside", "Dentro de"), select("parent", option(d.parent, "", t("Nothing: top level", "Nada: nível de cima")) + parents.map(function (p) { return option(d.parent, p.id, p.name); }).join(""), hasKids ? " disabled" : ""),
        hasKids ? t("It has children, so it stays at the top level.", "Ela tem filhas, então fica no nível de cima.") : t("One level only. Moving rewrites nothing: every month regroups at once.", "Só um nível. Mover não reescreve nada: todos os meses se reagrupam na hora.")) +
      (d.parent ? note(t("A child takes the mark of its parent.", "Uma filha usa a marca da mãe.")) : '<fieldset class="en-set"><legend class="field__label">' + t("Mark", "Marca") + '</legend><div class="ca-marks">' + SHAPES.map(function (s) {
        return '<label><input type="radio" name="shape" value="' + s + '"' + (d.shape === s ? " checked" : "") + '><span aria-label="' + s + '">' + mark(s, 18) + "</span></label>";
      }).join("") + "</div></fieldset>") +
      (edit ? fields([[t("Transactions", "Transações"), txn(c.n) + (catTotal(c.id) ? " · " + eur(-catTotal(c.id)) + t(" this month", " este mês") : "")],
        [t("Rules that set it", "Regras que a definem"), rs.length ? rs.map(function (r) { return esc(ruleText(r)); }).join("<br>") : t("None", "Nenhuma")],
        [t("In the plan", "No plano"), cov ? esc(item(cov).name) + " · " + eur(item(cov).amount) : t("No plan item covers it", "Nenhum item do plano cobre")]]) +
        '<p class="en-foot"><a href="transactions.html" data-filter-link="' + c.id + '">' + t("See its transactions", "Ver as transações") + "</a></p>" : "") +
      acts(btn("submit", edit ? t("Save changes", "Salvar alterações") : t("Add category", "Adicionar categoria")) +
        (edit ? pair(btn("merge", t("Merge", "Juntar"), "secondary"), c.n || rs.length ? btn("remove", t("Archive", "Arquivar"), "secondary") : btn("delete", t("Delete", "Apagar"), "danger")) : "")) + "</form>";
  }
  function mergeForm() {
    var c = cat(ui.id), to = cat(ui.d.to), rs = RULES.filter(function (r) { return r.cat === c.id; }).length;
    return '<form class="en-form" novalidate>' + head(t("Merge", "Juntar"), t("Merge “" + esc(c.name) + "” into…", "Juntar “" + esc(c.name) + "” em…")) +
      field("to", t("Into", "Em"), select("to", catOptions(ui.d.to, c.kind).replace('value="' + c.id + '"', 'value="' + c.id + '" disabled'))) +
      fx(t("What moves", "O que muda"), sums([[t("Transactions", "Transações"), txn(c.n)], [t("Rules", "Regras"), String(rs)], [t("Plan items", "Itens do plano"), "0"]]),
        t("All of it moves to " + esc(to.name) + ". " + esc(c.name) + " is archived, pointing to it. You can undo while nothing new uses it.", "Tudo vai para " + esc(to.name) + ". " + esc(c.name) + " é arquivada, apontando para ela. Dá para desfazer enquanto nada novo usá-la.")) +
      acts(pair(btn("cat-back", t("Keep it", "Manter"), "secondary"), btn("submit", t("Merge", "Juntar")))) + "</form>";
  }
  function removeForm() {
    var c = cat(ui.id);
    if (ALT === "b") return '<form class="en-form" novalidate>' + head(t("Remove", "Remover"), t("Remove “" + esc(c.name) + "”?", "Remover “" + esc(c.name) + "”?")) +
      radios("how", ui.d.how, [["archive", t("Archive it", "Arquivar"), t("It leaves the pickers. Its " + txn(c.n) + " keep it, and past months still show it.", "Sai das listas de escolha. Suas " + txn(c.n) + " continuam com ela, e os meses passados ainda mostram.")],
        ["delete", t("Delete it", "Apagar"), t("Its " + txn(c.n) + " become uncategorised, and the past months regroup.", "Suas " + txn(c.n) + " ficam sem categoria, e os meses passados se reagrupam.")]], t("How", "Como")) +
      acts(pair(btn("cat-back", t("Keep it", "Manter"), "secondary"), btn("submit", ui.d.how === "delete" ? t("Delete", "Apagar") : t("Archive", "Arquivar"), ui.d.how === "delete" ? "danger" : ""))) + "</form>";
    return '<form class="en-form" novalidate>' + head(t("Archive", "Arquivar"), t("Archive “" + esc(c.name) + "”?", "Arquivar “" + esc(c.name) + "”?")) +
      '<ul class="ca-list"><li>' + t("It leaves the pickers and new rules.", "Sai das listas de escolha e das regras novas.") + "</li><li>" + t("Its " + txn(c.n) + " keep it: past months still show it, marked archived.", "Suas " + txn(c.n) + " continuam com ela: os meses passados ainda mostram, marcada como arquivada.") + "</li><li>" +
      t("Unarchive brings it back as it was.", "Desarquivar traz de volta como era.") + "</li></ul>" +
      banner(t("It can't be deleted: " + txn(c.n) + " use it, and what you said about them would be lost. To move them, merge it instead.", "Não dá para apagar: " + txn(c.n) + " usam esta categoria, e o que você disse sobre elas se perderia. Para movê-las, junte em outra."), "warn") +
      acts(btn("submit", t("Archive", "Arquivar")) + pair(btn("cat-back", t("Keep it", "Manter"), "secondary"), btn("merge", t("Merge instead", "Juntar em outra"), "secondary"))) + "</form>";
  }
  function deleteForm() {
    var c = cat(ui.id);
    return '<form class="en-form" novalidate>' + head(t("Delete", "Apagar"), t("Delete “" + esc(c.name) + "”?", "Apagar “" + esc(c.name) + "”?")) +
      '<p class="small muted">' + t("Nothing ever used it: no transaction, rule or plan item. Nothing is lost.", "Nada nunca usou: nenhuma transação, regra ou item do plano. Nada se perde.") + "</p>" +
      acts(pair(btn("cat-back", t("Keep it", "Manter"), "secondary"), btn("submit", t("Delete", "Apagar"), "danger"))) + "</form>";
  }
  function defaultsForm() {
    return '<form class="en-form" novalidate>' + head(t("Categories", "Categorias"), t("Add a default category", "Adicionar categoria padrão")) +
      note(t("Defaults you don't have. A newer Rahvo may add some here; it never adds them to your list on its own.", "Padrões que você não tem. Um Rahvo mais novo pode acrescentar aqui; ele nunca põe na sua lista sozinho.")) +
      K.spare.filter(function (s) { return !s.added; }).map(function (s) { return check("s-" + s.key, ui.d[s.key], "<b>" + esc(s.name) + '</b><span class="field__hint d-block">' + (s.kind === "expense" ? t("Money out", "Saída") : t("Money in", "Entrada")) + "</span>"); }).join("") +
      acts(btn("submit", t("Add", "Adicionar"))) + "</form>";
  }

  /* ------------------------------------------------------ screen: rules */
  function rulesHTML() {
    var tabs = '<nav class="ca-tabs" aria-label="' + t("Categories and rules", "Categorias e regras") + '"><a href="categories.html">' + t("Categories", "Categorias") + '</a><a href="rules.html" aria-current="page">' + t("Rules", "Regras") + "</a></nav>";
    var flows = K.flowRules.map(function (f) { return line(mark("bar", 14, "var(--ink-3)"), esc(f.when) + " → " + esc(f.does), t("Sets a flow, so it runs first (spec 03)", "Define um fluxo, então roda primeiro (spec 03)"), "", " en-off"); }).join("");
    var list = RULES.map(function (r, k) {
      var c = cat(r.cat), flag = c.archived ? ' <span class="chip chip--warn">' + t("Archived category", "Categoria arquivada") + "</span>" : "";
      return '<li class="ca-rule"><span class="ca-rule__n">' + (k + 1) + '</span><button type="button" class="lrow en-row" data-rule="' + r.id + '"' + current(r.id) + '><span class="lrow__body"><span class="lrow__title d-block">' + (r.label ? esc(r.label) + (r.when[1] && r.when[1][0] === "sign" ? t(", money in", ", entrada") : "") : r.when.map(cond).join(" · ")) + " → " + chip(c, "", c.archived ? " ca-chip--off" : "") + flag +
        '</span><span class="lrow__meta d-block">' + txn(r.n) + (r.closed ? " · " + r.closed + t(" in closed months", " em meses fechados") : "") + '</span></span></button><span class="ca-rule__move"><button type="button" class="icon-btn" data-up="' + k + '" aria-label="' + t("Move up", "Subir") + '"' + (k ? "" : " disabled") + '>↑</button><button type="button" class="icon-btn" data-down="' + k + '" aria-label="' + t("Move down", "Descer") + '"' + (k < RULES.length - 1 ? "" : " disabled") + ">↓</button></span></li>";
    }).join("");
    return tabs + '<p class="small muted">' + t("Rules run in this order. For the category, the first one that matches wins. A category you chose yourself is never changed by a rule.", "As regras rodam nesta ordem. Para a categoria, vale a primeira que combina. Uma categoria que você mesmo escolheu nunca é mudada por uma regra.") + "</p>" +
      section(t("First, flows", "Primeiro, fluxos"), flows) + section(t("Then, categories", "Depois, categorias"), list) +
      '<p class="en-foot">' + t("A rule is made from a transaction: choose its category, and keep the rule it offers.", "Uma regra nasce de uma transação: escolha a categoria e mantenha a regra que ela oferece.") + "</p>";
  }
  function ruleForm() {
    var d = ui.d, r = rule(ui.id), c = cat(d.cat), changed = d.cat !== r.cat || d.above;
    var when = '<div class="ca-conds">' + '<div class="ca-cond-row"><span class="ca-cond-k">' + t("Payee is", "Favorecido é") + "</span>" + input("cp", d.cp, "", ' aria-label="' + t("Payee", "Favorecido") + '"') + "</div>" +
      (d.above ? '<div class="ca-cond-row"><span class="ca-cond-k">' + t("Amount above", "Valor acima de") + '</span><span class="en-amount d-block"><span class="en-amount__cur" aria-hidden="true" style="height:48px">€</span>' + input("above", d.above, "", ' inputmode="decimal" aria-label="' + t("Amount above", "Valor acima de") + '" style="height:48px;font-size:18px"') + '</span><button type="button" class="icon-btn" data-do="no-above" aria-label="' + t("Remove", "Remover") + '">✕</button></div>' +
        note(t("Amounts match transactions in EUR only.", "Valores combinam só com transações em EUR.")) : "") +
      '<p class="en-foot"><button type="button" class="mo-act" data-do="add-cond">' + t("Add a condition", "Adicionar condição") + "</button> " + t("account · amount · money in or out · description · account number · day of the month", "conta · valor · entrada ou saída · descrição · número da conta · dia do mês") + "</p></div>";
    var fromOpt = ALT === "b" ? radios("from", d.from, [["all", t("All your history", "Todo o seu histórico"), t("The rule says what these payments are", "A regra diz o que esses pagamentos são")], ["dec", t("From 1 December on", "A partir de 1º de dezembro"), t("Earlier ones keep what they had", "Os anteriores ficam como estavam")]], t("Applies to", "Vale para")) : "";
    var effect = "";
    if (changed) {
      var moved = TXS.filter(function (x) { return x.as && x.as.rule === "r9" && (!d.above || -x.amount > (parse(d.above) || 0)); });
      var lim = parse(d.above) || 0, closed = !d.above ? 27 : lim <= 1500 ? 8 : lim <= 3000 ? 2 : 0, over = Math.round(4130 * closed / 8);
      var dec = moved.length, all = dec + closed, a = now();
      var b = compute(TXS.map(function (x) { return moved.indexOf(x) > -1 ? Object.assign({}, x, { item: coveredBy(d.cat) }) : x; }), ITEMS);
      var decRows = [[t("Transport envelope", "Envelope Transporte"), change(a.by.transport.used, b.by.transport.used)], [t("Eating out envelope", "Envelope Comer fora"), change(a.by.eating.used, b.by.eating.used)], [t("Free now", "Livre agora"), change(a.free, b.free)]];
      var frozen = ALT === "c" || (ALT === "b" && d.from === "dec");
      effect = frozen ? fx(t("What saving changes", "O que salvar muda"), '<p class="ca-big-n">' + t(txn(dec) + " change from Transport to " + esc(c.name) + ", in December", txn(dec) + " mudam de Transporte para " + esc(c.name) + ", em dezembro") + "</p>" + sums(decRows),
        !closed ? "" : ALT === "c" ? t(closed + " in October and November keep Transport: closed months are frozen. If the rule is wrong for them too, change those by hand.", closed + " em outubro e novembro continuam Transporte: meses fechados ficam congelados. Se a regra também vale para elas, mude à mão.") : t(closed + " earlier ones keep Transport. The rule shows “from 1 Dec”.", closed + " anteriores continuam Transporte. A regra mostra “a partir de 1º dez”."))
        : fx(t("What saving changes", "O que salvar muda"), '<p class="ca-big-n">' + t(txn(all) + " change from Transport to " + esc(c.name), txn(all) + " mudam de Transporte para " + esc(c.name)) + "</p>" +
          (closed ? '<p class="ca-closed">' + mark("diamond", 10) + t(closed + " of them in closed months: October and November.", closed + " delas em meses fechados: outubro e novembro.") + "</p>" : "") +
          sums((closed ? [[t("November · Eating out envelope", "Novembro · Envelope Comer fora"), t("over by ", "estoura em ") + eur(over)], [t("Carried into December", "Trazido para dezembro"), change(E.CARRIED, E.CARRIED - over)]] : []).concat(decRows)),
          t("Eating out is covered by the envelope Eating out, so those months' results change. The rest only regroups.", "Comer fora é coberto pelo envelope Comer fora, então o resultado desses meses muda. O resto só se reagrupa."));
    } else effect = fx(t("What saving changes", "O que salvar muda"), "", t("Nothing yet. Change the rule to see what moves.", "Nada ainda. Mude a regra para ver o que muda."));
    return '<form class="en-form" novalidate>' + head(t("Rule " + (RULES.indexOf(r) + 1), "Regra " + (RULES.indexOf(r) + 1)), t("Edit rule", "Editar regra")) +
      '<p class="field__label">' + t("When", "Quando") + "</p>" + when +
      field("cat", t("Then the category is", "Então a categoria é"), select("cat", catOptions(d.cat, "expense"))) +
      (changed ? check("rest", d.rest, t("Keep the other Lumo Rides payments as Transport", "Manter os outros pagamentos para Lumo Rides como Transporte") + '<span class="field__hint d-block">' + t("Adds “Lumo Rides → Transport” just below.", "Adiciona “Lumo Rides → Transporte” logo abaixo.") + "</span>") : "") +
      fromOpt + '<div id="fx" aria-live="polite">' + effect + "</div>" +
      acts(btn("submit", t("Save rule", "Salvar regra")) + btn("rule-delete", t("Delete rule", "Apagar regra"), "ghost")) + "</form>";
  }

  /* ----------------------------------------------------- screen: review */
  function groups() {
    var g = {};
    TXS.filter(function (x) { return !x.gone && x.flow === "expense" && !K.counted(x); }).forEach(function (x) {
      var k = x.cp || x.name;
      (g[k] = g[k] || { cp: k, txs: [], as: x.as }).txs.push(x);
    });
    return Object.keys(g).map(function (k) { return g[k]; }).sort(function (a, b) { return b.txs.length - a.txs.length; });
  }
  function groupRow(gr) {
    var sum = gr.txs.reduce(function (s, x) { return s + x.amount; }, 0), c = gr.as && cat(gr.as.cat), last = gr.txs.reduce(function (m, x) { return x.date > m ? x.date : m; }, "");
    var title = gr.txs.length > 1 ? t(gr.txs.length + " payments to " + esc(gr.cp), gr.txs.length + " pagamentos para " + esc(gr.cp)) : t("1 payment to " + esc(gr.cp), "1 pagamento para " + esc(gr.cp));
    return row('data-group="' + esc(gr.cp) + '"' + current(gr.cp), c ? mark(markOf(c), 16) : mark("ring", 16, "var(--ink-3)"), title + (c ? " · " + chip(c, "", " ca-chip--ask").replace("</span><", "?</span><") : " — " + t("what are they?", "o que são?")),
      eur(sum) + t(" in all · last ", " no total · último em ") + day(last), "");
  }
  function reviewHTML() {
    var gs = groups(), u = '<section><div class="section-title"><h2>' + t("Uncategorised", "Sem categoria") + '</h2><span class="badge">' + gs.length + "</span></div>" +
      '<p class="small muted" style="margin-bottom:8px">' + t("Grouped by payee. One answer covers the group. Nothing waits on these: an uncategorised payment already counts in the month.", "Agrupados por favorecido. Uma resposta vale para o grupo. Nada espera por isso: um pagamento sem categoria já conta no mês.") + "</p>" +
      '<div class="card card--flush"><ul class="list">' + gs.map(groupRow).join("") + "</ul></div></section>";
    var transfers = '<section><div class="section-title"><h2>' + t("Between your accounts?", "Entre suas contas?") + '</h2><span class="badge">1</span></div><div class="card card--flush"><ul class="list">' +
      line(mark("bar", 16), t("Checking −€500.00 and Other bank +€500.00", "Conta corrente −€ 500,00 e Outro banco +€ 500,00"), t("A pair to confirm. Its card belongs to the design of spec 03.", "Um par a confirmar. O cartão dele é do design da spec 03."), "", " en-off") + "</ul></div></section>";
    if (ALT === "b") return transfers + banner(t("Uncategorised payments are no longer asked here. They have their own screen: <a href=\"review.html?alt=b&amp;screen=1\">Categorise</a>, from Transactions.", "Pagamentos sem categoria não são mais perguntados aqui. Eles têm uma tela própria: <a href=\"review.html?alt=b&amp;screen=1\">Categorizar</a>, a partir de Transações.")) +
      (new URLSearchParams(location.search).get("screen") ? '<p class="overline" style="margin-top:24px">' + t("The Categorise screen", "A tela Categorizar") + "</p>" + u : "");
    if (ALT === "c") return transfers + note(t("Uncategorised payments aren't asked anywhere. Transactions has the filter “Uncategorised” for when you want to.", "Pagamentos sem categoria não são perguntados em lugar nenhum. Transações tem o filtro “Sem categoria” para quando você quiser.")) +
      '<p class="en-foot"><a href="filter.html">' + t("Transactions · Uncategorised", "Transações · Sem categoria") + "</a></p>";
    return transfers + u;
  }
  function groupForm() {
    var gr = groups().filter(function (g) { return g.cp === ui.id; })[0], d = ui.d, c = d.cat !== "none" && cat(d.cat), k = gr.txs.length + (K.past[gr.cp] || 0);
    return '<form class="en-form" novalidate>' + head(t("Uncategorised", "Sem categoria"), esc(gr.cp)) +
      '<div class="card card--flush"><ul class="list">' + gr.txs.map(function (x) { return line(mark(shapeOf(x), 14), esc(x.name), day(x.date) + " · " + esc(acc(x.acc).name), amt(x)); }).join("") + "</ul></div>" +
      (gr.as ? note(why(gr.txs[0])) : "") +
      field("cat", t("What are they?", "O que são?"), select("cat", catOptions(d.cat, "expense", t("Choose…", "Escolha…")))) +
      (c ? check("keep", d.keep, t("From now on, payments to ", "De agora em diante, pagamentos para ") + "<b>" + esc(gr.cp) + "</b>" + t(" are ", " são ") + "<b>" + esc(c.name) + "</b>." +
        '<span class="field__hint d-block">' + t("These " + gr.txs.length + " get it as your choice. " + (k > gr.txs.length ? txn(k - gr.txs.length) + " earlier change too." : "No other transaction matches."), "Estes " + gr.txs.length + " recebem como escolha sua. " + (k > gr.txs.length ? txn(k - gr.txs.length) + " anteriores mudam também." : "Nenhuma outra transação combina.")) + "</span>") : "") +
      acts(btn("submit", t("Save", "Salvar"), "", c ? "" : " disabled") + btn("close", t("Not now", "Agora não"), "ghost")) + "</form>";
  }

  /* ------------------------------------------------------- screen: plan */
  function planHTML() {
    function sec(k, title) {
      return section(title, ITEMS.filter(function (i) { return i.kind === k; }).map(function (i) {
        var cv = (K.covers[i.id] || []).map(function (id) { return chip(cat(id)); }).join(" ");
        return row('data-item="' + i.id + '"' + current(i.id), mark(k === "fixed" ? "square" : "triangle"), esc(i.name), cv || '<span class="muted">' + t("No category", "Sem categoria") + "</span>", '<span class="amount">' + eur(i.amount) + "</span>");
      }).join(""));
    }
    return note(t("Each item may cover categories: a payment with one of them counts against it, unless you link it by hand to another item.", "Cada item pode cobrir categorias: um pagamento com uma delas conta nele, a menos que você o ligue à mão a outro item.")) + sec("variable", t("Variable", "Variáveis")) + sec("fixed", t("Fixed", "Fixos"));
  }
  function itemForm() {
    var d = ui.d, i = item(ui.id), err = "", warn = "";
    if (d.adding) {
      var other = coveredBy(d.adding);
      if (other && other !== i.id) {
        if (ALT === "b") warn = t(cat(d.adding).name + " is also covered by " + item(other).name + ", which comes first in the plan: its payments keep counting there.", cat(d.adding).name + " também é coberta por " + item(other).name + ", que vem antes no plano: os pagamentos continuam contando lá.");
        else err = t(cat(d.adding).name + " is already covered by " + item(other).name + ". A category counts against one item at most: take it out of " + item(other).name + " first.", cat(d.adding).name + " já é coberta por " + item(other).name + ". Uma categoria conta em um item no máximo: tire de " + item(other).name + " antes.");
      }
    }
    var list = d.covers.concat(d.adding && !err ? [d.adding] : []);
    return '<form class="en-form" novalidate>' + head(i.kind === "fixed" ? t("Fixed item", "Item fixo") : "Envelope", esc(i.name)) +
      field("amount", t("Amount a month", "Valor por mês"), '<span class="en-amount d-block"><span class="en-amount__cur" aria-hidden="true">€</span>' + input("amount", typed(i.amount), "", ' inputmode="decimal"') + "</span>") +
      '<div class="field"><p class="field__label">' + t("Categories it covers", "Categorias que cobre") + '</p><div class="ca-covers">' + list.map(function (id) { return '<span class="ca-cover">' + chip(cat(id)) + '<button type="button" class="icon-btn" data-uncover="' + id + '" aria-label="' + t("Remove ", "Remover ") + esc(cat(id).name) + '">✕</button></span>'; }).join("") + "</div>" +
      select("cover", option(d.adding && err ? d.adding : "", "", t("Add a category…", "Adicionar categoria…")) + catOptions(d.adding && err ? d.adding : "", "expense"), err ? ' aria-invalid="true"' : "").replace(err ? 'class="input"' : "\u0000", 'class="input input--error"') +
      (err ? '<span class="field__error">' + err + "</span>" : warn ? '<span class="field__hint ca-warn">' + warn + "</span>" : '<span class="field__hint">' + t("Covering a parent covers its children. Past months keep the coverage they had.", "Cobrir uma mãe cobre as filhas. Os meses passados mantêm a cobertura que tinham.") + "</span>") + "</div>" +
      (start === "item" && ALT === "b" ? field("defcat", t("Category for what you link to it by hand (optional)", "Categoria para o que você ligar a ele à mão (opcional)"), select("defcat", catOptions(d.defcat, "expense", t("None", "Nenhuma"))),
        t("A transaction linked to this item that has no category gets this one, marked “from the plan”. A category you choose wins.", "Uma transação ligada a este item sem categoria recebe esta, marcada “pelo plano”. Uma categoria que você escolher vale mais.")) : "") +
      (start === "item" && ALT !== "b" ? note(t("Linking a payment to this item by hand leaves its category as it is.", "Ligar um pagamento a este item à mão deixa a categoria como está.")) : "") +
      acts(btn("submit", t("Save changes", "Salvar alterações"), "", err ? " disabled" : "")) + "</form>";
  }

  /* ------------------------------------------------ screen: unplanned */
  function unplannedHTML() {
    var by = {}, none = { n: 0, sum: 0 }, total = 0;
    TXS.filter(function (x) { return !x.gone && x.date >= E.START && x.flow === "expense" && !item(x.item); }).forEach(function (x) {
      var c = K.counted(x), top = c ? (cat(c).parent || c) : null, b = top ? (by[top] = by[top] || { n: 0, sum: 0 }) : none;
      b.n++; b.sum -= x.amount; total -= x.amount;
    });
    var rows = Object.keys(by).sort(function (a, b) { return by[b].sum - by[a].sum; }).map(function (id) {
      return '<li><a class="lrow en-row" href="transactions.html?f=' + id + '"><span class="lrow__lead">' + mark(markOf(cat(id))) + '</span><span class="lrow__body"><span class="lrow__title d-block">' + esc(cat(id).name) + '</span><span class="lrow__meta d-block">' + pay(by[id].n) + '</span></span><span class="lrow__trail"><span class="amount">' + eur(-by[id].sum) + "</span></span></a></li>";
    }).join("") + (none.n ? '<li><a class="lrow en-row" href="filter.html"><span class="lrow__lead">' + mark("ring", 16, "var(--ink-3)") + '</span><span class="lrow__body"><span class="lrow__title d-block">' + t("Uncategorised", "Sem categoria") + '</span><span class="lrow__meta d-block">' + pay(none.n) + '</span></span><span class="lrow__trail"><span class="amount">' + eur(-none.sum) + "</span></span></a></li>" : "");
    return '<section class="card"><p class="overline">' + t("Unplanned so far", "Não planejado até agora") + '</p><p class="mo-detail__fig amount">' + eur(-total) + '</p><p class="mo-detail__why" style="margin:0">' +
      t("What no plan item covers, by category. A category that comes back every month may deserve an envelope.", "O que nenhum item do plano cobre, por categoria. Uma categoria que volta todo mês talvez mereça um envelope.") + "</p></section>" + section(t("By category", "Por categoria"), rows);
  }

  /* --------------------------------------------------------------- draw */
  var PANELS = { tx: txDetail, pick: picker, offer: offer, split: splitter, "new-tx": txForm, cat: catForm, "cat-new": catForm, merge: mergeForm, remove: removeForm, "delete": deleteForm, defaults: defaultsForm, rule: ruleForm, group: groupForm, item: itemForm };
  var MAIN = { transactions: transactionsHTML, categories: categoriesHTML, rules: rulesHTML, review: reviewHTML, plan: planHTML, unplanned: unplannedHTML };
  function idle() {
    var say = { transactions: t("Choose a transaction to see its category, and why it has it.", "Escolha uma transação para ver a categoria, e por que ela tem essa."),
      categories: t("Choose a category to rename, move, merge or archive it.", "Escolha uma categoria para renomear, mover, juntar ou arquivar."),
      rules: t("Choose a rule to change it. Before it saves, you see what it changes in the past.", "Escolha uma regra para mudar. Antes de salvar, você vê o que ela muda no passado."),
      review: t("Choose a group to answer it.", "Escolha um grupo para responder."), plan: t("Choose an item to change the categories it covers.", "Escolha um item para mudar as categorias que ele cobre."),
      unplanned: t("Each line opens its transactions.", "Cada linha abre as transações.") }[view];
    if (view === "transactions") return '<p class="overline">' + t("Uncategorised", "Sem categoria") + '</p><p class="mo-detail__fig">' + uncategorised() + '</p><p class="mo-detail__why" style="margin:0">' + say + "</p>";
    return '<p class="small muted">' + say + "</p>";
  }
  function box() { return beside() ? aside : sheet.querySelector(".mo-sheet-body"); }
  function draw(focus) {
    var open = !!ui.mode && !beside();
    main.innerHTML = MAIN[view]();
    aside.innerHTML = !beside() ? "" : ui.mode ? PANELS[ui.mode]() : '<div class="en-pad">' + idle() + "</div>";
    sheet.querySelector(".mo-sheet-body").innerHTML = open ? PANELS[ui.mode]() : "";
    sheet.classList.toggle("is-open", open);
    document.documentElement.classList.toggle("en-open", open);
    document.querySelector(".app").inert = open;
    if (!focus || !ui.mode) return;
    var f = focus === "field" ? box().querySelector(".input") : box().querySelector("[data-do='close']");
    if (f) f.focus();
  }
  function redrawPanel() { var b = box(), y = b.scrollTop; b.innerHTML = PANELS[ui.mode](); b.scrollTop = y; }
  function toast(text, back) {
    undo = back || null;
    document.querySelector(".en-toast").innerHTML = "<span>" + text + "</span>" + (back ? '<button class="mo-act" type="button" data-do="undo">' + t("Undo", "Desfazer") + "</button>" : "");
    document.documentElement.classList.add("en-toasting");
  }
  function hush() { document.querySelector(".en-toast").innerHTML = ""; document.documentElement.classList.remove("en-toasting"); }
  function snapshot() {
    var txs = TXS.map(function (x) { return Object.assign({}, x); }), rules = RULES.slice(), cats = CATS.map(function (c) { return Object.assign({}, c); }), covers = JSON.stringify(K.covers);
    return function () { TXS = txs; E.txs = txs; RULES = rules; K.rules = rules; CATS.length = 0; cats.forEach(function (c) { CATS.push(c); }); var cv = JSON.parse(covers); Object.keys(K.covers).forEach(function (k) { delete K.covers[k]; }); Object.assign(K.covers, cv); };
  }

  /* ------------------------------------------------------------- actions */
  function open(mode, id, over) {
    var d = null, c, r, i;
    if (mode === "offer") d = { cat: null, keep: true, edit: false, cond: condFor(tx(id)) };
    if (mode === "new-tx") d = { dir: "out", amount: typed(1480), name: t("Fruit stall", "Banca de frutas"), cat: "groceries", what: "groceries", over: false, date: TODAY, acc: "cash" };
    if (mode === "cat") { c = cat(id); d = { name: c.name, kind: c.kind, parent: c.parent || "", shape: c.shape }; }
    if (mode === "cat-new") d = { name: "", kind: kind, parent: "", shape: "half" };
    if (mode === "merge") d = { to: CATS.filter(function (x) { return x.kind === cat(id).kind && x.id !== id && !x.archived && x.id !== cat(id).parent; })[0].id };
    if (mode === "remove") d = { how: "archive" };
    if (mode === "defaults") d = {};
    if (mode === "rule") { r = rule(id); d = { cp: r.when[0][1], above: "", cat: r.cat, rest: true, from: "all" }; }
    if (mode === "group") d = { cat: "none", keep: true };
    if (mode === "item") { i = item(id); d = { covers: (K.covers[id] || []).slice(), adding: "", defcat: id === "eating" ? "eating" : "none" }; }
    if (mode === "split") d = { parts: [{ cat: "groceries", amount: typed(1640) }, { cat: "home", amount: typed(700) }] };
    if (over) Object.assign(d || {}, over);
    ui = { mode: mode, id: id || null, d: d, q: "" };
  }
  function shut() { ui = { mode: null }; }
  function setCat(x, catId, keep) {
    var back = snapshot();
    var y = Object.assign({}, x, { as: catId ? { cat: catId, src: "user" } : null });
    TXS = swap(TXS, x, y); E.txs = TXS;
    var more = 0;
    if (keep && catId) {
      var w = condFor(x), r = { id: "r" + (++ids + 20), when: [w], cat: catId, n: (K.past[x.cp] || 0) + 1, closed: K.past[x.cp] || 0 };
      RULES = RULES.concat([r]); K.rules = RULES;
      TXS = TXS.map(function (z) { if (z !== y && z.cp && z.cp === x.cp && (!z.as || z.as.src !== "user")) { more++; return Object.assign({}, z, { as: { cat: catId, src: "rule", rule: r.id } }); } return z; }); E.txs = TXS;
      more += K.past[x.cp] || 0;
    }
    return { back: back, more: more, y: y };
  }
  function save() {
    var d = ui.d, back, res, x;
    if (ui.mode === "offer") {
      x = tx(ui.id);
      res = setCat(x, d.cat, d.keep);
      toast(t("Saved as " + cat(d.cat).name + ".", "Salva como " + cat(d.cat).name + ".") + (d.keep ? " " + t("Rule kept: " + txn(res.more) + " also changed.", "Regra mantida: " + txn(res.more) + " também mudaram.") : ""), res.back);
      open("tx", x.id);
    } else if (ui.mode === "group") {
      var gr = groups().filter(function (g) { return g.cp === ui.id; })[0];
      back = snapshot();
      gr.txs.forEach(function (z) { TXS = swap(TXS, z, Object.assign({}, z, { as: { cat: d.cat, src: "user" } })); });
      E.txs = TXS;
      if (d.keep) { RULES = RULES.concat([{ id: "r" + (++ids + 20), when: [["cp", gr.cp]], cat: d.cat, n: gr.txs.length + (K.past[gr.cp] || 0), closed: K.past[gr.cp] || 0 }]); K.rules = RULES; }
      toast(t(pay(gr.txs.length) + " to " + gr.cp + " are " + cat(d.cat).name + ".", pay(gr.txs.length) + " para " + gr.cp + " agora são " + cat(d.cat).name + ".") + (d.keep ? " " + t("Rule kept.", "Regra mantida.") : ""), back);
      shut();
    } else if (ui.mode === "new-tx") {
      back = snapshot();
      x = { id: "n" + (++ids), date: d.date, name: d.name, acc: d.acc, amount: (parse(d.amount) || 0) * (d.dir === "out" ? -1 : 1), item: derived(d), history: [],
        flow: d.cat === "transfer" || d.what === "transfer" ? "transfer" : d.dir === "out" ? "expense" : "income", as: d.cat !== "none" && d.cat !== "transfer" ? { cat: d.cat, src: "user" } : null };
      TXS = TXS.concat([x]); E.txs = TXS;
      toast(t("Added.", "Adicionada.") + " " + t("Free now: ", "Livre agora: ") + eur(now().free) + ".", back);
      shut();
    } else if (ui.mode === "cat" || ui.mode === "cat-new") {
      back = snapshot();
      if (!d.name.trim()) { ui.err = { name: t("Give it a name.", "Dê um nome.") }; return draw("field"); }
      if (CATS.some(function (c) { return c.id !== ui.id && c.name.toLowerCase() === d.name.trim().toLowerCase() && (c.parent || "") === d.parent; })) { ui.err = { name: t("There is already a category with this name here.", "Já existe uma categoria com este nome aqui.") }; return draw("field"); }
      ui.err = null;
      if (ui.mode === "cat") { var c = cat(ui.id); Object.assign(c, { name: d.name.trim(), parent: d.parent || null, shape: d.parent ? null : d.shape }); toast(t("Saved. Every month regroups.", "Salvo. Todos os meses se reagrupam."), back); open("cat", c.id); }
      else { CATS.push({ id: "u" + (++ids), kind: d.kind, name: d.name.trim(), parent: d.parent || null, shape: d.parent ? null : d.shape, n: 0, archived: false }); kind = d.kind; toast(t("Category added.", "Categoria adicionada."), back); shut(); }
    } else if (ui.mode === "merge") {
      back = snapshot(); x = cat(ui.id);
      cat(d.to).n += x.n; x.archived = true; x.n = 0;
      RULES.forEach(function (r) { if (r.cat === x.id) r.cat = d.to; });
      toast(t(x.name + " merged into " + cat(d.to).name + ".", x.name + " juntada em " + cat(d.to).name + "."), back); shut();
    } else if (ui.mode === "remove") {
      back = snapshot(); x = cat(ui.id);
      if (d.how === "delete") { CATS.splice(CATS.indexOf(x), 1); toast(t("Deleted. Its transactions are uncategorised.", "Apagada. As transações ficaram sem categoria."), back); }
      else { x.archived = true; toast(t("Archived.", "Arquivada."), back); }
      shut();
    } else if (ui.mode === "delete") {
      back = snapshot(); CATS.splice(CATS.indexOf(cat(ui.id)), 1); toast(t("Deleted.", "Apagada."), back); shut();
    } else if (ui.mode === "defaults") {
      back = snapshot();
      K.spare.forEach(function (s) { if (d[s.key]) { s.added = true; CATS.push({ id: s.key, kind: s.kind, name: s.name, parent: null, shape: "ring", n: 0, def: true }); } });
      toast(t("Added.", "Adicionadas."), back); shut();
    } else if (ui.mode === "rule") {
      toast(t("Rule saved. The history was worked out again.", "Regra salva. O histórico foi recalculado de novo."), snapshot()); shut();
    } else if (ui.mode === "item") {
      back = snapshot(); K.covers[ui.id] = d.covers.concat(d.adding ? [d.adding] : []);
      toast(t("Saved. Payments with these categories count against " + item(ui.id).name + ".", "Salvo. Pagamentos com estas categorias contam em " + item(ui.id).name + "."), back); shut();
    } else if (ui.mode === "split") {
      toast(t("Split saved. The record is still one transaction.", "Divisão salva. O registro continua uma transação só."), snapshot()); open("tx", ui.id);
    }
    draw();
  }
  function act(k, el) {
    var x;
    if (k === "close") { shut(); return draw(); }
    if (k === "undo") { undo(); hush(); shut(); return draw(); }
    hush();
    if (k === "pick") { open("pick", ui.id); return draw("field"); }
    if (k === "back-pick") { open("pick", ui.id); return draw("field"); }
    if (k === "yes") {
      x = tx(ui.id);
      var r = setCat(x, x.as.cat, false);
      toast(t("Kept as " + cat(x.as.cat).name + ", chosen by you.", "Mantida como " + cat(x.as.cat).name + ", escolhida por você."), r.back);
      open("tx", x.id); return draw();
    }
    if (k === "split") { open("split", ui.id); return draw("panel"); }
    if (k === "add-part") { ui.d.parts.push({ cat: "none", amount: "" }); return redrawPanel(); }
    if (k === "edit-cond") { ui.d.edit = true; return redrawPanel(); }
    if (k === "override") { ui.d.over = true; ui.d.what = derived(Object.assign({}, ui.d, { over: false })) || "none"; return redrawPanel(); }
    if (k === "select") { selecting = !selecting; picked = []; shut(); return draw(); }
    if (k === "bulk-pick") { open("pick", null, null); ui.bulk = picked.slice(); return draw("field"); }
    if (k === "new") { open("new-tx"); return draw("field"); }
    if (k === "cat-new" || k === "defaults") { open(k); return draw("field"); }
    if (k === "merge" || k === "remove" || k === "delete") { open(k, ui.id); return draw("panel"); }
    if (k === "cat-back") { open("cat", ui.id); return draw("panel"); }
    if (k === "archived") { showArchived = !showArchived; return draw(); }
    if (k === "all-defaults" || k === "first-done") { start = ""; toast(t("Categories created. Change any of them.", "Categorias criadas. Mude qualquer uma.")); return draw(); }
    if (k === "first-none") { location.href = "first.html?alt=b&lang=" + E.lang; return; }
    if (k === "add-cond") { ui.d.above = typed(1500); return redrawPanel(); }
    if (k === "no-above") { ui.d.above = ""; return redrawPanel(); }
    if (k === "rule-delete") { toast(t("Rule deleted. What it set was worked out again; your own choices stay.", "Regra apagada. O que ela definia foi recalculado; suas escolhas ficam."), snapshot()); shut(); return draw(); }
    if (k === "save-saving") { toast(t("Saved. It is still a saving in the month.", "Salvo. Continua poupança no mês.")); return draw(); }
  }
  function choose(id) {
    if (ui.bulk) {
      var back = snapshot(), k = ui.bulk.length;
      ui.bulk.forEach(function (i) { var x = tx(i); TXS = swap(TXS, x, Object.assign({}, x, { as: id === "none" ? null : { cat: id, src: "user" } })); });
      E.txs = TXS; selecting = false; picked = [];
      toast(id === "none" ? t(txn(k) + " uncategorised.", txn(k) + " sem categoria.") : t(txn(k) + " are " + cat(id).name + ".", txn(k) + " agora são " + cat(id).name + "."), back);
      shut(); return draw();
    }
    var x = tx(ui.id);
    if (id === "none") { var r = setCat(x, null); toast(t("Uncategorised. Rules and suggestions may apply again.", "Sem categoria. Regras e sugestões podem valer de novo."), r.back); open("tx", x.id); return draw(); }
    open("offer", x.id, { cat: id });
    draw("panel");
  }

  /* The state a page opens in */
  var STARTS = {
    detail: function () { open("tx", "market2"); },
    suggested: function () { open("tx", "greengrocer"); },
    auto: function () { open("tx", "restaurant"); },
    pick: function () { open("pick", "bookshop"); },
    offer: function () { open("offer", "bookshop", { cat: "leisure" }); },
    bulk: function () { selecting = true; picked = TXS.filter(function (x) { return x.cp === t("Corner Kiosk", "Quiosque da Esquina"); }).map(function (x) { return x.id; }); open("pick"); ui.bulk = picked.slice(); },
    filter: function () { filter = "none"; },
    inert: function () { open("tx", "moved"); },
    saving: function () { open("tx", "saving"); },
    split: function () { if (ALT === "b") open("split", "market"); else open("tx", "market"); },
    "new": function () { open("new-tx"); },
    cat: function () { open("cat", "groceries"); },
    "cat-new": function () { open("cat-new", null, { name: t("Pets", "Animais") }); },
    defaults: function () { open("defaults"); },
    merge: function () { open("merge", "electronics", { to: "shopping" }); },
    remove: function () { open("remove", "education"); },
    "delete": function () { open("delete", "pets"); },
    rule: function () { open("rule", "r9", { above: typed(1500), cat: "eating" }); },
    group: function () { open("group", t("Corner Kiosk", "Quiosque da Esquina"), { cat: "eating" }); },
    item: function () { open("item", "eating"); },
    conflict: function () { open("item", "eating", { adding: "groceries" }); }
  };

  /* ---------------------------------------------------- the page around */
  var NOTES = {
    transactions: [
      t("The chip after each line is its category: “auto” when a suggestion was accepted on its own, “rule” when a rule set it, nothing when you chose it. A question mark is a suggestion still asked: it doesn't count yet.", "O chip em cada linha é a categoria: “auto” quando uma sugestão foi aceita sozinha, “regra” quando uma regra definiu, nada quando você escolheu. Um ponto de interrogação é uma sugestão ainda perguntada: não conta ainda."),
      t("The shape on the left is still the line of the month it counts in (■ fixed, ▲ envelope, ◔ not in the plan). The category says where the money went; the plan says what it was set aside for.", "A forma à esquerda continua sendo a linha do mês em que conta (■ fixo, ▲ envelope, ◔ fora do plano). A categoria diz para onde o dinheiro foi; o plano diz para o que ele foi separado."),
      t("Transfers, savings and ignored ones have no chip: a category can't explain them (spec 05).", "Transferências, poupanças e ignoradas não têm chip: uma categoria não as explica (spec 05)."),
      t("“Select” in the top bar categorises several at once.", "“Selecionar” na barra de cima categoriza várias de uma vez.")],
    categories: [
      t("Categories and Rules live in Settings, as two tabs of one place. Settings gains a line for each.", "Categorias e Regras ficam em Ajustes, como duas abas de um lugar. Ajustes ganha uma linha para cada."),
      t("The mark is a shape of the matrix, and the shape brings its colour, as everywhere in direction B. A child takes its parent's mark. Red (◆) is left out: it means a bad figure.", "A marca é uma forma da matriz, e a forma traz sua cor, como em toda a direção B. Uma filha usa a marca da mãe. O vermelho (◆) fica de fora: ele significa um número ruim."),
      t("Each line says how much it is used: transactions, rules, the plan item that covers it. That is what archive and merge protect.", "Cada linha diz o quanto é usada: transações, regras, o item do plano que a cobre. É isso que arquivar e juntar protegem.")],
    rules: [
      t("Rules that set a flow run first and are listed greyed: they belong to spec 03.", "Regras que definem um fluxo rodam primeiro e aparecem em cinza: são da spec 03."),
      t("A rule is born from a choice by hand (the offer after you pick a category) or from the review queue. There is no blank “new rule” form in this design.", "Uma regra nasce de uma escolha à mão (a oferta depois que você escolhe uma categoria) ou da fila de revisão. Não há formulário em branco de “nova regra” neste design."),
      t("A rule whose category is archived is flagged: it keeps working until edited.", "Uma regra cuja categoria está arquivada fica marcada: continua funcionando até ser editada.")],
    review: [
      t("The queue keeps two counts: transfers to confirm and payments without a category. Category questions never block anything.", "A fila tem duas contagens: transferências a confirmar e pagamentos sem categoria. Perguntas de categoria nunca bloqueiam nada."),
      t("A group with a weak suggestion shows it with a question mark; the answer is yours, and the rule is offered, checked.", "Um grupo com sugestão fraca mostra com ponto de interrogação; a resposta é sua, e a regra é oferecida, marcada.")],
    plan: [
      t("An item may cover categories. A category is covered by one item at most per month, so no payment counts twice.", "Um item pode cobrir categorias. Uma categoria é coberta por no máximo um item por mês, então nenhum pagamento conta duas vezes."),
      t("Precedence for the plan: a link you made by hand, then a rule, then the category's item.", "Precedência no plano: uma ligação que você fez à mão, depois uma regra, depois o item da categoria.")],
    unplanned: [
      t("The month's Unplanned line opens here, grouped by category: where “what should I plan for?” gets answered.", "A linha Não planejado do mês abre aqui, agrupada por categoria: é onde se responde “para o que devo planejar?”."),
      t("A parent's total includes its children. Uncategorised is its own bucket, never hidden.", "O total de uma mãe inclui as filhas. Sem categoria é um grupo próprio, nunca escondido.")]
  };
  var NAV = { transactions: "transactions", categories: "settings", rules: "settings", review: "review", plan: "month", unplanned: "month" };
  function frame() {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "../month/month.html", transactions: "transactions.html", review: "review.html", accounts: "../entry/accounts.html", settings: "categories.html" };
    var screen = new URLSearchParams(location.search).get("screen");
    var word = { categories: t("Categories", "Categorias"), rules: t("Rules", "Regras"), plan: t("Plan", "Plano"), unplanned: t("Unplanned", "Não planejado"), review: view === "review" && screen ? t("Categorise", "Categorizar") : names.review, transactions: names.transactions }[view];
    var title = document.querySelector(".topbar__title");
    document.documentElement.lang = t("en", "pt-BR");
    document.title = "Rahvo · " + word;
    title.innerHTML = '<span class="sr-only">' + word + "</span>" + DM.svg(word.normalize("NFD").replace(/[̀-ͯ]/g, "").toUpperCase(), { shape: "perglyph", glyphShapes: ["square", "circle", "diamond", "triangle"], height: "1em" });
    Object.keys(names).forEach(function (k) {
      var a = document.querySelector(".nav__item--" + k);
      a.setAttribute("href", to[k]);
      a.lastElementChild.textContent = names[k];
      if (k === NAV[view]) a.setAttribute("aria-current", "page"); else a.removeAttribute("aria-current");
    });
    document.querySelector(".nav").setAttribute("aria-label", t("Main", "Principal"));
    document.querySelector(".nav__logo").setAttribute("href", to.month);
    var gear = document.querySelector(".topbar__settings");
    if (gear) gear.outerHTML = '<a class="mo-account" href="categories.html" aria-label="' + t("Account and settings · Alex", "Conta e ajustes · Alex") + '"><span class="avatar" aria-hidden="true">A</span></a>';
    if (view === "transactions") title.insertAdjacentHTML("afterend", '<span class="en-add"><button class="btn btn--ghost ca-select" type="button" data-do="select">' + t("Select", "Selecionar") + '</button><button class="icon-btn" type="button" data-do="new" aria-label="' + t("New transaction", "Nova transação") + '">' + PLUS + '</button><button class="btn" type="button" data-do="new">' + t("New transaction", "Nova transação") + "</button></span>");
    var back = { categories: ["../shell/settings.html", t("Back to settings", "Voltar aos ajustes")], rules: ["../shell/settings.html", t("Back to settings", "Voltar aos ajustes")], plan: ["../month/month.html", t("Back to the month", "Voltar ao mês")], unplanned: ["../month/month.html", t("Back to the month", "Voltar ao mês")] }[view] ||
      (view === "review" && screen ? ["transactions.html", t("Back to transactions", "Voltar às transações")] : null);
    if (back) title.insertAdjacentHTML("beforebegin", '<a class="icon-btn en-back" href="' + back[0] + '" aria-label="' + back[1] + '">' + window.rahvoIcon("back") + "</a>");
    document.querySelector(".mo-sub").textContent = { transactions: t("All accounts · December", "Todas as contas · dezembro"), categories: t("Settings · where your money goes", "Ajustes · para onde vai seu dinheiro"), rules: t("Settings · what Rahvo does on its own", "Ajustes · o que o Rahvo faz sozinho"),
      review: t("What Rahvo isn't sure about", "O que o Rahvo não tem certeza"), plan: t("December · 27 Nov – 26 Dec", "Dezembro · 27 nov – 26 dez"), unplanned: t("December · 27 Nov – 26 Dec", "Dezembro · 27 nov – 26 dez") }[view];
    document.querySelector(".dn ul").innerHTML = NOTES[view].map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button"; b.textContent = t("EN → PT", "PT → EN"); b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", E.switchLang);
    document.querySelector(".mock").appendChild(b);
    if (ALT !== "a" || document.body.dataset.alts) {
      var s = document.createElement("span");
      s.className = "ca-alt"; s.textContent = t("Alternative ", "Alternativa ") + ALT.toUpperCase();
      document.querySelector(".mock").appendChild(s);
    }
  }

  /* Read the form as it is typed */
  function read(e) {
    var el = e.target;
    if (el.id === "q") { query = el.value; document.getElementById("list").innerHTML = listHTML(); return; }
    if (el.id === "cq") { ui.q = el.value; var x = ui.bulk ? null : tx(ui.id); document.getElementById("picklist").innerHTML = pickList(ALT === "b" && start === "pick" ? null : ui.bulk ? "expense" : x.flow === "income" ? "income" : "expense", x && x.as && x.as.src !== "suggestion" ? x.as.cat : null); return; }
    if (el.id === "fcat") { filter = el.value || "all"; return draw(); }
    if (!ui.d) return;
    var d = ui.d, redraw = false, name = el.name;
    if (ui.mode === "split") {
      var m = /^p([ca])(\d+)$/.exec(el.id);
      if (m) { d.parts[+m[2]][m[1] === "c" ? "cat" : "amount"] = el.value; if (m[1] === "c") return; }
      return redrawPanel();
    }
    if (el.type === "checkbox") { var key = name.replace(/^s-/, ""); d[key] = el.checked; return; }
    if (name === "cval") { d.cond = [d.cond[0], el.value]; redraw = "soft"; }
    else if (name === "ckind") { d.cond = [el.value, el.value === "cp" ? (tx(ui.id).cp || "") : tx(ui.id).name]; redraw = true; }
    else if (name === "cover") { d.adding = el.value; redraw = true; }
    else if (name in d) {
      d[name] = el.value;
      if (name === "dir") { d.cat = "none"; d.what = "none"; d.over = false; }
      if (name === "cat" && ui.mode === "new-tx" && ALT === "b" && coveredBy(el.value)) d.what = coveredBy(el.value);
      redraw = ["dir", "cat", "what", "kind", "parent", "to", "how", "from", "above"].indexOf(name) > -1 || ui.mode === "rule" ? true : ui.mode === "new-tx" ? "fx" : false;
    }
    if (redraw === "fx") { document.getElementById("fx").innerHTML = fxTx(); return; }
    if (redraw === "soft") { var hint = box().querySelector(".ca-offer .field__hint"); var k = d.cond[1] === (tx(ui.id).cp || tx(ui.id).name) ? (K.past[tx(ui.id).cp] || 0) : 0; if (hint) hint.textContent = k ? t("This also changes " + txn(k) + " in the past (none chosen by you).", "Isto também muda " + txn(k) + " no passado (nenhuma escolhida por você).") : t("No other transaction matches yet.", "Nenhuma outra transação combina ainda."); var b = box().querySelector(".ca-offer b"); if (b) b.textContent = d.cond[1]; return; }
    if (redraw) {
      if (el.tagName === "INPUT" && el.type !== "radio") { var fx2 = document.getElementById("fx"); if (fx2 && ui.mode === "rule") { var tmp = document.createElement("div"); tmp.innerHTML = PANELS[ui.mode](); fx2.innerHTML = tmp.querySelector("#fx").innerHTML; return; } }
      redrawPanel();
      var again = box().querySelector('[name="' + name + '"]:checked') || box().querySelector('[name="' + name + '"]');
      if (again) again.focus();
    }
  }

  document.addEventListener("DOMContentLoaded", function () {
    view = document.body.dataset.view;
    start = document.body.dataset.start;
    main = document.getElementById("en-main"); aside = document.querySelector(".mo-aside"); sheet = document.querySelector(".en-sheet");
    var f = new URLSearchParams(location.search).get("f");
    if (f && cat(f)) filter = f;
    frame();
    if (STARTS[start]) STARTS[start]();
    draw();

    document.addEventListener("click", function (e) {
      var b = e.target.closest("[data-do]"), r = e.target.closest("[data-tx],[data-c],[data-rule],[data-group],[data-item]"), a = e.target.closest('a[href*=".html"]');
      var fb = e.target.closest("[data-filter]"), pc = e.target.closest("[data-cat]"), up = e.target.closest("[data-up],[data-down]"), un = e.target.closest("[data-uncover]");
      if (a) {
        var href = a.getAttribute("href"), fl = a.dataset.filterLink;
        if (href.indexOf("lang=") < 0) a.setAttribute("href", href + (href.indexOf("?") < 0 ? "?" : "&") + (fl ? "f=" + fl + "&" : "") + "lang=" + E.lang);
        return;
      }
      if (b) return act(b.dataset.do, b);
      if (fb) { filter = fb.dataset.filter; return draw(); }
      if (pc) return choose(pc.dataset.cat);
      if (un) { ui.d.covers = ui.d.covers.filter(function (id) { return id !== un.dataset.uncover; }); if (ui.d.adding === un.dataset.uncover) ui.d.adding = ""; return redrawPanel(); }
      if (up) {
        var k = +(up.dataset.up || up.dataset.down), j = up.dataset.up != null ? k - 1 : k + 1, l = RULES.slice(), tmp = l[k];
        l[k] = l[j]; l[j] = tmp; RULES = l; K.rules = l;
        toast(t("Order changed. Categories were worked out again.", "Ordem mudada. As categorias foram recalculadas."));
        return draw();
      }
      if (e.target.matches(".en-sheet .sheet__scrim")) { shut(); return draw(); }
      if (!r) return;
      hush();
      if (r.dataset.tx && selecting) {
        var i = picked.indexOf(r.dataset.tx);
        if (i > -1) picked.splice(i, 1); else picked.push(r.dataset.tx);
        return draw();
      }
      if (r.dataset.tx) open("tx", r.dataset.tx);
      else if (r.dataset.c) open("cat", r.dataset.c);
      else if (r.dataset.rule) open("rule", r.dataset.rule);
      else if (r.dataset.group) open("group", r.dataset.group);
      else open("item", r.dataset.item);
      draw("panel");
    });
    document.addEventListener("input", read);
    document.addEventListener("submit", function (e) { e.preventDefault(); save(); });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape" && ui.mode) { shut(); draw(); } });
    wide.addEventListener("change", function () { draw(); });
  });
})();
