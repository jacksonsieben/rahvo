/*
 * Rahvo mockups, issue #26: the screens and forms. What you add, change or
 * delete works while the page is open and is gone when it reloads. Not app
 * code. The data and the sums are in data.js.
 *
 * <body data-view="transactions|plan|accounts" data-start="…"> picks the
 * screen and the state it opens in.
 */
(function () {
  "use strict";
  var DM = window.rahvoDM, T = DM.tint, E = window.rahvoEntry;
  var t = E.t, eur = E.eur, plus = E.plus, typed = E.typed, parse = E.parse, day = E.day, acc = E.acc, compute = E.compute;
  var TODAY = E.TODAY, YESTERDAY = E.YESTERDAY, TXS = E.txs, ITEMS = E.items;
  var ids = 0, NOW = t("Today, 20:15", "Hoje, 20:15");

  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function tx(id) { return TXS.filter(function (x) { return x.id === id; })[0]; }
  function item(id) { return ITEMS.filter(function (x) { return x.id === id; })[0]; }
  function swap(list, old, next) { return list.map(function (z) { return z === old ? next : z; }); }
  function now() { return compute(TXS, ITEMS); }

  var view, start, main, aside, sheet, ui = { mode: null }, query = "", showGone = false, undo = null, made = [];
  var wide = window.matchMedia("(min-width: 1100px)");
  /* The panel beside the list. Accounts has none: its form is always a modal */
  function beside() { return wide.matches && view !== "accounts"; }
  /* A server with no account kept by hand: nothing can be written by hand yet */
  function noHand() { return start === "no-account" || start === "accounts-empty"; }

  /* ------------------------------------------------------------ fragments */
  function mark(shape, fill) {
    return '<svg class="dm" viewBox="0 0 1 1" style="height:16px;width:16px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || T[shape]) + "</svg>";
  }
  var PEN = '<svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2.4" aria-hidden="true"><path d="M4 20h4L19 9l-4-4L4 16v4ZM13.5 6.5l4 4"/></svg>';
  var PLUS = DM.icon("plus", { shape: "square", height: "21px" });
  function shapeOf(x) {
    var i = item(x.item);
    if (x.flow === "saving") return "vbar";
    if (x.flow === "transfer" || x.flow === "ignored") return "bar";
    if (i && !i.later) return i.kind === "fixed" ? "square" : "triangle";
    return x.flow === "income" ? "circle" : "quarter";
  }
  function whatFor(x) {
    var i = item(x.item);
    if (x.flow === "ignored") return t("Ignored", "Ignorada");
    if (x.flow === "transfer") return t("Between my accounts", "Entre minhas contas");
    if (x.flow === "saving") return t("Saving", "Poupança");
    if (i && !i.later) return i.name;
    return x.flow === "income" ? (x.salary ? t("Main income", "Renda principal") : t("Income", "Receita")) : t("Not in the plan", "Fora do plano");
  }
  function amt(x) { return '<span class="amount' + (x.amount > 0 && x.flow === "income" ? " amount--in" : "") + '">' + plus(x.amount) + "</span>"; }
  function cells(used, planned) {
    var r = used / planned, k = Math.round(Math.max(0, Math.min(r, 1)) * 20), extra = r > 1 ? Math.min(6, Math.max(1, Math.round((r - 1) * 20))) : 0, b = "";
    for (var x = 0; x < 20 + extra; x++) b += x >= 20 ? DM.cell("diamond", x, 0, T.diamond) : x < k ? DM.cell("square", x, 0, T.square) : DM.cell("ring", x, 0, "var(--dot)");
    return '<svg class="mo-budget" viewBox="0 0 ' + (20 + extra) + ' 1" style="width:' + (20 + extra) * 9 + 'px" aria-hidden="true">' + b + "</svg>";
  }
  function row(attrs, lead, title, meta, trail, cls) {
    return '<li><button type="button" class="lrow en-row' + (cls || "") + '" ' + attrs + '><span class="lrow__lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title +
      '</span><span class="lrow__meta d-block">' + meta + "</span></span>" + (trail ? '<span class="lrow__trail">' + trail + "</span>" : "") + "</button></li>";
  }
  function current(id) { return ui.id === id ? ' aria-current="true"' : ""; }

  /* Form controls */
  function field(id, label, control, hint, err) {
    return '<div class="field"><label class="field__label" for="' + id + '">' + label + "</label>" + control +
      (err ? '<span class="field__error" id="' + id + '-e">' + err + "</span>" : hint ? '<span class="field__hint" id="' + id + '-h">' + hint + "</span>" : "") + "</div>";
  }
  function input(id, value, err, more, hint) {
    return '<input class="input' + (err ? " input--error" : "") + '" id="' + id + '" name="' + id + '" value="' + esc(value) + '"' + (more || "") +
      (err ? ' aria-invalid="true" aria-describedby="' + id + '-e"' : hint ? ' aria-describedby="' + id + '-h"' : "") + ">";
  }
  function amountField(value, label, err) {
    return field("amount", label, '<span class="en-amount d-block"><span class="en-amount__cur" aria-hidden="true">€</span>' +
      input("amount", value, err, ' inputmode="decimal" autocomplete="off" placeholder="' + typed(0) + '"') + "</span>", "", err);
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
  function select(id, value, inner) { return '<select class="input" id="' + id + '" name="' + id + '">' + inner + "</select>"; }
  function option(value, v, label) { return '<option value="' + v + '"' + (value === v ? " selected" : "") + ">" + esc(label) + "</option>"; }
  function btn(act, label, kind) {
    return '<button class="btn' + (kind ? " btn--" + kind : "") + '" ' + (act === "submit" ? 'type="submit"' : 'type="button" data-do="' + act + '"') + ">" + label + "</button>";
  }
  function pair(a, b) { return '<div class="en-acts__row">' + a + b + "</div>"; }
  function acts(inner) {
    return '<div class="en-acts">' + (ui.leaving ? '<p class="small" role="alert">' + t("Leave without saving what you typed?", "Sair sem salvar o que você digitou?") + "</p>" +
      pair(btn("stay", t("Keep writing", "Continuar"), "secondary"), btn("leave", t("Discard", "Descartar"), "danger")) : inner) + "</div>";
  }
  function head(over, title) {
    return '<div class="en-head"><div><p class="overline">' + over + '</p><h2 id="panel-t">' + title + "</h2></div>" +
      '<button class="icon-btn" type="button" data-do="close" aria-label="' + t("Close", "Fechar") + '">✕</button></div>';
  }
  function bigAmount(x) { return '<p class="mo-detail__fig" style="margin-top:0">' + amt(x) + "</p>"; }
  function failed() {
    return ui.failed ? '<div class="banner banner--bad" role="alert">' + mark("diamond", "currentColor") + "<span><b>" + t("Not saved.", "Não foi salvo.") + "</b> " +
      t("The server didn't answer. What you typed is still here: try again.", "O servidor não respondeu. O que você digitou continua aqui: tente de novo.") + "</span></div>" : "";
  }

  /* What saving would change: each figure, before → after */
  function sums(rows) {
    return '<dl class="mo-sum">' + rows.map(function (r) { return "<div" + (r[2] ? ' class="is-total"' : "") + "><dt>" + r[0] + '</dt><dd class="amount">' + r[1] + "</dd></div>"; }).join("") + "</dl>";
  }
  function change(a, b) { return a === b ? eur(a) : "<s>" + eur(a) + " →</s> <b>" + eur(b) + "</b>"; }
  function effects(a, b, envelopes, withPlan) {
    var rows = envelopes.map(item).filter(function (i, k, l) { return i && i.kind === "variable" && a.by[i.id] && l.indexOf(i) === k; }).map(function (i) {
      return [esc(i.name) + " · " + t("of ", "de ") + eur(i.amount), change(a.by[i.id].used, b.by[i.id].used)];
    });
    if (a.income !== b.income) rows.push([t("Income received", "Receita recebida"), change(a.income, b.income)]);
    if (withPlan) rows.push([t("Free to spend", "Livre para gastar"), change(a.toSpend, b.toSpend)]);
    if (a.unplanned !== b.unplanned) rows.push([t("Unplanned so far", "Não planejado até agora"), change(a.unplanned, b.unplanned)]);
    if (a.over !== b.over) rows.push([t("Overrun", "Excesso"), change(a.over, b.over)]);
    rows.push([t("Free now", "Livre agora"), change(a.free, b.free)]);
    return sums(rows);
  }
  function fx(inner, note) { return '<p class="overline">' + t("What this changes", "O que isto muda") + "</p>" + inner + (note ? "<p>" + note + "</p>" : ""); }

  /* ------------------------------------------------- screen: the list */
  function listHTML() {
    var gone = TXS.filter(function (x) { return x.gone; }).length, q = query.trim().toLowerCase(), out = "", last = "";
    TXS.filter(function (x) {
      return (showGone || !x.gone) && !(noHand() && acc(x.acc).hand) && (x.name + " " + whatFor(x) + " " + plus(x.amount)).toLowerCase().indexOf(q) > -1;
    }).sort(function (a, b) { return a.date < b.date ? 1 : a.date > b.date ? -1 : TXS.indexOf(b) - TXS.indexOf(a); }).forEach(function (x) {
      if (x.date !== last) {
        out += (last ? "</ul></div>" : "") + '<h2 class="en-day">' + (x.date === TODAY ? t("Today", "Hoje") + " · " + day(x.date) : x.date === YESTERDAY ? t("Yesterday", "Ontem") + " · " + day(x.date) : day(x.date, true)) +
          '</h2><div class="card card--flush"><ul class="list">';
        last = x.date;
      }
      var pen = acc(x.acc).hand ? '<span class="en-hand" role="img" aria-label="' + t("Written by hand", "Lançada à mão") + '">' + PEN + "</span>" : "";
      out += row('data-tx="' + x.id + '"' + current(x.id), mark(shapeOf(x)), esc(x.name), pen + esc(acc(x.acc).name) + " · " + esc(whatFor(x)) + (x.gone ? " · " + t("deleted", "apagada") : ""), amt(x), x.gone ? " en-void" : x.flow === "ignored" ? " en-off" : "");
    });
    out = last ? out + "</ul></div>" : '<p class="en-foot">' + t("Nothing matches. Try fewer letters, or only the amount.", "Nada encontrado. Tente menos letras, ou só o valor.") + "</p>";
    if (gone) out += '<div class="en-more"><button class="mo-act" type="button" data-do="gone">' + (showGone ? t("Hide deleted", "Ocultar apagadas") : t("Show deleted", "Mostrar apagadas") + " (" + gone + ")") + "</button></div>";
    return out;
  }
  function transactionsHTML() {
    return '<div class="field__control"><input class="input en-search" id="q" type="search" value="' + esc(query) + '" placeholder="' + t("Search description or amount", "Buscar descrição ou valor") + '" aria-label="' + t("Search transactions", "Buscar transações") + '">' +
      '<span class="icon-btn" style="left:0;right:auto;pointer-events:none">' + window.rahvoIcon("search") + "</span></div>" +
      (noHand() ? '<p class="en-foot">' + t("Paid in cash, or with something no bank connection reaches?", "Pagou em dinheiro, ou com algo que nenhuma conexão alcança?") + ' <a href="accounts-empty.html">' + t("Keep an account by hand", "Mantenha uma conta à mão") + "</a></p>" : "") +
      '<section class="en-days" id="list" aria-label="' + t("Transactions", "Transações") + '">' + listHTML() + "</section>";
  }

  /* -------------------------------------------------- screen: the plan */
  function planRow(i, m) {
    var b = m.by[i.id], shape, meta;
    if (i.later) { shape = mark("ring", T[i.kind === "fixed" ? "square" : "triangle"]); meta = t("From January", "A partir de janeiro"); }
    else if (i.kind === "variable") {
      shape = mark(b.over ? "diamond" : "triangle");
      meta = t("Spent ", "Gasto ") + eur(b.used) + " · " + (b.over ? eur(b.over) + t(" over", " acima") : t(eur(i.amount - b.used) + " left", "restam " + eur(i.amount - b.used)));
    } else if (b.n) { shape = mark("square"); meta = t("Paid ", "Pago ") + day(b.last) + (b.used !== i.amount ? " · " + eur(b.used) : ""); }
    else if (i.skip) { shape = mark("bar"); meta = t("Skipped this month · nothing reserved", "Pulado neste mês · nada reservado"); }
    else { shape = mark("ring", T.square); meta = i.due ? t("Due day " + i.due + " · to come", "Vence dia " + i.due + " · por vir") : t("No day set · to come", "Sem dia definido · por vir"); }
    if (i.next) meta += " · " + eur(i.next) + t(" from January", " a partir de janeiro");
    if (i.ends) meta += " · " + t("ends with December", "termina em dezembro");
    return row('data-item="' + i.id + '"' + current(i.id), shape, esc(i.name), meta + "</span>" + (i.kind === "variable" && b ? cells(b.used, i.amount) : "") + "<span>", '<span class="amount">' + eur(i.amount) + "</span>", i.skip ? " en-off" : "");
  }
  function planSection(kind, title, add, why, m) {
    var list = ITEMS.filter(function (i) { return i.kind === kind; }), total = list.reduce(function (a, i) { return a + (i.later ? 0 : i.amount); }, 0);
    return '<section class="en-' + kind + '"><div class="section-title"><h2>' + title + '</h2><span class="amount">' + (list.length ? eur(total) : "—") + '</span></div><div class="card card--flush"><ul class="list">' +
      list.map(function (i) { return planRow(i, m); }).join("") + row('data-do="new-' + kind + '"', PLUS, add, why) + "</ul></div></section>";
  }
  function planSum(m) {
    return '<p class="overline" style="margin-bottom:8px">' + t("What the plan leaves", "O que o plano deixa") + "</p>" + sums([
      [t("Income received", "Receita recebida"), plus(m.income)], [t("Carried from November", "Trazido de novembro"), eur(E.CARRIED)], [t("Fixed", "Fixos"), eur(-m.fixed)],
      [t("Saving", "Poupança"), eur(-E.SAVING)], [t("Variable", "Variáveis"), eur(-m.variable)], [t("Free to spend", "Livre para gastar"), eur(m.toSpend), true]]) +
      '<p class="mo-detail__foot">' + t("A fixed item counts what was planned until it is paid, then what was really paid. Savings can't be edited here yet.", "Um item fixo conta o que foi planejado até ser pago, depois o que foi pago de verdade. A poupança ainda não é editada aqui.") + "</p>";
  }
  function planHTML() {
    var m = now();
    return (ITEMS.length ? "" : '<section class="card lattice"><div class="empty"><div class="empty__art">' + DM.bitmap(["sssssssss0000", "0000000000000", "tttttt0000000", "0000000000000", "hhh0000000000"], { tint: true, ghost: true, shape: "core", height: "60px" }) +
      "</div><h2>" + t("No plan for December yet", "Ainda não há plano para dezembro") + "</h2><p>" + t("Start with what comes every month, like the rent. Then set an amount for what varies, like groceries.", "Comece pelo que vem todo mês, como o aluguel. Depois defina um valor para o que varia, como o mercado.") + "</p></div></section>") +
      planSection("fixed", t("Fixed", "Fixos"), t("Add a fixed item", "Adicionar um item fixo"), t("Comes every month: rent, phone, gym", "Vem todo mês: aluguel, celular, academia"), m) +
      planSection("variable", t("Variable", "Variáveis"), t("Add an envelope", "Adicionar um envelope"), t("Spent little by little: groceries, eating out", "Gasto aos poucos: mercado, comer fora"), m) +
      (wide.matches ? "" : '<section class="card">' + planSum(m) + "</section>");
  }

  /* ---------------------------------------------- screen: the accounts */
  function accountsHTML() {
    function line(lead, title, meta, trail) { return '<li class="lrow"><span class="lrow__lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title + '</span><span class="lrow__meta d-block">' + meta + '</span></span><span class="lrow__trail">' + trail + "</span></li>"; }
    var hand = (noHand() ? [] : E.ACCOUNTS.filter(function (a) { return a.hand; })).concat(made);
    return '<section><div class="section-title"><h2>' + t("Bank connections", "Conexões com bancos") + '</h2></div><div class="card card--flush"><ul class="list">' +
      line("BK", t("Your bank", "Seu banco"), t("2 accounts · synced 5 min ago", "2 contas · sincronizado há 5 min"), '<span class="chip chip--ok">' + t("Active", "Ativa") + "</span>") + "</ul></div></section>" +
      '<section><div class="section-title"><h2>' + t("Kept by hand", "Mantidas à mão") + '</h2></div><div class="card card--flush"><ul class="list">' +
      (hand.length ? hand.map(function (a) {
        var l = TXS.filter(function (x) { return x.acc === a.id && !x.gone; }), last = l.reduce(function (m, x) { return x.date > m ? x.date : m; }, "");
        return line(mark("square"), esc(a.name), l.length ? l.length + (l.length === 1 ? t(" transaction", " transação") : t(" transactions", " transações")) + " · " + t("last on ", "última em ") + day(last) : t("No transactions yet", "Nenhuma transação ainda"),
          (a.balance == null ? "" : '<span class="num d-block">' + new Intl.NumberFormat(t("en", "pt-BR"), { style: "currency", currency: a.cur }).format(a.balance / 100) + "</span>") + (l.length ? "" : '<a class="mo-act" href="new.html">' + t("Write one", "Lançar uma") + "</a>"));
      }).join("") : '<li class="lrow"><span class="lrow__body en-foot">' + t("None yet. Add one for what no bank connection reaches: cash, a meal card.", "Nenhuma ainda. Adicione uma para o que nenhuma conexão alcança: dinheiro, vale-refeição.") + "</span></li>") + "</ul></div></section>";
  }

  /* ------------------------------------------- panel: the transaction */
  function whatOptions(d) {
    function group(kind, label) {
      var l = ITEMS.filter(function (i) { return i.kind === kind && !i.later; });
      return l.length ? '<optgroup label="' + label + '">' + l.map(function (i) { return option(d.what, i.id, i.name); }).join("") + "</optgroup>" : "";
    }
    return d.dir === "out"
      ? option(d.what, "none", t("Not in the plan", "Fora do plano")) + group("variable", "Envelopes") + group("fixed", t("Fixed", "Fixos")) + option(d.what, "transfer", t("Moved to another account of mine", "Passei para outra conta minha"))
      : option(d.what, "none", t("Income", "Receita")) + option(d.what, "transfer", t("From another account of mine (a withdrawal)", "De outra conta minha (um saque)")) +
        group("variable", t("Money back on an envelope", "Devolução em um envelope")) + group("fixed", t("Money back on a fixed item", "Devolução em um item fixo"));
  }
  function quick(d, date, label) { return '<button type="button" class="en-quick" data-date="' + date + '" aria-pressed="' + (d.date === date) + '">' + label + "</button>"; }
  function txForm() {
    var d = ui.d, e = ui.err || {}, edit = ui.mode === "edit-tx";
    return '<form class="en-form" novalidate>' + head(t("By hand", "À mão"), edit ? t("Edit transaction", "Editar transação") : t("New transaction", "Nova transação")) + failed() +
      seg("dir", d.dir, [["out", t("Money out", "Saiu")], ["in", t("Money in", "Entrou")]], t("Direction", "Direção")) +
      amountField(d.amount, t("Amount", "Valor"), e.amount) +
      field("name", t("Description", "Descrição"), input("name", d.name, e.name, ' maxlength="140" autocomplete="off" placeholder="' + t("Where, or what for", "Onde, ou com o quê") + '"'), "", e.name) +
      field("what", t("Envelope or plan item", "Envelope ou item do plano"), select("what", d.what, whatOptions(d))) +
      '<div class="en-fx" id="fx" aria-live="polite"></div>' +
      field("date", t("Date", "Data"), '<span class="en-date">' + quick(d, TODAY, t("Today", "Hoje")) + quick(d, YESTERDAY, t("Yesterday", "Ontem")) + input("date", d.date, e.date, ' type="date" max="' + TODAY + '"') + "</span>", "", e.date) +
      field("acc", t("Account", "Conta"), select("acc", d.acc, E.ACCOUNTS.filter(function (a) { return a.hand; }).map(function (a) { return option(d.acc, a.id, a.name); }).join("")),
        t("Only accounts kept by hand. The bank fills in the others.", "Só contas mantidas à mão. As outras, o banco preenche.")) +
      acts(btn("submit", ui.failed ? t("Try again", "Tentar de novo") : edit ? t("Save changes", "Salvar alterações") : t("Add transaction", "Adicionar transação")) +
        (edit || ui.failed ? "" : btn("another", t("Add and write another", "Adicionar e lançar outra"), "ghost"))) + "</form>";
  }
  function draftTx(d, id) {
    var x = { id: id, date: d.date, name: d.name, acc: d.acc, amount: (parse(d.amount) || 0) * (d.dir === "out" ? -1 : 1), item: item(d.what) ? d.what : null, history: [] };
    x.flow = d.what === "transfer" ? "transfer" : d.dir === "out" ? "expense" : "income";
    return x;
  }
  function fxTx() {
    var d = ui.d, old = ui.mode === "edit-tx" ? tx(ui.id) : null, note = "";
    if (!parse(d.amount)) return fx("", t("Type an amount to see how December changes.", "Digite um valor para ver como dezembro muda."));
    if (d.date && d.date < E.START) return fx("", t("This date is in November, which is closed. Its result is worked out again, and so is what it carries into December.", "Esta data é de novembro, que já fechou. O resultado dele é recalculado, e também o que ele leva para dezembro."));
    if (d.date > TODAY) return fx("", t("Nothing until you choose a day that has come.", "Nada, até você escolher um dia que já chegou."));
    var x = draftTx(d, "new"), i = item(x.item), a = now(), b = compute(TXS.filter(function (y) { return y !== old; }).concat([x]), ITEMS);
    if (x.flow === "transfer") note = t("Money moved between your own accounts is neither spending nor income.", "Dinheiro que passa entre suas próprias contas não é gasto nem receita.");
    else if (i && i.kind === "variable" && a.free === b.free) note = t("Free now stays the same: this money was already set aside.", "Livre agora não muda: este dinheiro já estava separado.");
    return fx(effects(a, b, [old && old.item, x.item]), note);
  }
  function txDetail() {
    var x = tx(ui.id), hand = acc(x.acc).hand, from = hand ? t("Written by hand", "Lançada à mão") : t("From your bank", "Do seu banco");
    var top = head(x.gone ? t("Deleted", "Apagada") : from, esc(x.name)) + bigAmount(x) + '<dl class="en-fields">' +
      [[t("Date", "Data"), day(x.date, true)], [t("Account", "Conta"), esc(acc(x.acc).name)], [t("Plan", "Plano"), esc(whatFor(x))]].map(function (r) { return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>"; }).join("") + "</dl>";
    if (!hand) return '<div class="en-form">' + top + '<div class="banner">' + window.rahvoIcon("lock") + "<span>" +
      t("The bank reported this one, so it can't be edited or deleted. If it shouldn't count, ignore it.", "Foi o banco que informou esta transação, então ela não pode ser editada nem apagada. Se não deve contar, ignore-a.") + "</span></div>" +
      (x.salary || x.flow === "saving" ? '<div class="en-pad"></div>' : acts(btn("ignore", x.flow === "ignored" ? t("Count it again", "Voltar a contar") : t("Ignore it", "Ignorar"), "secondary"))) + "</div>";
    return '<div class="en-form">' + top + '<section><p class="overline" style="margin-bottom:10px">' + t("History", "Histórico") + '</p><ol class="en-hist">' + x.history.slice().reverse().map(function (h, k) {
      return '<li class="' + (k ? "" : h.gone ? "is-void" : "is-now") + '">' + h.what + "<span>" + h.at + "</span></li>";
    }).join("") + "</ol></section>" + acts(x.gone ? btn("restore", t("Bring it back", "Trazer de volta"), "secondary") : pair(btn("edit", t("Edit", "Editar"), "secondary"), btn("delete", t("Delete", "Apagar"), "danger"))) + "</div>";
  }
  function txDelete() {
    var x = tx(ui.id);
    return '<div class="en-form">' + head(t("Delete transaction", "Apagar transação"), t("Delete “", "Apagar “") + esc(x.name) + "”?") + bigAmount(x) +
      '<p class="small muted">' + t("It stops counting. It stays in the history as deleted, and you can bring it back.", "Ela deixa de contar. Fica no histórico como apagada, e você pode trazê-la de volta.") + "</p>" +
      '<div class="en-fx">' + fx(effects(now(), compute(TXS.filter(function (y) { return y !== x; }), ITEMS), [x.item])) + "</div>" +
      acts(pair(btn("back", t("Keep it", "Manter"), "secondary"), btn("confirm", t("Delete", "Apagar"), "danger"))) + "</div>";
  }

  /* --------------------------------------------- panel: the plan item */
  function canSkip(i) { return i.kind === "fixed" && !i.later && !now().by[i.id].n; }
  function skipLabel(i) { return i.skip ? t("Expect it again", "Esperar de novo") : t("Skip this month", "Pular neste mês"); }
  function itemForm() {
    var d = ui.d, e = ui.err || {}, edit = ui.mode === "edit-item", isFixed = d.kind === "fixed", i = edit && item(ui.id);
    return '<form class="en-form" novalidate>' + head(edit ? (isFixed ? t("Fixed item", "Item fixo") : "Envelope") : t("The plan", "O plano"), edit ? esc(i.name) : t("New plan item", "Novo item do plano")) + failed() +
      (edit ? "" : seg("kind", d.kind, [["fixed", t("Fixed", "Fixo")], ["variable", t("Variable", "Variável")]], t("Type", "Tipo")) + '<p class="field__hint">' +
        (isFixed ? t("One payment a month, about the same each time. It stays reserved until it is paid.", "Um pagamento por mês, quase sempre igual. Fica reservado até ser pago.") : t("An envelope: an amount you spend little by little. All of it is reserved from the start.", "Um envelope: um valor que você gasta aos poucos. Ele todo fica reservado desde o começo.")) + "</p>") +
      field("name", t("Name", "Nome"), input("name", d.name, e.name, ' maxlength="80" autocomplete="off" placeholder="' + (isFixed ? "Internet" : t("Pets", "Animais")) + '"'), "", e.name) +
      amountField(d.amount, t("Amount a month", "Valor por mês"), e.amount) +
      (isFixed ? field("due", t("Usual day (optional)", "Dia de costume (opcional)"), input("due", d.due, e.due, ' inputmode="numeric" maxlength="2" autocomplete="off" placeholder="1–31"', true), t("The day of the month it is usually paid. 31 is the last day.", "O dia do mês em que costuma ser pago. 31 é o último dia."), e.due) : "") +
      radios("when", d.when, [["now", t("December, this month", "Dezembro, este mês"), t("27 Nov – 26 Dec, and every month after", "27 nov – 26 dez, e todos os meses depois")],
        ["next", t("January, next month", "Janeiro, o próximo mês"), t("December stays as it is", "Dezembro fica como está")]], t("Applies from", "Vale a partir de")) +
      '<p class="field__hint">' + t("Closed months keep the plan they had.", "Os meses fechados mantêm o plano que tinham.") + "</p>" +
      '<div class="en-fx" id="fx" aria-live="polite"></div>' +
      acts(btn("submit", ui.failed ? t("Try again", "Tentar de novo") : edit ? t("Save changes", "Salvar alterações") : t("Add to the plan", "Adicionar ao plano")) +
        (!edit ? "" : canSkip(i) ? pair(btn("skip", skipLabel(i), "secondary"), btn("delete", t("Delete", "Apagar"), "danger")) : btn("delete", t("Delete from the plan", "Apagar do plano"), "danger"))) + "</form>";
  }
  function draftItems(d, id) {
    var old = item(id), i = Object.assign({}, old || { id: id }, { kind: d.kind, name: d.name, amount: parse(d.amount) || 0, due: d.kind === "fixed" && +d.due ? +d.due : null });
    return old ? swap(ITEMS, old, i) : ITEMS.concat([i]);
  }
  function fxItem() {
    var d = ui.d, cents = parse(d.amount), a = now(), i = a.by[ui.id], note = "";
    if (!cents) return fx("", t("Type an amount to see what the plan leaves.", "Digite um valor para ver o que o plano deixa."));
    if (d.when === "next") return fx("", t("Nothing in December. January will reserve " + eur(cents) + " for it.", "Nada em dezembro. Janeiro vai reservar " + eur(cents) + " para ele."));
    var b = compute(TXS, draftItems(d, ui.id || "new"));
    if (i && i.n && d.kind === "variable" && i.used > cents) note = t(eur(i.used) + " is already spent, so " + eur(i.used - cents) + " shows as overrun.", eur(i.used) + " já foram gastos, então " + eur(i.used - cents) + " aparecem como excesso.");
    else if (i && i.n && d.kind === "fixed") note = t("Already paid this month: what counts is the " + eur(i.used) + " that was paid.", "Já foi pago neste mês: o que conta são os " + eur(i.used) + " pagos.");
    else if (b.toSpend < 0 && a.toSpend >= 0) note = t("This plans more than the month has.", "Isto planeja mais do que o mês tem.");
    return fx(effects(a, b, [], true), note);
  }
  function itemDelete() {
    var i = item(ui.id), a = now(), by = a.by[i.id] || { n: 0 }, next = ui.d.when === "next";
    return '<div class="en-form">' + head(i.kind === "fixed" ? t("Fixed item", "Item fixo") : "Envelope", t("Delete “", "Apagar “") + esc(i.name) + t("” from the plan?", "” do plano?")) +
      radios("when", ui.d.when, [
        ["now", t("From December, this month", "A partir de dezembro, este mês"), !by.n ? t("Nothing was paid on it yet", "Nada foi pago nele ainda")
          : by.n + " " + (by.n === 1 ? t("payment", "pagamento") : t("payments", "pagamentos")) + " (" + eur(by.used) + ") " + t("will count as unplanned", by.n === 1 ? "vai contar como não planejado" : "vão contar como não planejados")],
        ["next", t("From January, next month", "A partir de janeiro, o próximo mês"), t("December keeps it", "Dezembro continua com ele")]], t("It ends", "Ele termina")) +
      '<p class="small muted">' + t("Earlier months keep it, and no payment is deleted.", "Os meses anteriores continuam com ele, e nenhum pagamento é apagado.") +
      (canSkip(i) && !i.skip ? " " + t("If it only doesn't come this month, skip it instead.", "Se ele só não vem neste mês, é melhor pular.") : "") + "</p>" +
      '<div class="en-fx">' + (next ? fx("", t("Nothing in December.", "Nada em dezembro.")) : fx(effects(a, compute(TXS, ITEMS.filter(function (x) { return x !== i; })), [], true))) + "</div>" +
      acts((canSkip(i) && !i.skip ? btn("skip", skipLabel(i), "secondary") : "") + pair(btn("back", t("Keep it", "Manter"), "secondary"), btn("confirm", t("Delete", "Apagar"), "danger"))) + "</div>";
  }

  /* ------------------------------------------------ panel: the account */
  function accountForm() {
    var d = ui.d, e = ui.err || {};
    return '<form class="en-form" novalidate>' + head(t("Kept by hand", "Mantida à mão"), t("New account", "Nova conta")) +
      field("name", t("Name", "Nome"), input("name", d.name, e.name, ' maxlength="80" autocomplete="off" placeholder="' + t("Wallet", "Carteira") + '"'), "", e.name) +
      seg("kind", d.kind, [["checking", t("Everyday", "Dia a dia")], ["savings", t("Savings", "Poupança")], ["investment", t("Invested", "Investida")]], t("Type", "Tipo")) +
      field("cur", t("Currency", "Moeda"), select("cur", "", option(d.cur, "EUR", "EUR · €") + option(d.cur, "BRL", "BRL · R$") + option(d.cur, "USD", "USD · US$")), t("It can't change later.", "Não muda depois.")) +
      field("balance", t("How much is in it today?", "Quanto tem nela hoje?"), input("balance", d.balance, e.balance, ' inputmode="decimal" autocomplete="off" placeholder="' + typed(5000) + '"', true), t("Optional. Left empty, the account shows no balance.", "Opcional. Se ficar vazio, a conta não mostra saldo."), e.balance) +
      '<div class="banner">' + window.rahvoIcon("info") + "<span>" + t("If your bank can be connected, connect it instead: its transactions then come on their own.", "Se o seu banco pode ser conectado, conecte-o: assim as transações chegam sozinhas.") + "</span></div>" +
      acts(btn("submit", t("Add account", "Adicionar conta"))) + "</form>";
  }

  /* --------------------------------------------------------------- draw */
  var PANELS = { "new-tx": txForm, "edit-tx": txForm, "tx": txDetail, "delete-tx": txDelete, "new-item": itemForm, "edit-item": itemForm, "delete-item": itemDelete, "new-account": accountForm };
  function idle() {
    if (view === "plan") return planSum(now());
    if (noHand()) return '<p class="small muted">' + t("Choose a transaction to see it here.", "Escolha uma transação para vê-la aqui.") + "</p>";
    return '<p class="overline">' + t("Free now", "Livre agora") + '</p><p class="mo-detail__fig amount">' + eur(now().free) + '</p><p class="mo-detail__why" style="margin:0">' +
      t("Choose a transaction to see it here, or write one by hand.", "Escolha uma transação para vê-la aqui, ou lance uma à mão.") + "</p>";
  }
  function drawFx() {
    var el = document.getElementById("fx");
    if (el) el.innerHTML = ui.mode.indexOf("item") > -1 ? fxItem() : fxTx();
  }
  function box() { return beside() ? aside : sheet.querySelector(".mo-sheet-body"); }
  function draw(focus) {
    var open = !!ui.mode && !beside(), closed = !open && document.documentElement.classList.contains("en-open");
    main.innerHTML = view === "plan" ? planHTML() : view === "accounts" ? accountsHTML() : transactionsHTML();
    aside.innerHTML = !beside() ? "" : ui.mode ? PANELS[ui.mode]() : '<div class="en-pad">' + idle() + "</div>";
    sheet.querySelector(".mo-sheet-body").innerHTML = open ? PANELS[ui.mode]() : "";
    sheet.classList.toggle("is-open", open);
    document.documentElement.classList.toggle("en-open", open);
    document.querySelector(".app").inert = open;
    // A closed modal gives the focus back to the button that opened it
    if (closed && view === "accounts") setTimeout(function () { document.querySelectorAll(".en-add button").forEach(function (b) { b.focus(); }); });
    if (ui.mode) drawFx();
    if (!focus || !ui.mode) return;
    var f = focus === "error" ? box().querySelector(".input--error") : focus === "field" ? box().querySelector(".input") : box().querySelector("[data-do='close']");
    if (f) f.focus();
  }
  function toast(text, back) {
    undo = back || null;
    document.querySelector(".en-toast").innerHTML = "<span>" + text + "</span>" + (back ? '<button class="mo-act" type="button" data-do="undo">' + t("Undo", "Desfazer") + "</button>" : "");
    document.documentElement.classList.add("en-toasting");
  }
  function hush() { document.querySelector(".en-toast").innerHTML = ""; document.documentElement.classList.remove("en-toasting"); }
  function free() { return " " + t("Free now: ", "Livre agora: ") + eur(now().free) + "."; }

  /* ------------------------------------------------------------- actions */
  function open(mode, id, over) {
    var d = null, x, i;
    if (mode === "new-tx") d = { dir: "out", amount: "", name: "", what: "none", date: TODAY, acc: "cash" };
    if (mode === "edit-tx") { x = tx(id); d = { dir: x.amount < 0 ? "out" : "in", amount: typed(Math.abs(x.amount)), name: x.name, what: x.flow === "transfer" ? "transfer" : item(x.item) ? x.item : "none", date: x.date, acc: x.acc }; }
    if (mode === "new-item") d = { kind: "fixed", name: "", amount: "", due: "", when: "now" };
    if (mode === "edit-item") { i = item(id); d = { kind: i.kind, name: i.name, amount: typed(i.amount), due: i.due ? String(i.due) : "", when: i.later ? "next" : "now" }; }
    if (mode === "delete-item") d = { when: (now().by[id] || {}).n ? "next" : "now" };
    if (mode === "new-account") d = { name: "", kind: "checking", cur: "EUR", balance: "" };
    if (over) Object.assign(d, over);
    ui = { mode: mode, id: id || null, d: d, was: JSON.stringify(d) };
  }
  function shut() { ui = { mode: null }; }
  function dirty() { return ui.d && ui.mode !== "delete-item" && JSON.stringify(ui.d) !== ui.was; }
  function leave() { if (dirty() && !ui.leaving) ui.leaving = true; else shut(); draw(); }

  function check() {
    var d = ui.d, e = {}, isItem = ui.mode.indexOf("item") > -1, isTx = ui.mode.indexOf("tx") > -1, c = parse(d.amount);
    if (isItem || isTx) {
      if (!String(d.amount).trim()) e.amount = t("Type an amount.", "Digite um valor.");
      else if (c === null) e.amount = isTx ? t("Only numbers, like 12.50. To say it came in or went out, use the choice above.", "Só números, como 12,50. Para dizer se entrou ou saiu, use a opção acima.") : t("Only numbers, like 12.50.", "Só números, como 12,50.");
      else if (c === 0) e.amount = t("The amount can't be zero.", "O valor não pode ser zero.");
    }
    if (!d.name.trim()) e.name = isTx ? t("Say in a word or two what it was.", "Diga em uma ou duas palavras o que foi.") : t("Give it a name.", "Dê um nome.");
    if (isTx && !d.date) e.date = t("Choose a day.", "Escolha um dia.");
    if (isTx && d.date > TODAY) e.date = t("Choose a day that has come.", "Escolha um dia que já chegou.");
    if (isItem && d.kind === "fixed" && d.due !== "" && !(/^\d+$/.test(d.due) && +d.due >= 1 && +d.due <= 31)) e.due = t("A day from 1 to 31, or leave it empty.", "Um dia de 1 a 31, ou deixe vazio.");
    if (isItem && ITEMS.some(function (i) { return i.id !== ui.id && i.name.toLowerCase() === d.name.trim().toLowerCase(); })) e.name = t("The plan already has an item with this name.", "O plano já tem um item com este nome.");
    if (ui.mode === "new-account" && d.balance.trim() && parse(d.balance) === null) e.balance = t("Only numbers, like 50.00, or leave it empty.", "Só números, como 50,00, ou deixe vazio.");
    ui.err = Object.keys(e).length ? e : null;
    return !ui.err;
  }
  function snapshot() { var txs = TXS, items = ITEMS; return function () { TXS = txs; ITEMS = items; }; }
  function changes(old, y) {
    var what = [];
    if (old.amount !== y.amount) what.push(t("Amount changed", "Valor alterado") + " · " + eur(old.amount) + " → " + eur(y.amount));
    if (old.name !== y.name) what.push(t("Description changed", "Descrição alterada"));
    if (old.date !== y.date) what.push(t("Date changed", "Data alterada") + " · " + day(old.date) + " → " + day(y.date));
    if (old.acc !== y.acc) what.push(t("Account changed", "Conta alterada"));
    if (whatFor(old) !== whatFor(y)) what.push(esc(whatFor(old)) + " → " + esc(whatFor(y)));
    return what.length ? old.history.concat([{ at: NOW, what: what.join("<br>") }]) : old.history;
  }
  function save(another) {
    ui.leaving = false;
    if (!check()) return draw("error");
    var d = ui.d, back = snapshot(), x, y, later = d.when === "next";
    d.name = d.name.trim();
    if (ui.mode === "new-tx") {
      x = draftTx(d, "n" + (++ids));
      x.history = [{ at: NOW, what: E.WRITTEN + " · " + eur(x.amount) }];
      TXS = TXS.concat([x]);
      toast(t("Added.", "Adicionada.") + free(), back);
      shut();
      if (another) { open("new-tx", null, { date: d.date, acc: d.acc }); return draw("field"); }
    } else if (ui.mode === "edit-tx") {
      x = tx(ui.id); y = draftTx(d, x.id);
      y.history = changes(x, y);
      TXS = swap(TXS, x, y);
      toast(t("Saved.", "Salva.") + free(), back);
      open("tx", y.id);
    } else if (ui.mode === "new-account") {
      made = made.concat([{ id: "a" + (++ids), name: d.name, cur: d.cur, balance: d.balance.trim() ? parse(d.balance) : null }]);
      toast(t("Account added.", "Conta adicionada."));
      shut();
    } else {
      x = item(ui.id);
      if (x && later && !x.later) ITEMS = swap(ITEMS, x, Object.assign({}, x, { next: parse(d.amount) }));
      else {
        var id = x ? x.id : "i" + (++ids);
        ITEMS = draftItems(d, id);
        y = item(id);
        ITEMS = swap(ITEMS, y, Object.assign({}, y, { later: later }));
      }
      toast((x ? t("Saved.", "Salvo.") : t("Added to the plan.", "Adicionado ao plano.")) + (later ? " " + t("It applies from January.", "Vale a partir de janeiro.") : free()), back);
      shut();
    }
    draw();
  }
  function act(k) {
    var back = snapshot(), x, y;
    if (k === "close") return leave();
    if (k === "stay") { ui.leaving = false; return draw(); }
    if (k === "leave") { shut(); return draw(); }
    if (k === "another") return save(true);
    if (k === "gone") { showGone = !showGone; return draw(); }
    if (k === "undo") { undo(); hush(); shut(); return draw(); }
    if (/^new/.test(k) && dirty()) { ui.leaving = true; return draw(); }
    if (k !== "confirm") hush();
    if (k === "new") { open("new-tx"); return draw("field"); }
    if (k === "new-account") { open(k); return draw("field"); }
    if (/^new-/.test(k)) { open("new-item", null, { kind: k.slice(4) }); return draw("field"); }
    if (k === "edit") { open("edit-tx", ui.id); return draw("field"); }
    if (k === "delete") { open(ui.mode === "edit-item" ? "delete-item" : "delete-tx", ui.id); return draw("panel"); }
    if (k === "back") { open(ui.mode === "delete-item" ? "edit-item" : "tx", ui.id); return draw("panel"); }
    if (k === "skip") {
      x = item(ui.id); y = Object.assign({}, x, { skip: !x.skip });
      ITEMS = swap(ITEMS, x, y);
      toast((y.skip ? t("Skipped this month.", "Pulado neste mês.") : t("Expected again.", "Esperado de novo.")) + free(), back);
      shut();
    } else if (k === "confirm" && ui.mode === "delete-item") {
      x = item(ui.id);
      var ends = ui.d.when === "next" && !x.later;
      ITEMS = ends ? swap(ITEMS, x, Object.assign({}, x, { ends: true, next: null })) : ITEMS.filter(function (z) { return z !== x; });
      toast(ends ? t("It ends with December.", "Termina em dezembro.") : t("Deleted from the plan.", "Apagado do plano.") + free(), back);
      shut();
    } else {
      x = tx(ui.id); y = Object.assign({}, x);
      if (k === "ignore") y.flow = x.flow === "ignored" ? (x.amount > 0 ? "income" : "expense") : "ignored";
      else {
        y.gone = k === "confirm";
        y.history = x.history.concat([{ at: NOW, gone: y.gone, what: y.gone ? t("Deleted by you", "Apagada por você") : t("Brought back by you", "Trazida de volta por você") }]);
      }
      TXS = swap(TXS, x, y);
      toast((k === "ignore" ? (y.flow === "ignored" ? t("Ignored.", "Ignorada.") : t("It counts again.", "Voltou a contar.")) : y.gone ? t("Deleted.", "Apagada.") : t("It is back.", "Ela voltou.")) + free(), back);
      if (k === "confirm") shut();
    }
    draw();
  }

  /* The state a page opens in */
  var STARTS = {
    "new": function () { open("new-tx", null, { amount: typed(1480), name: t("Fruit stall", "Banca de frutas"), what: "groceries" }); },
    errors: function () { open("new-tx", null, { amount: "-12", date: "2026-12-20" }); check(); },
    failed: function () { open("new-tx", null, { amount: typed(2200), name: t("Flowers", "Flores") }); ui.failed = true; },
    detail: function () { open("tx", "parking"); },
    edit: function () { open("edit-tx", "parking"); ui.d.amount = typed(850); },
    "delete": function () { open("delete-tx", "parking"); },
    imported: function () { open("tx", "imported"); },
    "plan-new": function () { open("new-item", null, { name: "Internet", amount: typed(3990), due: "20" }); },
    "plan-edit": function () { open("edit-item", "groceries"); ui.d.amount = typed(45000); },
    "plan-delete": function () { open("delete-item", "insurance"); },
    "plan-errors": function () { open("new-item", null, { name: t("Gym", "Academia"), due: "32" }); check(); },
    "plan-empty": function () { ITEMS = []; },
    account: function () { open("new-account"); }
  };

  /* ---------------------------------------------------- the page around */
  var NOTES = {
    transactions: [
      t("“+” sits in the top bar (a button with words from 720 px). It shows only once an account kept by hand exists: synced, not typed.", "O “+” fica na barra de cima (um botão com texto a partir de 720 px). Só aparece quando existe uma conta mantida à mão: sincronizar, não digitar."),
      t("The pen marks what was written by hand. The shape on the left is the line of the month it counts in: ■ fixed, ▲ envelope, ◔ not in the plan, ● income.", "A caneta marca o que foi lançado à mão. A forma à esquerda é a linha do mês em que conta: ■ fixo, ▲ envelope, ◔ fora do plano, ● receita."),
      t("Phone: a bottom sheet. Tablet: a dialog. Desktop: the panel beside the list, which stays in view.", "Celular: um painel que sobe. Tablet: uma janela. Desktop: o painel ao lado da lista, que continua à vista.")],
    plan: [
      t("The plan opens from the month: the Fixed and Variable lines get “Edit the plan”. It is not a sixth place in the navigation.", "O plano abre a partir do mês: as linhas Fixos e Variáveis ganham “Editar o plano”. Não é um sexto lugar na navegação."),
      t("A change applies from a month on. Closed months keep the plan they had, so their figures don't move.", "Uma mudança vale a partir de um mês. Os meses fechados mantêm o plano que tinham, então seus números não mudam."),
      t("Skip this month is for a fixed item that doesn't come once; Delete is for one that won't come any more.", "Pular neste mês é para um item fixo que não vem uma vez; Apagar é para o que não vem mais.")],
    accounts: [
      t("Adding an account by hand sits at the top right, where “+” is on Transactions: an icon on the phone, a button with words from 720 px. It opens the form in a modal that floats over the list, at every size. “Kept by hand” is only the list of those accounts.", "Adicionar uma conta à mão fica em cima à direita, no lugar do “+” de Transações: um ícone no celular, um botão com texto a partir de 720 px. Ele abre o formulário num modal que flutua sobre a lista, em todos os tamanhos. “Mantidas à mão” é só a lista dessas contas."),
      t("“How much is in it today?” is optional. With it, the account shows a balance, and what you write by hand moves it. Without it, the account shows no balance.", "“Quanto tem nela hoje?” é opcional. Com ele, a conta mostra um saldo, e o que você lança à mão o atualiza. Sem ele, a conta não mostra saldo."),
      t("An addition to the issue: without an account kept by hand there is nowhere to write a transaction, and no form to create one was designed.", "Um acréscimo à issue: sem uma conta mantida à mão não há onde lançar uma transação, e não havia formulário desenhado para criar uma.")]
  };
  function frame() {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "../month/month.html", transactions: "transactions.html", review: "../shell/review.html", accounts: "accounts.html", settings: "../shell/settings.html" };
    var word = view === "plan" ? t("Plan", "Plano") : names[view], title = document.querySelector(".topbar__title");
    document.documentElement.lang = t("en", "pt-BR");
    document.title = "Rahvo · " + word;
    // As the app does: the matrix has no accents, so the word is drawn without them
    title.innerHTML = '<span class="sr-only">' + word + "</span>" + DM.svg(word.normalize("NFD").replace(/[̀-ͯ]/g, "").toUpperCase(), { shape: "perglyph", glyphShapes: ["square", "circle", "diamond", "triangle"], height: "1em" });
    Object.keys(names).forEach(function (k) {
      var a = document.querySelector(".nav__item--" + k);
      a.setAttribute("href", to[k]);
      a.lastElementChild.textContent = names[k];
    });
    document.querySelector(".nav").setAttribute("aria-label", t("Main", "Principal"));
    document.querySelector(".nav__logo").setAttribute("href", to.month);
    document.querySelector(".topbar__settings").outerHTML = '<a class="mo-account" href="../month/calendar.html#account" aria-label="' + t("Account and settings · Alex", "Conta e ajustes · Alex") + '"><span class="avatar" aria-hidden="true">A</span></a>';
    var label = view === "accounts" ? t("Add account by hand", "Adicionar conta à mão") : view === "transactions" && !noHand() ? t("New transaction", "Nova transação") : "";
    if (label) {
      var does = view === "accounts" ? "new-account" : "new";
      title.insertAdjacentHTML("afterend", '<span class="en-add"><button class="icon-btn" type="button" data-do="' + does + '" aria-label="' + label + '">' + PLUS + '</button><button class="btn" type="button" data-do="' + does + '">' + label + "</button></span>");
    }
    if (view === "plan") title.insertAdjacentHTML("beforebegin", '<a class="icon-btn en-back" href="../month/month.html" aria-label="' + t("Back to the month", "Voltar ao mês") + '">' + window.rahvoIcon("back") + "</a>");
    document.querySelector(".mo-sub").textContent = { transactions: t("All accounts", "Todas as contas"), plan: t("December · 27 Nov – 26 Dec", "Dezembro · 27 nov – 26 dez"), accounts: t("Where your money is", "Onde está o seu dinheiro") }[view];
    document.querySelector(".dn ul").innerHTML = NOTES[view].map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button";
    b.textContent = t("EN → PT", "PT → EN");
    b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", E.switchLang);
    document.querySelector(".mock").appendChild(b);
  }

  /* Read the form as it is typed; redraw only when a choice changes its fields */
  function shape() { return ui.d.dir + ui.d.kind + (ui.mode === "delete-item" ? ui.d.when : ""); }
  function read(e) {
    if (e && e.target.id === "q") { query = e.target.value; document.getElementById("list").innerHTML = listHTML(); return; }
    if (!ui.d) return;
    var was = shape(), name = e && e.target.name;
    Object.keys(ui.d).forEach(function (k) {
      var el = box().querySelector('[name="' + k + '"]:checked') || box().querySelector('[name="' + k + '"]:not([type="radio"])');
      if (el) ui.d[k] = el.value;
    });
    if (was !== shape()) {
      if (name === "dir") ui.d.what = "none";
      draw();
      var again = box().querySelector('[name="' + name + '"]:checked');
      if (again) again.focus();
      return;
    }
    box().querySelectorAll(".en-quick").forEach(function (b) { b.setAttribute("aria-pressed", b.dataset.date === ui.d.date ? "true" : "false"); });
    drawFx();
  }

  document.addEventListener("DOMContentLoaded", function () {
    view = document.body.dataset.view;
    start = document.body.dataset.start;
    main = document.getElementById("en-main"); aside = document.querySelector(".mo-aside"); sheet = document.querySelector(".en-sheet");
    frame();
    if (STARTS[start]) STARTS[start]();
    draw();

    document.addEventListener("click", function (e) {
      var b = e.target.closest("[data-do]"), r = e.target.closest("[data-tx],[data-item]"), q = e.target.closest("[data-date]"), a = e.target.closest('a[href*=".html"]');
      if (a && a.getAttribute("href").indexOf("?") < 0) { var h = a.getAttribute("href").split("#"); a.setAttribute("href", h[0] + "?lang=" + E.lang + (h[1] ? "#" + h[1] : "")); return; }
      if (b) return act(b.dataset.do);
      if (e.target.matches(".en-sheet .sheet__scrim")) return leave();
      if (q) { document.getElementById("date").value = q.dataset.date; return read(); }
      if (!r) return;
      if (dirty()) { ui.leaving = true; return draw(); }
      hush();
      open(r.dataset.tx ? "tx" : "edit-item", r.dataset.tx || r.dataset.item);
      draw("panel");
    });
    document.addEventListener("input", read);
    document.addEventListener("submit", function (e) { e.preventDefault(); ui.failed = false; save(false); });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape" && ui.mode) leave(); });
    wide.addEventListener("change", function () { draw(); });
  });
})();
