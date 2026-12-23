/*
 * Rahvo mockups, issue #49: investments with Trading 212 (spec 08). The
 * screens, panels and the page of open decisions side by side. Not app code.
 *
 * <body data-view="accounts|investment|dividends|month|review|compare"
 *       data-start="…"> picks the screen and the state it opens in.
 * Data: inv-data.js. Language and money: ../entry/assets/data.js.
 */
(function () {
  "use strict";
  var DM = window.rahvoDM, T = DM.tint, E = window.rahvoEntry, I = window.rahvoInv;
  var t = E.t, eur = E.eur, plus = E.plus, day = E.day;
  var DOT = "var(--dot)";
  var view, start, main, aside, sheet, ui = { mode: null };
  var wide = window.matchMedia("(min-width: 1100px)");
  function beside() { return wide.matches && (view === "investment" || view === "month" || view === "dividends"); }

  /* ------------------------------------------------------------ fragments */
  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function mark(shape, fill, size) {
    var s = size || 16;
    return '<svg class="dm" viewBox="0 0 1 1" style="height:' + s + "px;width:" + s + 'px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || T[shape]) + "</svg>";
  }
  function money(n, cur) { return (n < 0 ? "−" : "") + new Intl.NumberFormat(t("en", "pt-BR"), { style: "currency", currency: cur }).format(Math.abs(n) / 100); }
  function price(s, cur) { return new Intl.NumberFormat(t("en", "pt-BR"), { style: "currency", currency: cur, maximumFractionDigits: 4 }).format(+s); }
  function qty(q) { return new Intl.NumberFormat(t("en", "pt-BR"), { maximumFractionDigits: 4 }).format(+q); }
  function dayYear(iso) { return new Intl.DateTimeFormat(t("en-GB", "pt-BR"), { day: "numeric", month: "short", year: "numeric", timeZone: "UTC" }).format(new Date(iso + "T00:00:00Z")).replace(/\./g, "").replace(/ de /g, " "); }
  function sums(rows) {
    return '<dl class="mo-sum">' + rows.map(function (r) { return "<div" + (r[2] ? ' class="is-total"' : "") + "><dt>" + r[0] + '</dt><dd class="amount">' + r[1] + "</dd></div>"; }).join("") + "</dl>";
  }
  function fields(rows) { return '<dl class="en-fields">' + rows.map(function (r) { return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>"; }).join("") + "</dl>"; }
  function line(lead, title, meta, trail, attrs, cls) {
    var tag = attrs ? "button" : "div";
    return '<li><' + tag + (attrs ? ' type="button" ' + attrs : "") + ' class="lrow' + (attrs ? " en-row" : "") + (cls || "") + '"><span class="lrow__lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title +
      '</span><span class="lrow__meta d-block">' + meta + "</span></span>" + (trail ? '<span class="lrow__trail">' + trail + "</span>" : "") + "</" + tag + "></li>";
  }
  function list(rows) { return '<div class="card card--flush"><ul class="list">' + rows.join("") + "</ul></div>"; }
  function section(title, inner, side) {
    return '<section><div class="section-title"><h2>' + title + "</h2>" + (side || "") + "</div>" + inner + "</section>";
  }
  function head(over, title) {
    return '<div class="en-head"><div><p class="overline">' + over + '</p><h2 id="panel-t">' + title + "</h2></div>" +
      '<button class="icon-btn" type="button" data-do="close" aria-label="' + t("Close", "Fechar") + '">✕</button></div>';
  }
  function btn(act, label, kind) { return '<button class="btn' + (kind ? " btn--" + kind : "") + '" type="button" data-do="' + act + '">' + label + "</button>"; }
  function acts(inner) { return '<div class="en-acts">' + inner + "</div>"; }
  function pair(a, b) { return '<div class="en-acts__row">' + a + b + "</div>"; }
  function banner(kind, lead, html, actions) {
    return '<div class="banner mo-signal' + (kind ? " banner--" + kind : "") + '" role="status"><span class="mo-signal__mark" aria-hidden="true">' + lead + '</span><div class="grow">' + html +
      (actions ? '<div class="mo-signal__acts">' + actions + "</div>" : "") + "</div></div>";
  }
  function moAct(label, act, href) { return href ? '<a class="mo-act" href="' + href + '">' + label + "</a>" : '<button type="button" class="mo-act" data-do="' + act + '">' + label + "</button>"; }
  var T212 = '<span class="iv-logo" aria-hidden="true">T2</span>';
  var ACCOUNT = t("Trading 212 Invest", "Trading 212 Invest");
  function asOf() { return t("as of " + I.AS_OF, "às " + I.AS_OF); }

  /* What each cash movement is, as the list shows it */
  function moveName(x) {
    if (x.type === "deposit") return t("Deposit", "Depósito");
    if (x.type === "withdraw") return t("Withdrawal", "Saque");
    if (x.type === "interest") return t("Interest on cash", "Juros sobre o caixa");
    if (x.type === "fee") return t("Fee", "Taxa");
    return pos(x.tk).name + " · " + t("dividend", "dividendo");
  }
  function moveShape(x) { return x.type === "deposit" ? "vbar" : x.type === "withdraw" ? "vbar" : x.type === "fee" ? "quarter" : "circle"; }
  function moveMeta(x) {
    if (x.type === "deposit") return t("Saving · from Checking", "Poupança · da Conta corrente");
    if (x.type === "withdraw") return t("Taken from savings · to Checking", "Tirado da poupança · para a Conta corrente");
    if (x.type === "dividend") return x.shares + t(" shares · stays in the account", " cotas · fica na conta");
    return t("Stays in the account", "Fica na conta");
  }
  function moveRow(x) {
    return line(mark(moveShape(x)), esc(moveName(x)), day(x.date) + " · " + moveMeta(x),
      '<span class="amount' + (x.amount > 0 && x.type !== "deposit" ? " amount--in" : "") + '">' + plus(x.amount) + "</span>");
  }
  function pos(tk) { return I.POSITIONS.filter(function (p) { return p.tk === tk; })[0]; }

  /* ------------------------------------------------- chart: value over time
   * The approved balance line (charts.html, 8): ● the value, one cell a week,
   * over a faint area; ▬ what was put in, net. Nothing before the history
   * start: those cells stay as faint dots. */
  function valueChart(opts) {
    opts = opts || {};
    var s = I.weekly(), rows = 12, step = 75000, body = "", lead = 5, W = s.length + lead;
    function yOf(v) { return Math.max(0, Math.min(rows - 1, rows - 1 - Math.round(v / step))); }
    for (var x = 0; x < lead; x++) for (var y = 0; y < rows; y++) body += DM.cell("circle", x, y, DOT).replace('r=".42"', 'r=".1"');
    s.forEach(function (p, i) {
      var xx = i + lead, yv = yOf(p.value), yn = yOf(p.net), last = i === s.length - 1;
      for (var yy = yv + 1; yy < rows; yy++) body += '<g transform="translate(' + (xx + .5) + " " + (yy + .5) + ') scale(.6) translate(' + -(xx + .5) + " " + -(yy + .5) + ')">' + DM.cell("circle", xx, yy, "color-mix(in srgb, var(--c-green) 22%, transparent)") + "</g>";
      if (yn !== yv) body += DM.cell("bar", xx, yn, "var(--ink-2)");
      body += '<g class="ch__hit" tabindex="0" data-tip="' + day(p.date) + " · " + eur(p.value) + '"><rect x="' + xx + '" y="' + yv + '" width="1" height="1" fill="transparent"/>' + DM.cell("circle", xx, yv, last ? "var(--ink)" : T.circle) + "</g>";
    });
    return '<div class="ch-plot"><div class="ch-axis"><span>€8k</span><span>€4k</span><span>€0</span></div>' +
      '<svg class="ch__svg ch__svg--wide" viewBox="-0.15 -0.15 ' + (W + .3) + " " + (rows + .3) + '" role="img" aria-label="' +
      t("Worth " + eur(I.TOTAL) + " today; " + eur(I.NET_IN) + " put in, net. History from " + dayYear(I.START), "Vale " + eur(I.TOTAL) + " hoje; " + eur(I.NET_IN) + " colocados, líquido. Histórico desde " + dayYear(I.START)) + '">' + body + "</svg>" +
      '<p class="ch-key">' + t("● worth, one cell a week · ▬ put in, net · · before " + day(I.START) + ": no history", "● quanto vale, uma célula por semana · ▬ colocado, líquido · · antes de " + day(I.START) + ": sem histórico") + "</p></div>";
  }

  /* --------------------------------------------- hero: what it is worth */
  function figure(n, h) {
    var parts = (Math.abs(n) / 100).toFixed(2).split("."), int = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, t(",", "."));
    return '<span class="figure" role="img" aria-label="' + eur(n) + '"><span class="figure__cur">' + DM.svg((n < 0 ? "−" : "") + "€", { height: Math.round(h * .5) + "px" }) + "</span>" +
      '<span class="figure__int">' + DM.svg(int, { height: h + "px", shape: "square" }) + '</span><span class="figure__dec">' + DM.svg(t(".", ",") + parts[1], { height: Math.round(h * .5) + "px" }) + "</span></span>";
  }
  function hero(o) {
    o = o || {};
    var when = o.when || t("Worth now · " + asOf(), "Vale agora · " + asOf());
    return '<section class="card hero mo-hero iv-hero" aria-labelledby="worth"><div class="mo-hero__btn"><span class="overline" id="worth">' + when + "</span>" +
      '<span class="mo-hero__fig">' + figure(I.TOTAL, o.small ? 32 : 44) + "</span></div>" +
      '<ul class="mo-hero__facts"><li><b>' + eur(I.CASH) + "</b> " + t("cash", "caixa") + "</li><li><b>" + eur(I.INVESTED) + "</b> " + t("invested", "investido") + "</li>" +
      (o.pl ? '<li><b class="amount--in">' + plus(I.REPORTED.unrealized) + "</b> " + t("open gain, per Trading 212", "ganho em aberto, segundo a Trading 212") + "</li>" : "") + "</ul></section>";
  }
  function moneyInOut(o) {
    o = o || {};
    var rows = [[t("Put in", "Colocado"), eur(I.PUT_IN)], [t("Taken out", "Retirado"), eur(-I.TAKEN_OUT)], [t("Put in, net", "Colocado, líquido"), eur(I.NET_IN), true]];
    var out = sums(rows) + '<dl class="mo-sum iv-worth">' + "<div><dt>" + t("Worth now", "Vale agora") + '</dt><dd class="amount">' + eur(I.TOTAL) + "</dd></div>" +
      "<div><dt>" + t("Cost of what it holds", "Custo do que ela tem") + '</dt><dd class="amount">' + eur(I.COST) + "</dd></div></dl>";
    if (o.pl) out += '<p class="overline" style="margin-top:16px">' + t("Reported by Trading 212", "Informado pela Trading 212") + "</p>" + sums([
      [t("Open gain or loss", "Ganho ou perda em aberto"), '<span class="amount--in">' + plus(I.REPORTED.unrealized) + "</span>"],
      [t("Realised gain or loss", "Ganho ou perda realizado"), eur(I.REPORTED.realized)]]) +
      '<p class="mo-detail__foot">' + t("Trading 212's figures, as it reports them. Rahvo works none of them out.", "Números da Trading 212, como ela informa. O Rahvo não calcula nenhum deles.") + "</p>";
    else out += '<p class="mo-detail__foot">' + t("What the money moved and what it is worth. Rahvo shows no performance figure.", "O que o dinheiro moveu e quanto vale. O Rahvo não mostra número de rendimento.") + "</p>";
    return out;
  }

  /* ---------------------------------------------------- screen: accounts */
  function accountsHTML() {
    var fresh = start === "connected", none = start === "accounts" && false;
    var invest = fresh
      ? line(T212, ACCOUNT, t("First sync · reading the history…", "Primeira sincronização · lendo o histórico…"), '<span class="chip chip--warn">' + t("Syncing", "Sincronizando") + "</span>")
      : line(T212, ACCOUNT, t("Cash and 4 holdings · " + asOf(), "Caixa e 4 ativos · " + asOf()), '<span class="num d-block">' + eur(I.TOTAL) + "</span>", 'data-go="portfolio.html"');
    return section(t("Bank connections", "Conexões com bancos"), list([
      line("BK", t("Your bank", "Seu banco"), t("Checking and Card · synced 5 min ago", "Conta corrente e Cartão · sincronizado há 5 min"), '<span class="chip chip--ok">' + t("Active", "Ativa") + "</span>")])) +
      section(t("Investments", "Investimentos"), list([invest,
        line(mark("ring", "var(--ink-3)"), t("Add another Trading 212 account", "Adicionar outra conta da Trading 212"), t("A Stocks ISA has its own key", "Uma Stocks ISA tem a própria chave"), "", 'data-do="connect"')]),
        fresh ? "" : '<span class="amount">' + eur(I.TOTAL) + "</span>") +
      section(t("Kept by hand", "Mantidas à mão"), list([
        line(mark("square"), t("Cash", "Dinheiro"), t("5 transactions · last on ", "5 transações · última em ") + day("2026-12-16"), ""),
        line(mark("square"), t("Meal card", "Vale-refeição"), t("4 transactions · last on ", "4 transações · última em ") + day("2026-12-17"), "")]));
  }

  /* ------------------------------------------------ panel: what to add */
  function addPanel() {
    function opt(lead, title, meta, act) { return line(lead, title, meta, window.rahvoIcon("chevron"), 'data-do="' + act + '"'); }
    return '<div class="en-form">' + head(t("Accounts", "Contas"), t("Add an account", "Adicionar uma conta")) +
      '<div class="card card--flush"><ul class="list">' +
      opt("BK", t("A bank", "Um banco"), t("Sign in at your bank; its accounts sync on their own", "Entre no seu banco; as contas sincronizam sozinhas"), "close") +
      opt(T212, "Trading 212", t("Invest or Stocks ISA · with an API key, read-only", "Invest ou Stocks ISA · com uma chave de API, só leitura"), "connect") +
      opt(mark("square"), t("Kept by hand", "Mantida à mão"), t("Cash, a meal card: what nothing syncs", "Dinheiro, vale-refeição: o que nada sincroniza"), "close") +
      '</ul></div><div class="en-pad"></div></div>';
  }

  /* ------------------------------------------------ panel: connect T212 */
  var SCOPES = [
    ["account", t("Account data", "Dados da conta")], ["portfolio", t("Portfolio", "Portfólio")],
    ["history:orders", t("History · Orders", "Histórico · Ordens")], ["history:dividends", t("History · Dividends", "Histórico · Dividendos")],
    ["history:transactions", t("History · Transactions", "Histórico · Transações")], ["metadata", t("Metadata", "Metadados")]
  ];
  function scopeList(state) {
    return '<ul class="iv-scopes">' + SCOPES.map(function (s) {
      var st = state ? state[s[0]] || "ok" : "need";
      var m = st === "ok" ? mark("square", T.circle, 12) : st === "bad" ? mark("diamond", T.diamond, 12) : st === "wait" ? mark("ring", "var(--ink-3)", 12) : mark("ring", "var(--ink-2)", 12);
      return '<li class="iv-scope--' + st + '">' + m + "<span>" + s[1] + "</span>" + (st === "bad" ? '<b class="iv-scope__why">' + t("not allowed", "não permitido") + "</b>" : "") + "</li>";
    }).join("") + "</ul>";
  }
  function connectPanel() {
    var d = ui.d, e = ui.err || {};
    var top = ui.replace
      ? head(ACCOUNT, t("Replace the key", "Trocar a chave"))
      : head("Trading 212", t("Connect Trading 212", "Conectar a Trading 212"));
    var steps = '<ol class="iv-steps"><li>' + t("In the Trading 212 app: <b>Settings → API (Beta) → Generate API key</b>.", "No app da Trading 212: <b>Configurações → API (Beta) → Gerar chave de API</b>.") + "</li>" +
      "<li>" + t("Turn on only these permissions. Rahvo reads; it never places an order, so leave <b>Orders: execute</b> off.", "Ligue só estas permissões. O Rahvo lê; ele nunca envia ordens, então deixe <b>Ordens: executar</b> desligado.") + scopeList(e.scopes) + "</li>" +
      "<li>" + t("Optional: restrict the key to this server's outgoing address.", "Opcional: restrinja a chave ao endereço de saída deste servidor.") + "</li>" +
      "<li>" + t("Copy the key and the secret here.", "Copie a chave e o segredo aqui.") + "</li></ol>";
    var err = e.top ? banner("bad", mark("diamond", "currentColor"), e.top) : "";
    function inp(id, label, val, err, more, hint) {
      return '<div class="field"><label class="field__label" for="' + id + '">' + label + '</label><input class="input' + (err ? " input--error" : "") + '" id="' + id + '" name="' + id + '" value="' + esc(val) + '"' + (more || "") +
        (err ? ' aria-invalid="true"' : "") + ">" + (err ? '<span class="field__error">' + err + "</span>" : hint ? '<span class="field__hint">' + hint + "</span>" : "") + "</div>";
    }
    return '<form class="en-form" novalidate>' + top + err + (ui.replace ? '<p class="small muted">' + t("The same form. The account and everything in it stay; only the key changes. It must be a key of this same Trading 212 account.", "O mesmo formulário. A conta e tudo nela continuam; só a chave muda. Precisa ser uma chave desta mesma conta da Trading 212.") + "</p>" : steps) +
      inp("key", t("API key", "Chave de API"), d.key, e.key, ' autocomplete="off" spellcheck="false"') +
      inp("secret", t("API secret", "Segredo da API"), d.secret, e.secret, ' type="password" autocomplete="off"', t("Kept encrypted on this server. Rahvo never shows it again: only the last 4 characters of the key.", "Guardado criptografado neste servidor. O Rahvo nunca o mostra de novo: só os 4 últimos caracteres da chave.")) +
      inp("expires", t("Key expires · optional", "A chave vence em · opcional"), d.expires || "", null, ' type="date"', t("Trading 212 doesn't tell Rahvo when a key ends. If you gave it an end date there, put it here: Rahvo warns you 14, 3 and 1 days before, and on the day.", "A Trading 212 não diz ao Rahvo quando uma chave vence. Se você deu uma data de fim lá, coloque aqui: o Rahvo avisa 14, 3 e 1 dia antes, e no dia.")) +
      (ui.replace ? "" :
        '<div class="field"><span class="field__label">' + t("Which money", "Qual dinheiro") + "</span>" +
        '<div class="seg mo-seg" role="radiogroup" aria-label="' + t("Environment", "Ambiente") + '"><label><input type="radio" name="env" value="live"' + (d.env === "live" ? " checked" : "") + "><span>" + t("Real money", "Dinheiro real") + '</span></label><label><input type="radio" name="env" value="demo"' + (d.env === "demo" ? " checked" : "") + "><span>" + t("Demo (practice)", "Demo (prática)") + "</span></label></div>" +
        '<span class="field__hint">' + t("Demo is Trading 212's practice account: try the flow without real money.", "Demo é a conta de prática da Trading 212: teste o fluxo sem dinheiro real.") + "</span></div>" +
        inp("label", t("Name in Rahvo", "Nome no Rahvo"), d.label, null, ' maxlength="60" autocomplete="off"', t("Invest and Stocks ISA are separate accounts, each with its own key.", "Invest e Stocks ISA são contas separadas, cada uma com a própria chave."))) +
      acts(btn("check", ui.replace ? t("Check and replace", "Verificar e trocar") : t("Check the key and connect", "Verificar a chave e conectar"))) + "</form>";
  }

  /* -------------------------------- panel: connected, first sync running */
  function connectedPanel() {
    function step(state, label, meta) {
      return '<li class="iv-run iv-run--' + state + '">' + (state === "done" ? mark("square", T.circle, 12) : state === "now" ? mark("half", T.half, 12) : mark("ring", "var(--ink-3)", 12)) + "<span><b>" + label + "</b><span>" + meta + "</span></span></li>";
    }
    return '<div class="en-form">' + head("Trading 212", t("Connected", "Conectada")) +
      banner("", mark("circle"), "<b>" + t("Key checked.", "Chave verificada.") + "</b> " + t("Every permission Rahvo needs is there. Trading 212 Invest is a new account in Rahvo, in euros.", "Todas as permissões de que o Rahvo precisa estão lá. A Trading 212 Invest é uma nova conta no Rahvo, em euros.")) +
      banner("warn", mark("half"), "<b>" + t("This key can also place orders.", "Esta chave também pode enviar ordens.") + "</b> " + t("Rahvo never does, but it is more than it needs. You can make a read-only key in Trading 212 and replace this one.", "O Rahvo nunca envia, mas é mais do que ele precisa. Você pode criar uma chave só de leitura na Trading 212 e trocar esta.")) +
      '<p class="overline" style="margin-top:8px">' + t("First sync", "Primeira sincronização") + '</p><ol class="iv-runs">' +
      step("done", t("What it is worth", "Quanto vale"), eur(I.TOTAL) + " · " + t("4 holdings", "4 ativos")) +
      step("now", t("Cash movements", "Movimentações de caixa"), t("Page 3 of about 5 · back to Apr 2026", "Página 3 de cerca de 5 · até abr 2026")) +
      step("wait", t("Dividends", "Dividendos"), t("Next", "A seguir")) + step("wait", t("Buys and sells", "Compras e vendas"), t("Next", "A seguir")) + "</ol>" +
      '<p class="small muted">' + t("Trading 212 lets Rahvo read 50 items at a time, 20 times a minute: a few years take a minute or two. You can close this; it keeps going.", "A Trading 212 deixa o Rahvo ler 50 itens por vez, 20 vezes por minuto: alguns anos levam um ou dois minutos. Pode fechar; continua sozinho.") + "</p>" +
      acts(pair(btn("close", t("Close", "Fechar"), "secondary"), '<a class="btn" href="portfolio.html">' + t("Open the account", "Abrir a conta") + "</a>")) + "</div>";
  }

  /* ----------------------------------------------- screen: the account */
  function holdingRow(p) {
    var meta = qty(p.q) + " × " + price(p.price, p.cur) + " · " + t("cost ", "custo ") + eur(p.cost);
    return line('<span class="iv-tk">' + p.tk + "</span>", esc(p.name), meta, '<span class="amount d-block">' + eur(p.value) + '</span><span class="iv-share d-block">' + Math.round(p.value / I.INVESTED * 100) + "%</span>", 'data-hold="' + p.tk + '"' + (ui.id === p.tk ? ' aria-current="true"' : ""));
  }
  function connectionCard() {
    var revoked = start === "revoked";
    return '<div class="card iv-conn"><p class="overline">' + t("Connection", "Conexão") + "</p>" + fields([
      [t("Status", "Status"), revoked ? '<span class="chip chip--bad">' + t("Key refused", "Chave recusada") + "</span>" : '<span class="chip chip--ok">' + t("Active", "Ativa") + "</span>"],
      [t("Money", "Dinheiro"), t("Real money", "Dinheiro real")],
      [t("Key", "Chave"), '<span class="num">•••• ' + I.KEY_END + "</span> · " + t("added ", "adicionada em ") + dayYear(I.KEY_ADDED)],
      [t("Expires", "Vence"), start === "expiring" ? '<span class="chip chip--warn">' + dayYear(I.KEY_EXPIRES) + "</span>" : t("No date given", "Sem data informada")],
      [t("Worth", "Valor"), t("4 times a day and when you open it · last " + I.AS_OF, "4 vezes ao dia e quando você abre · última às " + I.AS_OF)],
      [t("History", "Histórico"), revoked ? t("Stopped " + day("2026-12-18") + ", 09:00", "Parou em " + day("2026-12-18") + ", 09:00") : t("4 times a day · last 12:00", "4 vezes ao dia · última às 12:00")]]) +
      '<div class="iv-conn__acts">' + (revoked ? "" : moAct(t("Sync now", "Sincronizar agora"), "sync")) + moAct(t("Replace the key", "Trocar a chave"), "replace") + moAct(t("Remove the connection", "Remover a conexão"), "remove") + "</div></div>";
  }
  function reconcile() {
    if (start === "off") return banner("warn", mark("half"), "<b>" + t("Rahvo is " + eur(310) + " off from Trading 212's cash.", "O Rahvo está " + eur(310) + " diferente do caixa da Trading 212.") + "</b> " +
      t("Trading 212 says " + eur(I.CASH) + "; the movements Rahvo has add up to " + eur(I.CASH + 310) + ".", "A Trading 212 diz " + eur(I.CASH) + "; as movimentações que o Rahvo tem somam " + eur(I.CASH + 310) + "."), moAct(t("See what is around it", "Ver o que há em volta"), "off"));
    if (start === "revoked") return "";
    return '<p class="iv-ok">' + mark("square", T.circle, 12) + t("Cash matches Trading 212 · checked " + I.AS_OF, "O caixa bate com a Trading 212 · conferido às " + I.AS_OF) + "</p>";
  }
  function investmentHTML() {
    var dec = I.ALL.filter(function (x) { return x.date >= "2026-11-27"; });
    var top = "";
    if (start === "expiring") top = banner("warn", mark("half"), "<b>" + t("Your Trading 212 key ends on " + dayYear(I.KEY_EXPIRES) + ", in 14 days.", "Sua chave da Trading 212 vence em " + dayYear(I.KEY_EXPIRES) + ", daqui a 14 dias.") + "</b> " +
      t("Make a new one in Trading 212 and replace it here to keep syncing. Nothing is lost if it ends: syncing stops until you do.", "Crie uma nova na Trading 212 e troque aqui para continuar sincronizando. Nada se perde se ela vencer: a sincronização para até você trocar."), moAct(t("Replace the key", "Trocar a chave"), "replace"));
    if (start === "revoked") top = banner("bad", mark("diamond", "currentColor"), "<b>" + t("Trading 212 refused the key.", "A Trading 212 recusou a chave.") + "</b> " +
      t("It may have been deleted there. Nothing syncs until you give Rahvo a new one; what is here stays.", "Ela pode ter sido apagada lá. Nada sincroniza até você dar uma nova ao Rahvo; o que está aqui continua."), moAct(t("Give a new key", "Dar uma nova chave"), "replace"));
    return top + hero(start === "revoked" ? { when: t("Worth on " + day("2026-12-18") + ", 08:00 · last known", "Valor em " + day("2026-12-18") + ", 08:00 · último conhecido") } : null) + reconcile() +
      section(t("Money in, money out", "Dinheiro que entrou e saiu"), '<div class="card">' + moneyInOut() + "</div>") +
      section(t("Over time", "Ao longo do tempo"), '<div class="card">' + valueChart() + "</div>") +
      section(t("Holdings", "Ativos"), list(I.POSITIONS.map(holdingRow)) + '<p class="en-foot iv-foot">' + t("Values in euros, as Trading 212 reports them; prices in each instrument's currency. " + asOf().charAt(0).toUpperCase() + asOf().slice(1) + ".", "Valores em euros, como a Trading 212 informa; preços na moeda de cada ativo. " + asOf().charAt(0).toUpperCase() + asOf().slice(1) + ".") + "</p>",
        '<span class="amount">' + eur(I.INVESTED) + "</span>") +
      section(t("Cash movements · December", "Movimentações de caixa · dezembro"), list(dec.map(moveRow)) +
        '<p class="en-foot iv-foot"><a href="dividends.html">' + t("Dividends and interest", "Dividendos e juros") + '</a> · <a href="../entry/transactions.html">' + t("All transactions", "Todas as transações") + "</a></p>") +
      (beside() ? "" : section(t("Connection", "Conexão"), connectionCard()));
  }

  /* -------------------------------------------------- panel: a holding */
  function holdingPanel() {
    var p = pos(ui.id), fills = I.FILLS[p.tk] || [], divs = I.DIVS.filter(function (d) { return d.tk === p.tk; });
    var usd = p.cur !== "EUR";
    var fillRows = fills.map(function (f) {
      var meta = day(f.at) + " · " + qty(f.q) + " × " + price(f.price, f.cur) + (f.fee ? " · " + t("FX fee ", "taxa de câmbio ") + eur(f.fee) + t(" inside", " incluída") : "");
      return line(mark(f.side === "buy" ? "triangle" : "circle", "var(--ink-2)"), f.side === "buy" ? t("Buy", "Compra") : t("Sell", "Venda"), meta, '<span class="amount">' + eur(f.net) + "</span>");
    });
    if (I.MORE_FILLS[p.tk]) fillRows.push('<li class="lrow"><span class="lrow__body en-foot">' + t("and " + I.MORE_FILLS[p.tk] + " more buys", "e mais " + I.MORE_FILLS[p.tk] + " compras") + "</span></li>");
    return '<div class="en-form">' + head(p.kind + " · " + p.tk, esc(p.name)) +
      '<p class="mo-detail__fig amount" style="margin-top:0">' + eur(p.value) + "</p>" +
      fields([[t("Quantity", "Quantidade"), qty(p.q)], [t("Price", "Preço"), price(p.price, p.cur) + (usd ? " · " + t("in dollars", "em dólares") : "")],
        [t("Cost", "Custo"), eur(p.cost)], ["ISIN", '<span class="num">' + p.isin + "</span>"], [t("Held since", "Desde"), dayYear(p.since)]]) +
      (usd ? '<p class="small muted">' + t("Trading 212 values it in euros: " + eur(p.value) + ". Rahvo keeps no exchange rate of its own.", "A Trading 212 dá o valor em euros: " + eur(p.value) + ". O Rahvo não guarda câmbio próprio.") + "</p>" : "") +
      '<p class="overline" style="margin-top:16px">' + t("Buys and sells", "Compras e vendas") + '</p><div class="card card--flush"><ul class="list">' + fillRows.join("") + "</ul></div>" +
      '<p class="small muted">' + t("Money moving from cash into this holding, inside the account: not transactions, and never in the month.", "Dinheiro passando do caixa para este ativo, dentro da conta: não são transações, e nunca entram no mês.") + "</p>" +
      (divs.length ? '<p class="overline" style="margin-top:16px">' + t("Dividends", "Dividendos") + '</p><div class="card card--flush"><ul class="list">' + divs.slice().reverse().slice(0, 4).map(moveRow).join("") + "</ul></div>" : "") +
      '<div class="en-pad"></div></div>';
  }

  /* ------------------------------------- panel: the reconciliation gap */
  function offPanel() {
    var r = [[day("2026-12-16") + " · " + t("Deposit", "Depósito"), plus(10000)], [day("2026-12-16") + " · " + t("Buy VWRL", "Compra VWRL"), eur(-10000)],
      [day("2026-12-12") + " · Realty Income · " + t("dividend", "dividendo"), plus(221)], [day("2026-12-11") + " · Vanguard · " + t("dividend", "dividendo"), plus(1847)]];
    return '<div class="en-form">' + head(t("Cash check", "Conferência do caixa"), t(eur(310) + " off", eur(310) + " de diferença")) +
      '<p class="small muted">' + t("Cash at the last check that matched, plus every movement and every buy or sell since, should be Trading 212's cash now.", "O caixa na última conferência que bateu, mais toda movimentação e toda compra ou venda desde então, deveria ser o caixa da Trading 212 agora.") + "</p>" +
      sums([[t("Cash on " + day("2026-12-10") + ", matched", "Caixa em " + day("2026-12-10") + ", batia"), eur(12477)]].concat(r).concat([[t("Rahvo expects", "O Rahvo espera"), eur(I.CASH + 310)], [t("Trading 212 says", "A Trading 212 diz"), eur(I.CASH)], [t("Off by", "Diferença"), eur(-310), true]])) +
      '<p class="small muted">' + t("Often an item Trading 212 adds a few days late. The next sync looks back 10 days and may close the gap on its own.", "Muitas vezes é um item que a Trading 212 adiciona com alguns dias de atraso. A próxima sincronização olha 10 dias para trás e pode fechar a diferença sozinha.") + "</p>" +
      acts(pair(btn("sync", t("Sync now", "Sincronizar agora"), "secondary"), btn("close", t("Close", "Fechar"), "secondary"))) + "</div>";
  }

  /* -------------------------------------------- panel: remove the connection */
  function removePanel() {
    return '<div class="en-form">' + head(ACCOUNT, t("Remove the connection?", "Remover a conexão?")) +
      '<p class="small">' + t("Rahvo erases the key and the secret and stops syncing. The account, its transactions, its holdings and its history stay, as they were at the last sync.", "O Rahvo apaga a chave e o segredo e para de sincronizar. A conta, as transações, os ativos e o histórico continuam, como estavam na última sincronização.") + "</p>" +
      '<p class="small muted">' + t("Also delete the key in the Trading 212 app: only Trading 212 can revoke it.", "Apague também a chave no app da Trading 212: só a Trading 212 pode revogá-la.") + "</p>" +
      acts(pair(btn("close", t("Keep it", "Manter"), "secondary"), btn("close", t("Remove", "Remover"), "danger"))) + "</div>";
  }

  /* ---------------------------------------- screen: dividends and interest */
  function dividendsHTML() {
    var byTk = {};
    I.DIVS.forEach(function (d) { byTk[d.tk] = (byTk[d.tk] || 0) + d.amount; });
    return '<section class="card"><p class="overline">' + t("Received in 2026", "Recebido em 2026") + '</p><p class="mo-detail__fig amount amount--in" style="margin:6px 0 12px">' + plus(I.DIV_TOTAL + I.INT_TOTAL) + "</p>" +
      sums(I.POSITIONS.filter(function (p) { return byTk[p.tk]; }).map(function (p) { return [esc(p.name), plus(byTk[p.tk])]; }).concat([[t("Interest on cash", "Juros sobre o caixa"), plus(I.INT_TOTAL)]])) +
      '<p class="mo-detail__foot">' + t("Paid into the account's cash, in euros. They stay in Trading 212, so the month doesn't count them: they reach it if you withdraw them.", "Pagos no caixa da conta, em euros. Ficam na Trading 212, então o mês não os conta: chegam a ele se você os sacar.") + "</p></section>" +
      section(t("Every payment", "Cada pagamento"), list(I.DIVS.concat(I.INTEREST).sort(function (a, b) { return a.date < b.date ? 1 : -1; }).map(moveRow)));
  }

  /* ------------------------------------------------------ screen: month
   * The approved cascade (#5) with the plan's second saving item being a
   * deposit to Trading 212. Same December, to the cent: Free now €112.70. */
  var M = { income: 249500, carried: -8000, fixed: 123240, saving: 30000, variable: 66000, unplanned: 8840, over: 2150 };
  function cascade(m, opts) {
    opts = opts || {};
    var fts = m.income + m.carried - m.fixed - m.saving - m.variable, free = fts - m.unplanned - m.over;
    var L = [
      ["income", "", t("Income received", "Receita recebida"), "circle", m.income, m.incomeMeta || t("Salary + 1 other", "Salário + 1 outra")],
      ["carried", "±", t("Carried from November", "Trazido de novembro"), "bar", m.carried, t("All of its result · can be changed", "Todo o resultado · pode mudar")],
      ["fixed", "−", t("Fixed", "Fixos"), "square", -m.fixed, t("6 of 7 paid · €120.00 to come", "6 de 7 pagos · €120,00 por vir")],
      ["saving", "−", t("Saving", "Poupança"), "vbar", -m.saving, m.savingMeta || t("2 of 2 done · one to Trading 212", "2 de 2 feitos · um para a Trading 212")],
      ["variable", "−", t("Variable", "Variáveis"), "triangle", -m.variable, t("€466.80 spent of €660.00", "€466,80 gastos de €660,00")],
      ["fts", "=", t("Free to spend", "Livre para gastar"), "half", fts, t("What the plan leaves", "O que o plano deixa"), "sub"],
      ["unplanned", "−", t("Unplanned so far", "Não planejado até agora"), "quarter", -m.unplanned, m.unplannedMeta || t("4 expenses with no plan item", "4 despesas sem item do plano")],
      ["overrun", "−", t("Overrun", "Excesso"), "diamond", -m.over, t("Eating out over", "Comer fora acima")],
      ["free", "=", t("Free now", "Livre agora"), "half", free, t("9 days to salary · ", "9 dias para o salário · ") + eur(Math.round(free / 9)) + t(" a day", " por dia"), "total"]
    ];
    // The waterfall: one cell ≈ €100, each step starting where the one above stops
    var run = 0, U = 10000, spans = {}, lo = 0, hi = 0;
    L.forEach(function (l) {
      var v = l[4], a, b;
      if (l[6]) { a = Math.min(0, v); b = Math.max(0, v); run = v; } else { a = Math.min(run, run + v); b = Math.max(run, run + v); run += v; }
      spans[l[0]] = [a, b, v]; lo = Math.min(lo, a); hi = Math.max(hi, b);
    });
    function col(v) { return Math.round((v - lo) / U); }
    var W = col(hi) + 1;
    function cells(l) {
      var sp = spans[l[0]], from = col(sp[0]), to = col(sp[1]), body = "";
      if (to === from && Math.abs(sp[2]) > 0) { if (sp[1] <= 0) from = to - 1; else to = from + 1; }
      for (var x = 0; x < W; x++) {
        var on = x >= from && x < to, sh = l[0] === "carried" ? "bar" : l[3];
        body += on ? DM.cell(sh, x, 0, sh === "bar" ? "var(--ink)" : T[sh]) : DM.cell("circle", x, 0, DOT).replace('r=".42"', 'r=".14"');
      }
      return '<svg class="cz__cells" viewBox="0 -0.2 ' + W + ' 1.4" aria-hidden="true">' + body + "</svg>";
    }
    var tag = opts.static ? "div" : "button";
    return '<ol class="cz' + (opts.static ? " cz--static" : "") + '">' + L.map(function (l) {
      var v = l[4], val = l[0] === "income" ? plus(v) : eur(v), changed = opts.mark && opts.mark.indexOf(l[0]) > -1;
      return '<li><' + tag + (opts.static ? "" : ' type="button" data-line="' + l[0] + '"' + (ui.line === l[0] && beside() ? ' aria-current="true"' : "")) + ' class="cz__row' + (l[6] === "sub" ? " cz__row--sub" : l[6] === "total" ? " cz__row--total" : "") + (changed ? " iv-changed" : "") + '">' +
        '<span class="cz__op" aria-hidden="true">' + l[1] + '</span><span class="cz__body"><span class="cz__label">' + l[2] + '</span><span class="cz__meta">' + l[5] + "</span></span>" +
        '<span class="cz__val amount' + (l[0] === "income" ? " amount--in" : "") + ((l[0] === "free" || l[0] === "fts") && v < 0 ? " amount--bad" : "") + '">' + val + "</span>" +
        (opts.static ? "" : '<span class="cz__chev" aria-hidden="true">' + window.rahvoIcon("chevron") + "</span>") +
        '<span class="cz__bar">' + cells(l) + "</span></" + tag + "></li>";
    }).join("") + "</ol>" + (opts.static ? "" : '<p class="cz__key">' + t("One cell ≈ €100 · ● in · ■ fixed · ▮ saving · ▲ variable · ◔ unplanned · ◆ over · ◗ free", "Uma célula ≈ €100 · ● entrou · ■ fixo · ▮ poupança · ▲ variável · ◔ não planejado · ◆ excesso · ◗ livre") + "</p>");
  }
  /* Decision 2, decided on PR #61: money out of Trading 212 into an account that
   * is not savings or investment (Checking) is taken from savings: it lowers
   * the Saving line. Into a savings account it stays a plain transfer. */
  var WD = 25000;
  function withdrawn(m) {
    return Object.assign({}, m, { saving: m.saving - WD, withdrawn: true,
      savingMeta: t("2 of 2 done · " + eur(-WD) + " taken from savings", "2 de 2 feitos · " + eur(-WD) + " tirados da poupança") });
  }
  function free(m) { return m.income + m.carried - m.fixed - m.saving - m.variable - m.unplanned - m.over; }
  function monthHTML() {
    return '<section class="card hero mo-hero"><button type="button" class="mo-hero__btn" data-line="free"><span class="overline">' + t("Free now", "Livre agora") + '</span><span class="mo-hero__fig">' + figure(free(M), 44) + "</span></button>" +
      '<ul class="mo-hero__facts"><li><b>' + t("9 days", "9 dias") + "</b> " + t("to salary · 27 Dec", "para o salário · 27 dez") + "</li><li><b>" + eur(Math.round(free(M) / 9)) + "</b> " + t("a day", "por dia") + "</li></ul></section>" +
      section(t("The cascade", "A cascata"), '<div class="card card--flush">' + cascade(M) + "</div>", '<span class="caption">' + t("Tap a line to see what is behind it", "Toque numa linha para ver o que há por trás") + "</span>");
  }
  function savingRows(m) {
    var rows = [
      line('<span class="mo-lead">' + mark("vbar") + "</span>", "Wise Jar", t("Done 28 Nov · to Wise · Jar", "Feito 28 nov · para Wise · Jar"), '<span class="amount">' + eur(-20000) + "</span>"),
      m.pending
        ? line('<span class="mo-lead">' + mark("ring", T.vbar) + "</span>", t("Invest", "Investir"), t("Due 16 Dec · to Trading 212 Invest · a deposit is waiting for your answer", "Vence 16 dez · para a Trading 212 Invest · um depósito espera sua resposta"), '<span class="amount">' + eur(-10000) + "</span>")
        : line('<span class="mo-lead">' + mark("vbar") + "</span>", t("Invest", "Investir"), t("Done 15 Dec · to Trading 212 Invest", "Feito 15 dez · para a Trading 212 Invest"), '<span class="amount">' + eur(-10000) + "</span>")
    ];
    if (m.withdrawn) rows.push(line('<span class="mo-lead">' + mark("vbar") + "</span>", t("Taken from savings", "Tirado da poupança"), t("17 Dec · from Trading 212 Invest · to Checking", "17 dez · da Trading 212 Invest · para a Conta corrente"), '<span class="amount amount--in">' + plus(WD) + "</span>"));
    return '<ul class="list">' + rows.join("") + "</ul>";
  }
  function withdrawalPair() {
    return '<p class="overline" style="margin-top:16px">' + t("The withdrawal, both sides", "O saque, os dois lados") + '</p><div class="iv-pair">' +
      '<div><span class="overline">Trading 212 · ' + day("2026-12-17") + '</span><b class="amount">' + eur(-WD) + "</b><span>" + t("Withdrawal", "Saque") + "</span></div>" +
      '<span class="iv-pair__to" aria-hidden="true">→</span>' +
      '<div><span class="overline">' + t("Checking", "Conta corrente") + " · " + day("2026-12-18") + '</span><b class="amount amount--in">' + plus(WD) + "</b><span>Trading 212 · " + t("transfer", "transferência") + "</span></div></div>" +
      '<p class="mo-detail__foot">' + t("Checking is not a savings account, so the money left savings: it comes off this month's Saving, once, on the date it left Trading 212 (the debit side, as spec 03 counts a saving). Had it gone to Wise Jar, it would still be saved, and nothing here would move.", "A Conta corrente não é poupança, então o dinheiro saiu da poupança: sai da Poupança deste mês, uma vez, na data em que saiu da Trading 212 (o lado do débito, como o spec 03 conta uma poupança). Se tivesse ido para o Wise Jar, continuaria guardado, e nada aqui mudaria.") + "</p>";
  }
  function detail(k) {
    var over = '<p class="overline">' + t("December · ", "Dezembro · ");
    if (k === "saving") return '<div class="mo-detail">' + over + t("Saving", "Poupança") + '</p><p class="mo-detail__fig amount">' + eur(-M.saving) + "</p>" +
      '<p class="mo-detail__why">' + t("Money put away comes off the top like a fixed cost, but it is kept: it shows on the account it went to.", "Dinheiro guardado sai do topo como um custo fixo, mas fica com você: aparece na conta para onde foi.") + "</p>" + savingRows(M) + (M.withdrawn ? withdrawalPair() : "") +
      '<p class="overline" style="margin-top:16px">' + t("The deposit, both sides", "O depósito, os dois lados") + '</p><div class="iv-pair">' +
      '<div><span class="overline">' + t("Checking", "Conta corrente") + " · " + day("2026-12-15") + '</span><b class="amount">' + eur(-10000) + "</b><span>Trading 212 · " + t("transfer", "transferência") + "</span></div>" +
      '<span class="iv-pair__to" aria-hidden="true">→</span>' +
      '<div><span class="overline">Trading 212 · ' + day("2026-12-16") + '</span><b class="amount">' + plus(10000) + "</b><span>" + t("Deposit", "Depósito") + "</span></div></div>" +
      '<p class="mo-detail__foot">' + t("A transfer between your accounts: counted once, on the bank's date, as saving. What happens inside Trading 212 after it (buys, dividends, the value) is on the account, not here.", "Uma transferência entre suas contas: conta uma vez, na data do banco, como poupança. O que acontece dentro da Trading 212 depois (compras, dividendos, o valor) fica na conta, não aqui.") +
      ' <a href="portfolio.html">' + t("Open Trading 212 Invest", "Abrir a Trading 212 Invest") + "</a></p></div>";
    if (k === "income") return '<div class="mo-detail">' + over + t("Income received", "Receita recebida") + '</p><p class="mo-detail__fig amount amount--in">' + plus(M.income) + "</p>" +
      '<p class="mo-detail__why">' + t("Every credit booked in this period that is not a transfer between your own accounts.", "Todo crédito lançado neste período que não é transferência entre suas próprias contas.") + "</p>" +
      '<ul class="list">' + line("NL", "Salary · Northwind Ltd", t("Checking · 27 Nov", "Conta corrente · 27 nov"), '<span class="amount amount--in">' + plus(245000) + "</span>") +
      line("MS", t("Marketplace sale", "Venda de usados"), t("Checking · 9 Dec", "Conta corrente · 9 dez"), '<span class="amount amount--in">' + plus(4500) + "</span>") + "</ul>" +
      '<p class="mo-detail__foot">' + t("Not here: " + plus(2109) + " of dividends and interest in December. They stay in Trading 212 (open decision 3).", "Fora daqui: " + plus(2109) + " de dividendos e juros em dezembro. Ficam na Trading 212 (decisão em aberto 3).") + ' <a href="dividends.html">' + t("See them", "Ver") + "</a></p></div>";
    if (k === "free" || k === "fts") return '<div class="mo-detail">' + over + t("Free now", "Livre agora") + '</p><p class="mo-detail__fig amount">' + eur(free(M)) + "</p>" +
      '<p class="mo-detail__why">' + t("The same as the approved month: an investment account reaches the cascade only through the money you move into it.", "O mesmo do mês aprovado: uma conta de investimento chega à cascata só pelo dinheiro que você coloca nela.") + "</p>" +
      sums([[t("Free to spend", "Livre para gastar"), eur(free(M) + M.unplanned + M.over)], [t("Unplanned so far", "Não planejado até agora"), eur(-M.unplanned)], [t("Overrun", "Excesso"), eur(-M.over)], [t("Free now", "Livre agora"), eur(free(M)), true]]) + "</div>";
    return '<div class="mo-detail">' + over + t("As in the approved month", "Como no mês aprovado") + '</p><p class="mo-detail__why">' + t("Nothing from Trading 212 reaches this line. ", "Nada da Trading 212 chega a esta linha. ") +
      '<a href="../month/month.html">' + t("The month, issue #5", "O mês, issue #5") + "</a></p></div>";
  }

  /* ----------------------------------------------- screen: review queue */
  function reviewHTML() {
    var before = Object.assign({}, M, { unplanned: M.unplanned + 10000 });
    return '<section class="card iv-q"><p class="overline">' + t("Between my accounts? · 1 of 1", "Entre minhas contas? · 1 de 1") + '</p><h2 style="margin:4px 0 12px">' + t("Is this a deposit to Trading 212?", "Isto é um depósito na Trading 212?") + "</h2>" +
      '<div class="iv-pair"><div><span class="overline">' + t("Checking", "Conta corrente") + " · " + day("2026-12-15") + '</span><b class="amount">' + eur(-10000) + "</b><span>" + t("Transfer to TRADING 212 · IBAN …9876", "Transferência para TRADING 212 · IBAN …9876") + "</span></div>" +
      '<span class="iv-pair__to" aria-hidden="true">→</span><div><span class="overline">Trading 212 · ' + day("2026-12-16") + '</span><b class="amount">' + plus(10000) + "</b><span>" + t("Deposit", "Depósito") + "</span></div></div>" +
      '<p class="small muted" style="margin-top:12px">' + t("Same amount, one day apart. Trading 212 shows no IBAN, so Rahvo asks once (score 0.58).", "Mesmo valor, um dia de diferença. A Trading 212 não mostra IBAN, então o Rahvo pergunta uma vez (pontuação 0,58).") + "</p>" +
      '<label class="iv-check"><input type="checkbox" checked><span>' + t("From now on, money from Checking to IBAN …9876 is a deposit to Trading 212", "De agora em diante, dinheiro da Conta corrente para o IBAN …9876 é um depósito na Trading 212") + "</span></label>" +
      '<div class="en-fx"><p class="overline">' + t("What “Yes” changes", "O que o “Sim” muda") + "</p>" + sums([
        [t("Unplanned so far", "Não planejado até agora"), "<s>" + eur(-before.unplanned) + " →</s> <b>" + eur(-M.unplanned) + "</b>"],
        [t("Saving · Invest", "Poupança · Investir"), t("<s>to come →</s> <b>done</b>", "<s>por vir →</s> <b>feito</b>")],
        [t("Free now", "Livre agora"), "<s>" + eur(free(before)) + " →</s> <b>" + eur(free(M)) + "</b>"]]) +
      '<p class="small muted">' + t("Until you answer, the bank side counts as unplanned spending: the honest state, as for any transfer.", "Até você responder, o lado do banco conta como gasto não planejado: o estado honesto, como em qualquer transferência.") + "</p></div>" +
      '<div class="iv-q__acts">' + btn("yes", t("Yes, a deposit · saving", "Sim, um depósito · poupança")) + btn("no", t("No, they're not the same money", "Não, não é o mesmo dinheiro"), "secondary") + "</div></section>" +
      '<p class="en-foot">' + t("The next deposit matches the rule and is paired on its own, with no question.", "O próximo depósito bate com a regra e é pareado sozinho, sem pergunta.") + "</p>";
  }

  /* -------------------------------------------- screen: open decisions */
  function alt(name, tag, inner, note) {
    return '<div class="iv-alt' + (tag === "default" || tag === "decided" ? " iv-alt--default" : "") + '"><p class="iv-alt__tag">' + (tag === "decided" ? t("Decided", "Decidido") : tag === "default" ? t("Assumed by the spec", "Assumida pelo spec") : t("Alternative", "Alternativa")) + '</p><h3>' + name + "</h3>" + inner + (note ? '<p class="iv-alt__note">' + note + "</p>" : "") + "</div>";
  }
  function decision(n, id, title, q, alts) {
    return '<section class="iv-dec" id="' + id + '"><div class="section-title"><h2>' + n + " · " + title + "</h2></div><p class=\"iv-dec__q\">" + q + '</p><div class="iv-alts iv-alts--' + alts.length + '">' + alts.join("") + "</div></section>";
  }
  function mini(rows) { return '<div class="card iv-mini">' + rows + "</div>"; }
  function cascadeMini(m, markLines) { return '<div class="card card--flush iv-mini">' + cascade(m, { static: true, mark: markLines }) + "</div>"; }
  function compareHTML() {
    var W = 25000, DV = 2109, FEE = 70;
    var out = '<p class="en-foot" style="margin-bottom:8px">' + t("Each decision of spec 08 that changes a screen, with its alternatives side by side. Decisions 2, 4 and 9 are decided, with their cases; for the others, the screens follow the assumed one. Decision 8 (CSV exports) changes no screen except the first sync's wording; it is in the README.", "Cada decisão do spec 08 que muda uma tela, com as alternativas lado a lado. As decisões 2, 4 e 9 estão decididas, com os seus casos; nas outras, as telas seguem a assumida. A decisão 8 (exportações CSV) não muda nenhuma tela além do texto da primeira sincronização; está no README.") + "</p>";

    out += decision(2, "d2", t("How a withdrawal counts in the month · decided", "Como um saque conta no mês · decidido"),
      t("Decided on this PR: it depends on where the money lands. Say you take " + eur(W) + " out of Trading 212 on 17 Dec.", "Decidido neste PR: depende de onde o dinheiro cai. Digamos que você saque " + eur(W) + " da Trading 212 em 17 dez."), [
        alt(t("To Checking: taken from savings", "Para a Conta corrente: tirado da poupança"), "decided", cascadeMini(withdrawn(M), ["saving", "free"]), t("It left savings for an account that is not one: Saving shows “" + eur(-W) + " taken from savings”, so a deposit and a withdrawal in the same month cancel out. Free now rises to " + eur(free(M) + W) + ". <a href=\"month-withdrawal.html\">The month with it</a>", "Saiu da poupança para uma conta que não é poupança: Poupança mostra “" + eur(-W) + " tirados da poupança”, então um depósito e um saque no mesmo mês se anulam. Livre agora sobe para " + eur(free(M) + W) + ". <a href=\"month-withdrawal.html\">O mês com ele</a>")),
        alt(t("To Wise Jar, a savings account: a plain transfer", "Para o Wise Jar, uma conta poupança: uma transferência simples"), "decided", cascadeMini(M, []), t("It stays saved, only somewhere else: counted nowhere. Free now stays " + eur(free(M)) + ".", "Continua guardado, só em outro lugar: não conta em lugar nenhum. Livre agora fica " + eur(free(M)) + "."))
      ]);

    out += decision(4, "d4", t("How fresh the value is · decided", "Quão atual é o valor · decidido"),
      t("Decided on this PR: 4 times a day, with the history sync, and when the app opens the account (at most once a minute). Not every hour, not every 15 minutes.", "Decidido neste PR: 4 vezes ao dia, com a sincronização do histórico, e quando o app abre a conta (no máximo uma vez por minuto). Nem de hora em hora, nem a cada 15 minutos."), [
        alt(t("Between opens", "Entre aberturas"), "decided", hero({ small: true, when: t("Worth now · as of 12:00", "Vale agora · às 12:00") }), t("The last history sync's value: up to 6 hours old, with its time.", "O valor da última sincronização do histórico: até 6 horas de atraso, com a hora.")),
        alt(t("When you open the account", "Quando você abre a conta"), "decided", hero({ small: true }), t("Refreshed as it opens, so what you look at is current: as of 14:00.", "Atualizado ao abrir, então o que você vê é atual: às 14:00."))
      ]);

    out += decision(9, "d9", t("Key expiry · decided", "Validade da chave · decidido"),
      t("Decided on this PR: from Trading 212 if it says; otherwise an optional date on the form. Today its API gives no expiry (README), so the form asks.", "Decidido neste PR: da Trading 212 se ela informar; senão, uma data opcional no formulário. Hoje a API dela não dá validade (README), então o formulário pergunta."), [
        alt(t("On the form: optional", "No formulário: opcional"), "decided", mini('<div class="field"><label class="field__label" for="d9e">' + t("Key expires · optional", "A chave vence em · opcional") + '</label><input class="input" id="d9e" type="date" value="2027-01-01"><span class="field__hint">' + t("Left empty: no warning, and a refused key (401) ends the connection.", "Vazio: sem aviso, e uma chave recusada (401) encerra a conexão.") + "</span></div>"), t("If Trading 212 ever gives the date with the key, Rahvo takes it from there and the field goes away.", "Se a Trading 212 um dia der a data com a chave, o Rahvo a pega de lá e o campo some.")),
        alt(t("With a date: warned before", "Com data: avisado antes"), "decided", mini(banner("warn", mark("half"), "<b>" + t("Your Trading 212 key ends on " + dayYear(I.KEY_EXPIRES) + ".", "Sua chave da Trading 212 vence em " + dayYear(I.KEY_EXPIRES) + ".") + "</b> " + t("Make a new one and replace it to keep syncing.", "Crie uma nova e troque para continuar sincronizando."), moAct(t("Replace the key", "Trocar a chave"), ""))), t("As spec 02 warns for bank consents: 14, 3 and 1 days before, and on the day. <a href=\"expiring.html\">The account with it</a>", "Como o spec 02 avisa para consentimentos de banco: 14, 3 e 1 dia antes, e no dia. <a href=\"expiring.html\">A conta com ele</a>"))
      ]);

    out += decision(3, "d3", t("Dividends and interest in the cascade", "Dividendos e juros na cascata"),
      t("December: " + plus(1847) + " from Vanguard, " + plus(221) + " from Realty Income, " + plus(41) + " interest, all left in Trading 212.", "Dezembro: " + plus(1847) + " da Vanguard, " + plus(221) + " da Realty Income, " + plus(41) + " de juros, tudo deixado na Trading 212."), [
        alt(t("A: not counted while in the broker", "A: não contam enquanto na corretora"), "default", cascadeMini(M, []), t("They show on the account and on Dividends. They reach the month when withdrawn, under decision 2.", "Aparecem na conta e em Dividendos. Chegam ao mês quando sacados, conforme a decisão 2.")),
        alt(t("B: income when paid", "B: receita quando pagos"), "", cascadeMini(Object.assign({}, M, { income: M.income + DV, incomeMeta: t("Salary + 1 other + 3 from Trading 212", "Salário + 1 outra + 3 da Trading 212") }), ["income", "free"]), t("Free now rises by " + eur(DV) + " to " + eur(free(M) + DV) + ", money you can only spend after withdrawing it.", "Livre agora sobe " + eur(DV) + " para " + eur(free(M) + DV) + ", dinheiro que só pode ser gasto depois de sacado."))
      ]);

    out += decision(5, "d5", t("Fees", "Taxas"),
      t("Say Trading 212 charges a " + eur(FEE) + " card-deposit fee. (Taxes inside a buy, like the FX fee, stay inside the buy either way.)", "Digamos que a Trading 212 cobre uma taxa de " + eur(FEE) + " por depósito com cartão. (Taxas dentro de uma compra, como a de câmbio, ficam dentro da compra em ambos os casos.)"), [
        alt(t("A: inside the account", "A: dentro da conta"), "default", mini('<ul class="list">' + moveRow({ date: "2026-12-16", type: "fee", amount: -FEE }) + "</ul>"), t("A line in the account's movements. Free now stays " + eur(free(M)) + ".", "Uma linha nas movimentações da conta. Livre agora fica " + eur(free(M)) + ".")),
        alt(t("B: an expense in the month", "B: uma despesa no mês"), "", cascadeMini(Object.assign({}, M, { unplanned: M.unplanned + FEE, unplannedMeta: t("5 expenses with no plan item", "5 despesas sem item do plano") }), ["unplanned", "free"]), t("On Unplanned, like any expense: Free now " + eur(free(M) - FEE) + ".", "Em Não planejado, como qualquer despesa: Livre agora " + eur(free(M) - FEE) + "."))
      ]);

    out += decision(6, "d6", t("Profit and loss", "Lucro e prejuízo"),
      t("The top of the account and its “Money in, money out”.", "O topo da conta e o “Dinheiro que entrou e saiu”."), [
        alt(t("A: not shown", "A: não mostrar"), "default", hero({ small: true }) + mini(moneyInOut())),
        alt(t("B: Trading 212's own figures", "B: os números da Trading 212"), "", hero({ small: true, pl: true }) + mini(moneyInOut({ pl: true })), t("Labelled as reported by Trading 212. Rahvo computes none of them.", "Marcados como informados pela Trading 212. O Rahvo não calcula nenhum."))
      ]);

    out += decision(12, "d12", t("Holdings detail", "Detalhe dos ativos"),
      t("What the account screen keeps below the value.", "O que a tela da conta mantém abaixo do valor."), [
        alt(t("A: positions and fills", "A: posições e execuções"), "default", list(I.POSITIONS.slice(0, 3).map(holdingRow)), t("Each holding opens its buys, sells and dividends.", "Cada ativo abre suas compras, vendas e dividendos.")),
        alt(t("B: only the total", "B: só o total"), "", mini(sums([[t("Cash", "Caixa"), eur(I.CASH)], [t("Invested", "Investido"), eur(I.INVESTED)], [t("Worth now", "Vale agora"), eur(I.TOTAL), true]])), t("No position snapshots and no fills stored: the smallest version that still says what it is worth.", "Sem snapshots de posições nem execuções guardadas: a menor versão que ainda diz quanto vale."))
      ]);

    out += decision(1, "d1", t("Where the key lives", "Onde fica a chave"),
      t("What “Add an account → Trading 212” shows.", "O que “Adicionar uma conta → Trading 212” mostra."), [
        alt(t("A: per connection, sealed in the database", "A: por conexão, selada no banco de dados"), "default", mini('<p class="overline">Trading 212</p><div class="field"><span class="field__label">' + t("API key", "Chave de API") + '</span><input class="input" value="" placeholder="••••••••••" disabled></div><div class="field" style="margin-top:12px"><span class="field__label">' + t("API secret", "Segredo da API") + '</span><input class="input" type="password" value="xxxxxxxx" disabled></div>'), t("Each person pastes their own key in the app.", "Cada pessoa cola a própria chave no app.")),
        alt(t("B: a file the operator gives the server", "B: um arquivo que o operador dá ao servidor"), "", mini('<p class="overline">Trading 212</p>' + banner("", window.rahvoIcon("lock"), t("This server has one Trading 212 key, set by its operator in <code>TRADING212_KEY_FILE</code>. Connect it to your Rahvo account?", "Este servidor tem uma chave da Trading 212, definida pelo operador em <code>TRADING212_KEY_FILE</code>. Conectá-la à sua conta do Rahvo?")) + '<div class="iv-q__acts"><button class="btn" type="button">' + t("Connect", "Conectar") + "</button></div>"), t("Simpler for one person; a second user can't connect their own account.", "Mais simples para uma pessoa; um segundo usuário não consegue conectar a própria conta."))
      ]);

    out += decision(11, "d11", t("Demo environment", "Ambiente demo"),
      t("The connect form.", "O formulário de conexão."), [
        alt(t("A: offered on the form", "A: oferecido no formulário"), "default", mini('<div class="seg mo-seg"><label><input type="radio" name="e1" checked><span>' + t("Real money", "Dinheiro real") + '</span></label><label><input type="radio" name="e1"><span>Demo</span></label></div>'), t("Anyone can try the flow with a practice account.", "Qualquer pessoa pode testar o fluxo com uma conta de prática.")),
        alt(t("B: a server setting", "B: uma configuração do servidor"), "", mini('<p class="small muted">' + t("No choice on the form: real money. Demo only with <code>TRADING212_ENV=demo</code>, for development.", "Sem escolha no formulário: dinheiro real. Demo só com <code>TRADING212_ENV=demo</code>, para desenvolvimento.") + "</p>"))
      ]);

    out += decision(7, "d7", t("What is kept of the values", "O que fica guardado dos valores"),
      t("What “Over time” can draw. Each refresh (4 a day, plus each opening) stores a snapshot.", "O que “Ao longo do tempo” consegue desenhar. Cada atualização (4 por dia, mais cada abertura) guarda um snapshot."), [
        alt(t("A: every refresh for 90 days, then one a day", "A: toda atualização por 90 dias, depois uma por dia"), "default", mini('<p class="small">' + t("The chart is one cell a week either way; the last 90 days keep the time of day.", "O gráfico é uma célula por semana de qualquer forma; os últimos 90 dias guardam a hora.") + "</p>")),
        alt(t("B: one a day from the start", "B: uma por dia desde o início"), "", mini('<p class="small">' + t("Smallest. The “as of” value of the moment is shown, not kept.", "O menor. O valor “às” do momento aparece, mas não fica guardado.") + "</p>")),
        alt(t("C: keep everything", "C: guardar tudo"), "", mini('<p class="small">' + t("Every refresh forever: about 1,500 a year per account.", "Toda atualização para sempre: cerca de 1.500 por ano por conta.") + "</p>"))
      ]);

    out += decision(10, "d10", t("An untracked investment account", "Uma conta de investimento não acompanhada"),
      t("Trading 212 Invest is marked “not tracked”, and " + eur(10000) + " goes into it.", "A Trading 212 Invest está marcada como “não acompanhada”, e " + eur(10000) + " entram nela."), [
        alt(t("A: still a transfer side", "A: continua lado de transferência"), "default", mini('<ul class="list">' + line(mark("bar", "var(--ink)"), "Trading 212", t("Checking · 15 Dec · between my accounts · not counted", "Conta corrente · 15 dez · entre minhas contas · não conta"), '<span class="amount">' + eur(-10000) + "</span>") + "</ul>"), t("Paired, and not saving either: an untracked account doesn't fill the Saving line.", "Pareado, e também não é poupança: uma conta não acompanhada não preenche a linha Poupança.")),
        alt(t("B: as spec 03 says today", "B: como o spec 03 diz hoje"), "", mini('<ul class="list">' + line(mark("quarter"), "Trading 212", t("Checking · 15 Dec · not in the plan", "Conta corrente · 15 dez · fora do plano"), '<span class="amount">' + eur(-10000) + "</span>") + "</ul>"), t("An expense on Unplanned: Free now " + eur(free(M) - 10000) + ".", "Uma despesa em Não planejado: Livre agora " + eur(free(M) - 10000) + "."))
      ]);
    return out;
  }

  /* --------------------------------------------------------------- draw */
  var PANELS = { add: addPanel, connect: connectPanel, connected: connectedPanel, holding: holdingPanel, off: offPanel, remove: removePanel };
  function idle() {
    if (view === "investment") return '<div class="en-pad">' + connectionCard() + '<p class="small muted" style="margin-top:12px">' + t("Choose a holding to see it here.", "Escolha um ativo para vê-lo aqui.") + "</p></div>";
    if (view === "dividends") return '<div class="en-pad"><p class="overline">' + t("In the month", "No mês") + '</p><p class="small" style="margin-top:6px">' + t("Not counted while they stay in Trading 212 (open decision 3).", "Não contam enquanto ficam na Trading 212 (decisão em aberto 3).") + ' <a href="compare.html#d3">' + t("The alternatives", "As alternativas") + "</a></p></div>";
    return "";
  }
  function draw() {
    var html = { accounts: accountsHTML, investment: investmentHTML, dividends: dividendsHTML, month: monthHTML, review: reviewHTML, compare: compareHTML }[view]();
    main.innerHTML = html;
    var panel = ui.mode && PANELS[ui.mode] ? PANELS[ui.mode]() : null;
    if (view === "month") {
      aside.innerHTML = beside() ? detail(ui.line) : "";
      var openSheet = !beside() && ui.sheet;
      sheet.querySelector(".mo-sheet-body").innerHTML = openSheet ? detail(ui.line) + '<div class="en-pad"></div>' : "";
      sheet.classList.toggle("is-open", !!openSheet);
      document.documentElement.classList.toggle("en-open", !!openSheet);
      return;
    }
    var inSheet = panel && !beside();
    if (aside) aside.innerHTML = beside() ? (panel || idle()) : "";
    sheet.querySelector(".mo-sheet-body").innerHTML = inSheet ? panel : "";
    sheet.classList.toggle("is-open", !!inSheet);
    document.documentElement.classList.toggle("en-open", !!inSheet);
    document.querySelector(".app").inert = !!inSheet;
  }
  function open(mode, more) { ui = Object.assign({ mode: mode }, more || {}); }
  function connectData() { return { key: "", secret: "", env: "live", label: "Trading 212 Invest" }; }

  var STARTS = {
    add: function () { open("add"); },
    connect: function () { open("connect", { d: Object.assign(connectData(), { key: "29384756AbCdEfGh7Q2F", secret: "s3cr3t-placeholder" }) }); },
    "connect-errors": function () {
      open("connect", { d: Object.assign(connectData(), { key: "29384756AbCdEfGh7Q2F", secret: "s3cr3t-placeholder" }), err: {
        top: "<b>" + t("This key can't read dividends.", "Esta chave não lê dividendos.") + "</b> " + t("In Trading 212, edit the key and turn on <b>History → Dividends</b>, or make a new one. Nothing was saved.", "Na Trading 212, edite a chave e ligue <b>Histórico → Dividendos</b>, ou crie uma nova. Nada foi salvo."),
        scopes: { "history:dividends": "bad" } } });
    },
    "connect-wrong": function () {
      open("connect", { d: Object.assign(connectData(), { key: "29384756AbCdEfGh7Q2E", secret: "s3cr3t-placeholder" }), err: {
        top: "<b>" + t("Trading 212 didn't accept this key and secret.", "A Trading 212 não aceitou esta chave e segredo.") + "</b> " + t("Check that both were copied whole, and that the key is for real money, not demo.", "Confira se as duas foram copiadas inteiras, e se a chave é de dinheiro real, não demo."),
        key: t("Check this key.", "Confira esta chave."), secret: t("Or this secret.", "Ou este segredo.") } });
    },
    connected: function () { open("connected"); },
    expiring: function () {},
    holding: function () { open("holding", { id: "AAPL" }); },
    off: function () { open("off"); },
    replace: function () {
      open("connect", { replace: true, d: Object.assign(connectData(), { key: "88112233ZyXwVuTs41KD", secret: "s3cr3t-placeholder" }), err: {
        top: "<b>" + t("This key belongs to another Trading 212 account.", "Esta chave é de outra conta da Trading 212.") + "</b> " + t("To add that account, use “Add another Trading 212 account”. This one keeps its old key until you give one of its own.", "Para adicionar aquela conta, use “Adicionar outra conta da Trading 212”. Esta mantém a chave antiga até você dar uma dela.") } });
    },
    month: function () { ui = { line: "saving", sheet: true }; },
    withdrawal: function () { ui = { line: "saving", sheet: true }; }
  };

  var NOTES = {
    accounts: [
      t("Trading 212 is one more thing to add from Accounts, next to a bank and an account kept by hand. One connection per Trading 212 account: Invest and Stocks ISA each need a key.", "A Trading 212 é mais uma coisa para adicionar em Contas, ao lado de um banco e de uma conta mantida à mão. Uma conexão por conta da Trading 212: Invest e Stocks ISA precisam cada uma de uma chave."),
      t("Investments get their own group in the list, with the total worth as of the last refresh. No sixth place in the navigation (see the README's open question).", "Investimentos ganham um grupo próprio na lista, com o valor total da última atualização. Sem sexto lugar na navegação (veja a questão em aberto no README)."),
      t("The form checks the key before saving anything: one call per permission. A 401 marks both fields; a 403 names the permission to turn on.", "O formulário verifica a chave antes de salvar qualquer coisa: uma chamada por permissão. Um 401 marca os dois campos; um 403 diz qual permissão ligar.")],
    investment: [
      t("Like any account, with what an investment adds: the worth now (Trading 212's figure, with the time of the refresh), cash and invested, and holdings.", "Como qualquer conta, com o que um investimento acrescenta: o valor agora (número da Trading 212, com a hora da atualização), caixa e investido, e os ativos."),
      t("“Money in, money out” puts what you moved next to what it is worth. No gain or percentage computed by Rahvo (VISION; open decision 6).", "“Dinheiro que entrou e saiu” põe o que você moveu ao lado de quanto vale. Nenhum ganho ou percentual calculado pelo Rahvo (VISION; decisão em aberto 6)."),
      t("The worth refreshes 4 times a day, with the history sync, and when you open the account (decision 4, decided). The key's end date is optional on the form, because Trading 212 doesn't give it (decision 9, decided).", "O valor atualiza 4 vezes ao dia, com a sincronização do histórico, e quando você abre a conta (decisão 4, decidida). A data de fim da chave é opcional no formulário, porque a Trading 212 não a informa (decisão 9, decidida)."),
      t("The cash check is spec 02's reconciliation on the cash part. The holdings' value is never derived, so never checked.", "A conferência do caixa é a reconciliação do spec 02 na parte do caixa. O valor dos ativos nunca é derivado, então nunca é conferido.")],
    dividends: [
      t("Dividends and interest are transactions on the investment account: income there, outside the cascade by default (open decision 3).", "Dividendos e juros são transações na conta de investimento: receita lá, fora da cascata por padrão (decisão em aberto 3).")],
    month: function () { return M.withdrawn ? [
      t("December with " + eur(WD) + " taken out of Trading 212 to Checking on 17 Dec. Decision 2, decided: money out of an investment into an account that is not savings is taken from savings.", "Dezembro com " + eur(WD) + " sacados da Trading 212 para a Conta corrente em 17 dez. Decisão 2, decidida: dinheiro que sai de um investimento para uma conta que não é poupança é tirado da poupança."),
      t("Saving drops from " + eur(30000) + " to " + eur(M.saving) + ", and Free now rises from " + eur(free(M) - WD) + " to " + eur(free(M)) + ". Into Wise Jar instead, nothing would move.", "Poupança cai de " + eur(30000) + " para " + eur(M.saving) + ", e Livre agora sobe de " + eur(free(M) - WD) + " para " + eur(free(M)) + ". Para o Wise Jar, nada mudaria.")] : [
      t("The approved month, with the second saving item being “Invest · to Trading 212”. Every figure is the same: Free now " + eur(free(M)) + ".", "O mês aprovado, com o segundo item de poupança sendo “Investir · para a Trading 212”. Todo número é o mesmo: Livre agora " + eur(free(M)) + "."),
      t("A deposit is a transfer into an investment account, so it is saving: it fills the saving item, once, on the bank's date.", "Um depósito é uma transferência para uma conta de investimento, então é poupança: preenche o item de poupança, uma vez, na data do banco.")]; },
    review: [
      t("Nothing new in the matcher: the first deposit is asked once, and the answer becomes a rule.", "Nada novo no pareamento: o primeiro depósito é perguntado uma vez, e a resposta vira regra.")],
    compare: [t("Alternatives side by side. Decisions 2, 4 and 9 are decided (PR #61); for the others, the operator picks one.", "Alternativas lado a lado. As decisões 2, 4 e 9 estão decididas (PR #61); nas outras, o operador escolhe uma.")]
  };
  function frame() {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "month.html", transactions: "../entry/transactions.html", review: "review.html", accounts: "accounts.html", settings: "../shell/settings.html" };
    var words = { accounts: names.accounts, investment: "Trading 212", dividends: t("Dividends", "Dividendos"), month: t("December", "Dezembro"), review: names.review, compare: t("Open decisions", "Decisões em aberto") };
    var word = words[view], title = document.querySelector(".topbar__title");
    document.documentElement.lang = t("en", "pt-BR");
    document.title = "Rahvo · " + word;
    title.innerHTML = '<span class="sr-only">' + word + "</span>" + DM.svg(word.normalize("NFD").replace(/[̀-ͯ]/g, "").toUpperCase(), { shape: "perglyph", glyphShapes: ["square", "circle", "diamond", "triangle"], height: "1em" });
    Object.keys(names).forEach(function (k) {
      var a = document.querySelector(".nav__item--" + k);
      if (!a) return;
      a.setAttribute("href", to[k]);
      a.lastElementChild.textContent = names[k];
    });
    document.querySelector(".nav").setAttribute("aria-label", t("Main", "Principal"));
    document.querySelector(".nav__logo").setAttribute("href", to.month);
    var gear = document.querySelector(".topbar__settings");
    if (gear) gear.outerHTML = '<a class="mo-account" href="../month/calendar.html#account" aria-label="' + t("Account and settings · Alex", "Conta e ajustes · Alex") + '"><span class="avatar" aria-hidden="true">A</span></a>';
    if (view === "accounts") {
      var label = t("Add", "Adicionar");
      title.insertAdjacentHTML("afterend", '<span class="en-add"><button class="icon-btn" type="button" data-do="add" aria-label="' + t("Add an account", "Adicionar uma conta") + '">' + DM.icon("plus", { shape: "square", height: "21px" }) + '</button><button class="btn" type="button" data-do="add">' + label + "</button></span>");
    }
    var back = { investment: "accounts.html", dividends: "portfolio.html" }[view];
    if (back) title.insertAdjacentHTML("beforebegin", '<a class="icon-btn en-back" href="' + back + '" aria-label="' + t("Back", "Voltar") + '">' + window.rahvoIcon("back") + "</a>");
    document.querySelector(".mo-sub").textContent = {
      accounts: t("Where your money is", "Onde está o seu dinheiro"), investment: ACCOUNT + " · " + t("in euros", "em euros"),
      dividends: ACCOUNT + " · 2026", month: t("27 Nov – 26 Dec · day 22 of 30", "27 nov – 26 dez · dia 22 de 30"),
      review: t("1 question", "1 pergunta"), compare: t("Spec 08 · choose one per decision", "Spec 08 · escolha uma por decisão") }[view];
    document.querySelector(".dn ul").innerHTML = (typeof NOTES[view] === "function" ? NOTES[view]() : NOTES[view]).map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button";
    b.textContent = t("EN → PT", "PT → EN");
    b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", E.switchLang);
    document.querySelector(".mock").appendChild(b);
  }

  function act(k, el) {
    if (k === "close") { ui = { mode: null, line: ui.line }; return draw(); }
    if (k === "add") { open("add"); return draw(); }
    if (k === "connect") { open("connect", { d: connectData() }); return draw(); }
    if (k === "check") { open("connected"); return draw(); }
    if (k === "replace") { open("connect", { replace: true, d: connectData() }); return draw(); }
    if (k === "remove") { open("remove"); return draw(); }
    if (k === "off") { open("off"); return draw(); }
    if (k === "sync") { toast(t("Syncing… Trading 212 answered: nothing new.", "Sincronizando… A Trading 212 respondeu: nada novo.")); return; }
    if (k === "yes") { toast(t("Paired. Saving · Invest is done; Free now: ", "Pareado. Poupança · Investir está feito; Livre agora: ") + eur(free(M)) + "."); return; }
    if (k === "no") { toast(t("Kept apart. Both stay as they are.", "Mantidos separados. Os dois ficam como estão.")); return; }
  }
  function toast(text) {
    var el = document.querySelector(".en-toast");
    el.innerHTML = "<span>" + text + "</span>";
    document.documentElement.classList.add("en-toasting");
    clearTimeout(toast.h);
    toast.h = setTimeout(function () { el.innerHTML = ""; document.documentElement.classList.remove("en-toasting"); }, 3500);
  }

  document.addEventListener("DOMContentLoaded", function () {
    view = document.body.dataset.view;
    start = document.body.dataset.start;
    if (start === "withdrawal") M = withdrawn(M);
    main = document.getElementById("en-main"); aside = document.querySelector(".mo-aside"); sheet = document.querySelector(".en-sheet");
    frame();
    if (STARTS[start]) STARTS[start]();
    if (view === "month" && !ui.line) ui = { line: "saving" };
    draw();

    document.addEventListener("click", function (e) {
      var a = e.target.closest('a[href*=".html"]');
      if (a && a.getAttribute("href").indexOf("?") < 0) { var h = a.getAttribute("href").split("#"); a.setAttribute("href", h[0] + "?lang=" + E.lang + (h[1] ? "#" + h[1] : "")); return; }
      var b = e.target.closest("[data-do]");
      if (b) { e.preventDefault(); return act(b.dataset.do, b); }
      var go = e.target.closest("[data-go]");
      if (go) { location.href = go.dataset.go + "?lang=" + E.lang; return; }
      var hold = e.target.closest("[data-hold]");
      if (hold) { open("holding", { id: hold.dataset.hold }); return draw(); }
      var ln = e.target.closest("[data-line]");
      if (ln && view === "month") { ui = { line: ln.dataset.line, sheet: true }; return draw(); }
      if (e.target.matches(".en-sheet .sheet__scrim") || e.target.closest("[data-close]")) { ui = { mode: null, line: ui.line }; draw(); }
    });
    document.addEventListener("submit", function (e) { e.preventDefault(); act("check"); });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape") { ui = { mode: null, line: ui.line }; draw(); } });
    wide.addEventListener("change", function () { draw(); });
  });
})();
