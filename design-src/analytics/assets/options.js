/*
 * Rahvo mockups, issue #47: the open decisions of spec 06, each with its
 * alternatives side by side, for the operator to choose. Not app code.
 * The figures come from model.js, so they match the other pages.
 */
(function () {
  "use strict";
  var A, E, t, eur, plus, DM, T, V;

  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function lang(url) { return url + (url.indexOf("?") < 0 ? "?" : "&") + "lang=" + E.lang; }
  function short(n) { return (n < 0 ? "−" : "") + new Intl.NumberFormat(t("en", "pt-BR"), { style: "currency", currency: "EUR", maximumFractionDigits: 0 }).format(Math.abs(n) / 100); }
  function mark(shape, fill, size) {
    size = size || 12;
    return '<svg class="dm" viewBox="0 0 1 1" style="height:' + size + "px;width:" + size + 'px;vertical-align:-1px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || "currentColor") + "</svg>";
  }
  function line(a, b, cls) { return '<div class="op-line' + (cls ? " " + cls : "") + '"><span>' + a + '</span><b class="amount">' + b + "</b></div>"; }
  function tabs(active, extra) {
    var names = [t("Month", "Mês"), t("Transactions", "Transações"), t("Review", "Revisão"), t("Accounts", "Contas")];
    if (extra) names.splice(1, 0, extra);
    if (extra === "+") names = [t("Month", "Mês"), t("Analytics", "Análises"), t("Transactions", "Transações"), "···"];
    return '<div class="op-tabs">' + names.map(function (n, k) { return k === active ? "<b>" + n + "</b>" : "<span>" + n + "</span>"; }).join("") + "</div>";
  }
  function alt(name, body, foot, assumed) {
    return '<div class="op-alt' + (assumed ? " op-alt--assumed" : "") + '"><div class="op-alt__h"><b>' + name + "</b>" + (assumed === "decided" ? '<span class="chip">' + t("Decided", "Decidida") + "</span>" : assumed ? '<span class="chip chip--plain">' + t("Assumed", "Suposta") + "</span>" : "") + "</div>" +
      '<div class="op-alt__body">' + body + "</div>" + (foot ? '<div class="op-alt__foot">' + foot + "</div>" : "") + "</div>";
  }
  function q(n, title, text, alts) {
    return '<section class="op-q" id="d' + n + '"><h2><span class="op-n">' + String(n).padStart(2, "0") + "</span>" + title + "</h2><p>" + text + '</p><div class="op-row">' + alts.join("") + "</div></section>";
  }

  function build() {
    var cur = A.period(A.CUR), pr = A.projection(), pace = A.projection("pace"), plan = A.projection("plan"), y = A.year();
    var eat = cur.cats.eating, eatU = cur.usualCat.eating, out = [];

    out.push(q(1, t("Where analytics lives", "Onde ficam as análises"),
      t("How you get to it. The phone's bottom bar has four places today.", "Como se chega nelas. A barra de baixo do celular tem quatro lugares hoje."), [
        alt(t("Under the month", "Embaixo do mês"), '<div class="op-phone"><b>' + t("Free now", "Livre agora") + " " + eur(pr.free) + '</b><div class="op-mini">' + t("The cascade", "A cascata") + " …</div>" +
          line(t("Where it went", "Para onde foi"), "") + line(t("Housing", "Moradia"), eur(-cur.cats.housing)) + line(t("Groceries", "Mercado"), eur(-cur.cats.groceries)) + line(t("Eating out", "Comer fora"), eur(-eat)) +
          '<div class="op-mini">' + t("All of it →", "Tudo →") + "</div>" + tabs(0) + "</div>",
          t("No new place. Desktop: also a line under Month in the sidebar. ", "Nenhum lugar novo. Desktop: também uma linha abaixo de Mês na barra lateral. ") + '<a href="' + lang("month.html") + '">' + t("See it", "Ver") + "</a>", true),
        alt(t("A sixth place", "Um sexto lugar"), '<div class="op-phone"><b>' + t("Analytics", "Análises") + '</b><div class="op-mini">' + t("Spent so far", "Gasto até agora") + " " + eur(cur.spent) + "</div>" + line(t("Housing", "Moradia"), eur(-cur.cats.housing)) + line("…", "") + tabs(1, "+") + "</div>",
          t("Its own tab. On the phone one of the four moves to a “···” menu (Accounts or Review).", "Uma aba própria. No celular um dos quatro vai para um menu “···” (Contas ou Revisão).")),
        alt(t("A tab inside Month", "Uma aba dentro do Mês"), '<div class="op-phone"><div class="op-tabs" style="border:0;padding:0"><b>' + t("The month", "O mês") + "</b><span>" + t("Analytics", "Análises") + '</span></div><b>' + t("Free now", "Livre agora") + " " + eur(pr.free) + '</b><div class="op-mini">' + t("The cascade", "A cascata") + " …</div>" + tabs(0) + "</div>",
          t("Two tabs at the top of Month: the cascade and analytics. Nothing new in the navigation, but one more tap from the cascade.", "Duas abas no topo do Mês: a cascata e as análises. Nada novo na navegação, mas um toque a mais a partir da cascata."))]));

    out.push(q(14, t("Where it went under the month: how many categories", "Para onde foi embaixo do mês: quantas categorias"),
      t("The section under the cascade, on the phone. All categories are always on the analytics screen.", "A seção embaixo da cascata, no celular. Todas as categorias estão sempre na tela de análises."), [
        alt(t("3 and the rest", "3 e o resto"), '<div class="op-inline">' + V.where("3") + '</div>', '<a href="' + lang("month.html?where=3") + '">' + t("Open", "Abrir") + "</a>", true),
        alt("5", '<div class="op-inline">' + V.where("5") + '</div>', '<a href="' + lang("month.html?where=5") + '">' + t("Open", "Abrir") + "</a>"),
        alt(t("The proportion bar only", "Só a barra de proporção"), '<div class="op-inline">' + V.where("bar") + '</div>', '<a href="' + lang("month.html?where=bar") + '">' + t("Open", "Abrir") + "</a>")]));

    out.push(q(3, t("How the rest of the period is projected", "Como o resto do período é projetado"),
      t("December, day 22. The same Free now, ", "Dezembro, dia 22. O mesmo Livre agora, ") + eur(pr.free) + t(", three ways to say where it lands.", ", três jeitos de dizer onde ele para."), [
        alt(t("Plan + usual unplanned", "Plano + fora do plano habitual"), '<div class="op-big">' + eur(pr.freeAtClose) + '</div><div class="op-mini">' + t("Free at close", "Livre no fechamento") + "</div>" +
          line(t("Usual unplanned, day 23 to 30", "Fora do plano habitual, dia 23 a 30"), eur(-pr.rest)),
          t("Median of the last 6 periods after the same day. Pace (rough) until 3 have closed; nothing before day 5.", "Mediana dos últimos 6 períodos depois do mesmo dia. Ritmo (aproximada) até 3 fecharem; nada antes do dia 5."), true),
        alt(t("Always the current pace", "Sempre o ritmo atual"), '<div class="op-big">' + eur(pace.freeAtClose) + '</div><div class="op-mini">' + t("Free at close", "Livre no fechamento") + "</div>" +
          line(eur(pace.unplSoFar) + " ÷ 22 × 8", eur(-pace.rest)),
          t("Simple to explain, needs no history; swings with one big day early in the period.", "Simples de explicar, não precisa de histórico; oscila com um dia grande no começo do período.")),
        alt(t("Plan only", "Só o plano"), '<div class="op-big">' + eur(plan.freeAtClose) + '</div><div class="op-mini">' + t("Free at close", "Livre no fechamento") + "</div>" +
          line(t("Unplanned still to come", "Fora do plano ainda por vir"), eur(0)),
          t("The same as Free now: assumes nothing unplanned happens. Too kind, almost always.", "O mesmo que o Livre agora: supõe que nada fora do plano acontece. Otimista demais, quase sempre."))]));

    var lo = pr.low - 3000, hi = pr.high + 3000, pos = function (v) { return Math.round((v - lo) / (hi - lo) * 100); };
    out.push(q(4, t("One figure or a range", "Um número ou um intervalo"),
      t("The projection card on the phone.", "O cartão da projeção no celular."), [
        alt(t("One figure", "Um número"), '<div class="op-mini">' + t("December, at close · estimate", "Dezembro, no fechamento · estimativa") + '</div><div class="op-big">' + eur(pr.freeAtClose) + '</div><div class="op-mini">' + t("Free at close, at this pace", "Livre no fechamento, neste ritmo") + "</div>", "", true),
        alt(t("A range", "Um intervalo"), '<div class="op-mini">' + t("December, at close · estimate", "Dezembro, no fechamento · estimativa") + '</div><div class="op-big">' + eur(pr.low) + " – " + eur(pr.high) + "</div>" +
          '<div class="op-range" aria-hidden="true"><i style="left:' + pos(pr.low) + "%;width:" + (pos(pr.high) - pos(pr.low)) + '%"></i><b style="left:' + pos(pr.freeAtClose) + '%"></b></div>' +
          '<div class="op-mini">' + t("Most likely about ", "Mais provável cerca de ") + eur(pr.freeAtClose) + t(". Between the 25th and 75th percentile of past unplanned spending.", ". Entre os percentis 25 e 75 do gasto fora do plano passado.") + "</div>",
          t("Honest about the doubt; busier, and two numbers to read instead of one.", "Honesto sobre a dúvida; mais carregado, e dois números para ler em vez de um."))]));

    var six = []; for (var i = A.CUR - 5; i < A.CUR; i++) six.push(i);
    function series(fn, unit) {
      return six.map(function (i) { var p = A.PERIODS[i]; return line(p.short + " · " + p.len + t(" days", " dias"), short(fn(i))); }).join("");
    }
    out.push(q(5, t("Periods of different lengths", "Períodos de tamanhos diferentes"),
      t("Payday to payday: from 28 to 34 days here.", "De salário a salário: de 28 a 34 dias aqui."), [
        alt(t("Totals per period", "Totais por período"), series(function (i) { return A.period(i).spent; }), t("What was spent. The open period is compared with the others at the same day.", "O que foi gasto. O período aberto é comparado com os outros no mesmo dia."), true),
        alt(t("Normalised to 30 days", "Normalizado para 30 dias"), series(function (i) { return A.per30(i); }), t("Smoother, but amounts that were never spent: a long period looks cheaper than it was.", "Mais suave, mas valores que nunca foram gastos: um período longo parece mais barato do que foi."))]));

    out.push(q(2, t("Which year", "Qual ano"),
      t("What “2026” adds up.", "O que “2026” soma."), [
        alt(t("The 12 periods named Jan – Dec", "Os 12 períodos de jan a dez"), line(t("From", "De"), "29 " + t("Dec", "dez") + " 2025") + line(t("To", "Até"), "26 " + t("Dec", "dez") + " 2026") + line(t("Spent, so far", "Gasto, até agora"), eur(-y.soFar.spent)),
          t("Equals the sum of the periods the month screen shows. Starts and ends on paydays, not on 1 January.", "Igual à soma dos períodos que a tela do mês mostra. Começa e termina em dias de salário, não em 1º de janeiro."), true),
        alt(t("The calendar year", "O ano do calendário"), line(t("From", "De"), "1 " + t("Jan", "jan") + " 2026") + line(t("To", "Até"), "31 " + t("Dec", "dez") + " 2026") + line(t("Spent, so far", "Gasto, até agora"), t("differs", "difere")),
          t("What a tax form asks. Cuts January's and December's periods in two, so the year disagrees with the month there.", "O que a declaração de imposto pede. Corta os períodos de janeiro e dezembro ao meio, então o ano discorda do mês nesses pontos."))]));

    function flagged(k, min) {
      return A.CATS.filter(function (c) { var u = cur.usualCat[c.id]; return c.id !== "none" && u != null && cur.cats[c.id] > k * u && cur.cats[c.id] - u >= min; }).map(function (c) { return mark("half", T.half) + " " + esc(c.name) + " " + short(cur.cats[c.id]) + t(" vs ", " vs ") + short(cur.usualCat[c.id]); });
    }
    function flagList(k, min) { var l = flagged(k, min); return l.length ? l.map(function (x) { return '<div class="op-line"><span>' + x + "</span></div>"; }).join("") : '<div class="op-mini">' + t("Nothing marked", "Nada marcado") + "</div>"; }
    out.push(q(6, t("The usual, and what is above it", "O habitual, e o que está acima dele"),
      t("December by day 22, against the median of the last 6 periods by day 22.", "Dezembro até o dia 22, contra a mediana dos últimos 6 períodos até o dia 22."), [
        alt("> 1.5 × " + t("and", "e") + " ≥ €50", flagList(1.5, 5000), t("The thresholds of the month's “heavier than usual”: the two never disagree.", "Os limites do “mais pesado que o normal” do mês: os dois nunca discordam."), true),
        alt("> 1.25 × " + t("and", "e") + " ≥ €20", flagList(1.25, 2000), t("More sensitive: more marks, more noise.", "Mais sensível: mais marcas, mais ruído.")),
        alt(t("A setting", "Um ajuste"), '<div class="op-mini">' + t("Settings → Analytics", "Ajustes → Análises") + "</div>" + line(t("Mark when above", "Marcar quando acima de"), "1.5 ×") + line(t("and at least", "e pelo menos"), "€50"),
          t("Each person chooses; one more setting to explain.", "Cada pessoa escolhe; um ajuste a mais para explicar."))]));

    var o = A.OTHER[0];
    out.push(q(7, t("Other currencies", "Outras moedas"),
      t("A gift paid in reais from a BRL account, before Rahvo has exchange rates.", "Um presente pago em reais de uma conta em BRL, antes de o Rahvo ter câmbio."), [
        alt(t("Left out, with a note", "Fora, com um aviso"), line(t("Spent", "Gasto"), eur(-cur.spent)) + '<div class="op-mini">' + mark("ring", "var(--ink-3)") + t(" Also 1 transaction in BRL, R$ 300.00, not included", " Também 1 transação em BRL, R$ 300,00, fora dos totais") + "</div>",
          t("Then converted at the booked date's rate, once rates exist (spec 03, decision 7).", "Depois convertida pelo câmbio da data, quando houver câmbio (spec 03, decisão 7)."), true),
        alt(t("One view per currency", "Uma visão por moeda"), '<div class="op-tabs" style="border:0;padding:0;justify-content:flex-start;gap:16px"><b>EUR</b><span>BRL</span></div>' + line(t("Spent", "Gasto"), eur(-cur.spent)) + '<div class="op-mini">' + t("BRL: Spent R$ 300.00 · Gifts", "BRL: Gasto R$ 300,00 · Presentes") + "</div>",
          t("Never converted, never a wrong rate; but no single total of what you spent.", "Nunca convertido, nunca um câmbio errado; mas nenhum total único do que você gastou."))]));

    out.push(q(8, t("Plan against actual in analytics", "Plano contra real nas análises"),
      t("Eating out, December so far. Its envelope in the plan is ", "Comer fora, dezembro até agora. O envelope dele no plano é ") + eur(12000) + ".", [
        alt(t("No: the month owns it", "Não: o mês cuida disso"), line(t("Eating out", "Comer fora"), eur(-eat)) + '<div class="op-mini">' + t("usually ", "normalmente ") + eur(eatU) + t(" by now", " até agora") + "</div>", t("Analytics compares with the past, the month with the plan. One question each.", "As análises comparam com o passado, o mês com o plano. Uma pergunta cada."), true),
        alt(t("Yes, when they match", "Sim, quando coincidem"), line(t("Eating out", "Comer fora"), eur(-eat)) + '<span class="op-bar" aria-hidden="true"><i style="width:100%"></i><i class="op-bar__plan" style="width:' + Math.round(12000 / eat * 100) + '%"></i></span>' + '<div class="op-mini">' + t("envelope ", "envelope ") + eur(12000) + " · " + t("over by ", "estourou ") + eur(eat - 12000) + "</div>",
          t("Only when one variable item is exactly one category. Two comparisons on one line.", "Só quando um item variável é exatamente uma categoria. Duas comparações numa linha."))]));

    var cps = {}; (cur.txs.eating || []).forEach(function (x) { cps[x.cp] = (cps[x.cp] || 0) - x.amount; });
    var top = Object.keys(cps).sort(function (a, b) { return cps[b] - cps[a]; }).slice(0, 3);
    out.push(q(9, t("Other ways to cut it", "Outros cortes"),
      t("Category is always first. What else?", "Categoria vem sempre primeiro. O que mais?"), [
        alt(t("Top 5 inside a category, filter by account", "Os 5 maiores dentro da categoria, filtro por conta"), '<div class="op-mini">' + t("Eating out · where", "Comer fora · onde") + "</div>" + top.map(function (k) { return line(esc(k), eur(-cps[k])); }).join(""), '<a href="' + lang("category.html") + '">' + t("See it", "Ver") + "</a>", true),
        alt(t("Where I spend the most, a view of its own", "Onde mais gasto, uma visão própria"), (function () {
          var all = {}; A.CATS.forEach(function (c) { (cur.txs[c.id] || []).forEach(function (x) { all[x.cp] = (all[x.cp] || 0) - x.amount; }); });
          return Object.keys(all).sort(function (a, b) { return all[b] - all[a]; }).slice(0, 3).map(function (k, n) { return line((n + 1) + " · " + esc(k), eur(-all[k])); }).join("");
        })(),
          t("Every counterparty across categories. Rent always wins, so it says little.", "Todas as contrapartes entre categorias. O aluguel sempre ganha, então diz pouco.")),
        alt(t("No counterparties", "Sem contrapartes"), line(t("Restaurants", "Restaurantes"), eur(-cur.subs.eating.restaurants)) + line(t("Lunch at work", "Almoço no trabalho"), eur(-cur.subs.eating.lunch)), t("Sub-categories and transactions only. Simpler; you read the names yourself.", "Só subcategorias e transações. Mais simples; você lê os nomes."))]));

    out.push(q(10, t("Income", "Receitas"),
      t("What Came in shows when it is opened.", "O que Entrou mostra quando é aberto."), [
        alt(t("By source", "Por origem"), line(t("Main income", "Renda principal"), plus(cur.inMain)) + line(t("Other income", "Outras receitas"), plus(cur.inOther)), t("Main income and the rest. Enough for one salary.", "Renda principal e o resto. Suficiente para um salário."), true),
        alt(t("Income categories", "Categorias de receita"), line(t("Salary", "Salário"), plus(cur.inMain)) + line(t("Sales", "Vendas"), plus(cur.inOther)) + line(t("Refunds", "Reembolsos"), plus(0)), t("Only if the categories spec (05) gives income its own categories.", "Só se o spec de categorias (05) der categorias às receitas."))]));

    out.push(q(11, t("Balances over time · decided", "Saldos ao longo do tempo · decidida"),
      t("How much was in each account, period by period. Decided on the PR: not in analytics; balances over time belong to net worth, spec 09.", "Quanto havia em cada conta, período a período. Decidida no PR: fora das análises; saldos ao longo do tempo ficam no patrimônio, spec 09."), [
        alt(t("Not here", "Não aqui"), '<div class="op-mini">' + t("Analytics is about flows: in, spent, kept. Balances over time are in net worth (spec 09).", "As análises são sobre fluxos: entrou, gasto, guardado. Saldos ao longo do tempo ficam no patrimônio (spec 09).") + "</div>", "", "decided"),
        alt(t("A line per account", "Uma linha por conta"), (function () {
          var v = [8, 12, 15, 17, 21, 24], s = "";
          v.forEach(function (n, k) { for (var j = 0; j < Math.round(n / 4); j++) s += DM.cell("circle", k * 2, 6 - j, T.circle); });
          return '<svg viewBox="-0.5 0 12 7" style="width:100%;height:90px" aria-hidden="true">' + s + '</svg><div class="op-mini">Wise Jar · ' + t("Jul – Dec", "jul – dez") + "</div>";
        })(), t("From spec 02's derived balances. One more chart on a screen that already has three questions.", "Dos saldos derivados do spec 02. Mais um gráfico numa tela que já tem três perguntas."))]));

    out.push(q(12, t("The partial first period", "O primeiro período parcial"),
      t("History started on 9 January, mid-period.", "O histórico começou em 9 de janeiro, no meio do período."), [
        alt(t("Shown, marked partial", "Mostrado, marcado parcial"), '<div class="op-mini">' + mark("ring", T.triangle) + " JAN* " + short(A.period(0).spent) + " · " + t("partial, left out of every usual", "parcial, fora de todo habitual") + "</div>", '<a href="' + lang("closed.html?p=0") + '">' + t("See January", "Ver janeiro") + "</a>", true),
        alt(t("Hidden", "Escondido"), '<div class="op-mini">' + t("The series starts in February. January's transactions are still in Transactions.", "A série começa em fevereiro. As transações de janeiro continuam em Transações.") + "</div>", t("Cleaner; but the year then doesn't add up to what you spent.", "Mais limpo; mas aí o ano não soma o que você gastou."))]));

    out.push(q(13, t("Yearly and irregular bills", "Contas anuais e irregulares"),
      t("A €480 car insurance paid every March. In no median of 6, so not in the projection.", "Um seguro do carro de € 480 pago todo março. Em nenhuma mediana de 6, então fora da projeção."), [
        alt(t("Not projected, and said", "Não projetado, e dito"), '<div class="op-mini">' + mark("half", T.half) + t(" Not projected: yearly bills that are not in the plan.", " Não projetado: contas anuais que não estão no plano.") + "</div>", '<a href="' + lang("year.html") + '">' + t("See the year", "Ver o ano") + "</a>", true),
        alt(t("Yearly plan items", "Itens anuais no plano"), line(t("Car insurance · every March", "Seguro do carro · todo março"), eur(-48000)), t("A change to specs 01 and 04: plan items are per period today.", "Uma mudança nos specs 01 e 04: itens do plano são por período hoje.")),
        alt(t("A usual per year", "Um habitual por ano"), line(t("Usual per year, last 12", "Habitual por ano, últimos 12"), eur(-48000)), t("Found in the past 12 periods per category. Needs a year of history.", "Encontrado nos últimos 12 períodos por categoria. Precisa de um ano de histórico."))]));

    out.push(q(15, t("Saving still to come: Spent or Kept?", "Poupança ainda por vir: Gasto ou Guardado?"),
      t("Not in the spec's list: its projection counts the plan still to come, and the plan has saving. The mockups count saving in Kept.", "Fora da lista do spec: a projeção conta o plano ainda por vir, e o plano tem poupança. Os protótipos contam a poupança em Guardado."), [
        alt(t("In Kept", "Em Guardado"), line(t("Spent at close", "Gasto no fechamento"), eur(-pr.spentAtClose)) + line(t("Kept at close", "Guardado no fechamento"), eur(-E.SAVING)), t("Kept is never spending, as everywhere else in analytics.", "Guardado nunca é gasto, como em todo o resto das análises."), true),
        alt(t("In Spent, as the spec reads", "Em Gasto, como o spec diz"), line(t("Spent at close", "Gasto no fechamento"), eur(-(pr.spentAtClose + pr.savingLeft))) + line(t("Kept at close", "Guardado no fechamento"), eur(-cur.keptTotal)), t("The spec's formula, word for word. Saving would show as spending.", "A fórmula do spec, ao pé da letra. A poupança apareceria como gasto."))]));

    /* The late-salary December, drawn inline in each version (no iframe). */
    var keep = { today: A.S.today, late: A.S.late }, charts = {};
    V.late(); ["cells", "bars", "diff"].forEach(function (k) { charts[k] = V.trend(k); });
    A.S.today = keep.today; A.S.late = keep.late;
    var fr = function (alt) { return '<div class="op-inline op-inline--trend">' + charts[alt || "cells"] + "</div>"; };
    var op = function (alt) { var u = lang("late.html" + (alt ? "?alt=" + alt : "")); return '<a href="' + u + '">' + t("Open (phone)", "Abrir (celular)") + "</a> · " + t("on a wide window it shows 12 periods", "numa janela larga mostra 12 períodos"); };
    out.push(q(16, t("Spent per period: how to draw it", "Gasto por período: como desenhar"),
      t("Asked on the PR: the ▲ and ○ cells don't make it clear what is happening. Three versions of the same series (the late-salary December), to choose one.", "Pedido no PR: as células ▲ e ○ não deixam claro o que está acontecendo. Três versões da mesma série (o dezembro do salário atrasado), para escolher uma."), [
        alt(t("Cells (the current one)", "Células (a atual)"), fr(""), t("One ▲ per €200, ○ up to the projection, a dashed usual. Matches the cascade's dot matrix. ", "Um ▲ por € 200, ○ até a projeção, o habitual tracejado. Combina com a matriz de pontos da cascata. ") + op("")),
        alt(t("Bars", "Barras"), fr("bars"), t("A solid bar per period with its amount on top; December solid so far and pale up to its estimate; the usual dashed. ", "Uma barra sólida por período com o valor em cima; dezembro sólido até agora e claro até a estimativa; o habitual tracejado. ") + op("bars")),
        alt(t("Against the usual", "Contra o habitual"), fr("diff"), t("A row per period: how far above (yellow) or below (grey) the usual it ended. Answers “is it changing?” directly; hides the totals' size. Without a usual it falls back to the bars. ", "Uma linha por período: quanto acima (amarelo) ou abaixo (cinza) do habitual ele terminou. Responde “está mudando?” direto; esconde o tamanho dos totais. Sem habitual, volta para as barras. ") + op("diff"))]));

    return out.join("");
  }

  document.addEventListener("DOMContentLoaded", function () {
    V = window.rahvoAnViews; A = window.rahvoAn; E = A.E; t = A.t; eur = E.eur; plus = E.plus; DM = window.rahvoDM; T = DM.tint;
    document.documentElement.lang = t("en", "pt-BR");
    document.querySelector("h1").textContent = t("Analytics: the open decisions", "Análises: as decisões em aberto");
    document.querySelector(".lead").textContent = t("Spec 06 leaves these for the operator. Each one shows its alternatives side by side, with the same December as the other pages. The framed one is what the spec assumes and the other pages show.",
      "O spec 06 deixa estas para o operador. Cada uma mostra suas alternativas lado a lado, com o mesmo dezembro das outras páginas. A emoldurada é o que o spec supõe e o que as outras páginas mostram.");
    document.querySelector(".op-back").textContent = t("← All the screens", "← Todas as telas");
    document.querySelector(".op-back").setAttribute("href", lang("index.html"));
    document.getElementById("op-main").innerHTML = build();
    var b = document.createElement("button");
    b.type = "button"; b.textContent = t("EN → PT", "PT → EN");
    b.addEventListener("click", E.switchLang);
    var m = document.querySelector(".mock"); if (m) m.appendChild(b);
  });
})();
