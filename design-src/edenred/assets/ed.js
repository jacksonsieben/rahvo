/*
 * Rahvo mockups, issue #116: the Edenred Refeição connector (spec 10). The
 * setup in 3 steps, the account with its sync state, re-authentication and
 * the manual import. Not app code.
 *
 * <body data-view="accounts|account" data-start="…"> picks the screen and the
 * state it opens in. Data: ed-data.js. Language and money:
 * ../entry/assets/data.js.
 */
(function () {
  "use strict";
  var DM = window.rahvoDM, T = DM.tint, E = window.rahvoEntry, D = window.rahvoEd;
  var t = E.t, eur = E.eur, plus = E.plus, day = E.day;
  var view, start, main, aside, sheet, ui = { mode: null };
  var wide = window.matchMedia("(min-width: 1100px)");
  function beside() { return wide.matches && view === "account"; }

  /* ------------------------------------------------------------ fragments */
  function esc(s) { return String(s).replace(/[&<>"]/g, function (c) { return { "&": "&amp;", "<": "&lt;", ">": "&gt;", '"': "&quot;" }[c]; }); }
  function mark(shape, fill, size) {
    var s = size || 16;
    return '<svg class="dm" viewBox="0 0 1 1" style="height:' + s + "px;width:" + s + 'px" aria-hidden="true">' + DM.cell(shape, 0, 0, fill || T[shape]) + "</svg>";
  }
  function fields(rows) { return '<dl class="en-fields">' + rows.map(function (r) { return "<div><dt>" + r[0] + "</dt><dd>" + r[1] + "</dd></div>"; }).join("") + "</dl>"; }
  function line(lead, title, meta, trail, attrs, cls) {
    var tag = attrs ? "button" : "div";
    return '<li><' + tag + (attrs ? ' type="button" ' + attrs : "") + ' class="lrow' + (attrs ? " en-row" : "") + (cls || "") + '"><span class="lrow__lead">' + lead + '</span><span class="lrow__body"><span class="lrow__title d-block">' + title +
      '</span><span class="lrow__meta d-block">' + meta + "</span></span>" + (trail ? '<span class="lrow__trail">' + trail + "</span>" : "") + "</" + tag + "></li>";
  }
  function list(rows) { return '<div class="card card--flush"><ul class="list">' + rows.join("") + "</ul></div>"; }
  function section(title, inner, side) { return '<section><div class="section-title"><h2>' + title + "</h2>" + (side || "") + "</div>" + inner + "</section>"; }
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
  function inp(id, label, val, err, more, hint) {
    return '<div class="field"><label class="field__label" for="' + id + '">' + label + '</label><input class="input' + (id === "code" ? " input--code" : "") + (err ? " input--error" : "") + '" id="' + id + '" name="' + id + '" value="' + esc(val || "") + '"' + (more || "") +
      (err ? ' aria-invalid="true"' : "") + ">" + (err ? '<span class="field__error">' + err + "</span>" : hint ? '<span class="field__hint">' + hint + "</span>" : "") + "</div>";
  }
  var LOGO = '<span class="iv-logo" aria-hidden="true">ER</span>';
  var ACCOUNT = t("Meal card · Edenred", "Vale-refeição · Edenred");
  var CARD = "Refeição •••• " + D.CARD_END;
  function ok(text) { return '<p class="iv-ok">' + mark("square", T.circle, 12) + text + "</p>"; }

  /* ----------------------------------------------------- the 3 steps */
  var STEP_NAMES = [t("E-mail and password", "E-mail e senha"), t("Code from the e-mail", "Código do e-mail"), "PIN"];
  function stepper(n) {
    return '<ol class="ed-steps" aria-label="' + t("Step " + n + " of 3", "Passo " + n + " de 3") + '">' + STEP_NAMES.map(function (s, i) {
      var st = i + 1 < n ? "done" : i + 1 === n ? "now" : "next";
      return '<li class="ed-step ed-step--' + st + '"' + (st === "now" ? ' aria-current="step"' : "") + ">" +
        (st === "done" ? mark("square", T.circle, 12) : st === "now" ? mark("half", T.half, 12) : mark("ring", "var(--ink-3)", 12)) + "<span>" + (i + 1) + " · " + s + "</span></li>";
    }).join("") + "</ol>";
  }
  function setupHead() {
    return ui.reauth ? head(ACCOUNT, t("Re-authenticate Edenred", "Reautenticar Edenred")) : head("Edenred", t("Connect your meal card", "Conectar o vale-refeição"));
  }
  function topErr() { var e = ui.err || {}; return e.top ? banner(e.kind || "bad", e.kind === "warn" ? mark("half") : mark("diamond", "currentColor"), e.top, e.acts) : ""; }

  function step1() {
    var d = ui.d, e = ui.err || {};
    var intro = ui.reauth
      ? banner("warn", mark("half"), "<b>" + t("Edenred asked for the e-mail code again.", "A Edenred pediu o código do e-mail de novo.") + "</b> " +
          t("That happens when Edenred ends the sign-in Rahvo keeps. Sign in once more: the account, its movements and its rules stay as they are.", "Isso acontece quando a Edenred encerra o acesso que o Rahvo guarda. Entre mais uma vez: a conta, os movimentos e as regras continuam como estão.")) +
        '<p class="small muted">' + t("Rahvo doesn't keep your e-mail, so it asks for it again. Use the same Edenred login: another one is refused.", "O Rahvo não guarda o seu e-mail, então pede de novo. Use o mesmo login da Edenred: outro é recusado.") + "</p>"
      : '<div class="ed-note"><p><b>' + t("Edenred has no official way in.", "A Edenred não tem uma forma oficial de acesso.") + "</b> " +
          t("Rahvo signs in as the Edenred app does, with your login, to read your card's balance and movements. Edenred doesn't offer this and may stop it; if it does, you can import a file instead.", "O Rahvo entra como a app da Edenred entra, com o seu login, para ler o saldo e os movimentos do cartão. A Edenred não oferece isto e pode bloquear; se bloquear, dá para importar um ficheiro.") + "</p>" +
        "<p>" + t("<b>What Rahvo keeps:</b> a sign-in token from Edenred and your PIN, encrypted on this server. <b>Not</b> your e-mail or password: they are used for these three steps and then dropped.", "<b>O que o Rahvo guarda:</b> um token de acesso da Edenred e o seu PIN, cifrados neste servidor. <b>Não</b> guarda o e-mail nem a senha: eles servem para estes três passos e depois são descartados.") + "</p></div>";
    return '<form class="en-form" novalidate data-submit="step1">' + setupHead() + stepper(1) + topErr() + intro +
      inp("email", t("Edenred e-mail", "E-mail da Edenred"), d.email, e.email, ' type="email" autocomplete="off" spellcheck="false"') +
      inp("password", t("Edenred password", "Senha da Edenred"), d.password, e.password, ' type="password" autocomplete="off"', t("The one you use on myedenred.pt and in the app.", "A que você usa no myedenred.pt e na app.")) +
      acts(btn("step1", t("Send me the code", "Mandar o código"))) + "</form>";
  }
  function step2() {
    var d = ui.d, e = ui.err || {};
    return '<form class="en-form" novalidate data-submit="step2">' + setupHead() + stepper(2) + topErr() +
      '<p class="small">' + t("Edenred sent a code to <b>" + D.EMAIL_MASKED + "</b>. It may take a minute; look in spam too.", "A Edenred mandou um código para <b>" + D.EMAIL_MASKED + "</b>. Pode levar um minuto; veja também no spam.") + "</p>" +
      inp("code", t("Code from the e-mail", "Código do e-mail"), d.code, e.code, ' inputmode="numeric" autocomplete="one-time-code"') +
      (e.lost ? "" : '<p class="small muted">' + t("No e-mail? ", "Não chegou? ") + moAct(t("Send a new code", "Mandar outro código"), "resend") + "</p>") +
      acts(e.lost ? btn("restart", t("Start again", "Começar de novo")) : pair(btn("back1", t("Back", "Voltar"), "secondary"), btn("step2", t("Check the code", "Verificar o código")))) + "</form>";
  }
  function step3() {
    var d = ui.d, e = ui.err || {};
    return '<form class="en-form" novalidate data-submit="step3">' + setupHead() + stepper(3) + topErr() +
      '<p class="small">' + t("Last step: the PIN of your Edenred app, the one it asks when it opens. With it, Rahvo can sign in on its own, a few times a day, without a new code.", "Último passo: o PIN da sua app Edenred, o que ela pede ao abrir. Com ele, o Rahvo consegue entrar sozinho, algumas vezes por dia, sem um novo código.") + "</p>" +
      inp("pin", t("Edenred app PIN", "PIN da app Edenred"), d.pin, e.pin, ' type="password" inputmode="numeric" autocomplete="off"', t("Kept encrypted on this server and never shown again. Removing the connection erases it.", "Guardado cifrado neste servidor e nunca mais mostrado. Remover a conexão apaga o PIN.")) +
      acts(btn("step3", ui.reauth ? t("Sign in again", "Entrar de novo") : t("Connect", "Conectar"))) + "</form>";
  }
  function connectedPanel() {
    function run(state, label, meta) {
      return '<li class="iv-run iv-run--' + state + '">' + (state === "done" ? mark("square", T.circle, 12) : state === "now" ? mark("half", T.half, 12) : mark("ring", "var(--ink-3)", 12)) + "<span><b>" + label + "</b><span>" + meta + "</span></span></li>";
    }
    return '<div class="en-form">' + head("Edenred", t("Connected", "Conectado")) + stepper(4) +
      banner("", mark("circle"), "<b>" + t("Edenred let Rahvo in.", "A Edenred deixou o Rahvo entrar.") + "</b> " + t("One meal card found: " + CARD + ". It is a new account in Rahvo, in euros.", "Um cartão encontrado: " + CARD + ". É uma nova conta no Rahvo, em euros.")) +
      '<div class="card card--flush"><ul class="list">' +
      line(LOGO, CARD, t("Meal card · active", "Vale-refeição · ativo"), '<span class="chip chip--ok">' + t("Added", "Adicionado") + "</span>") +
      line(mark("ring", "var(--ink-3)"), t("Creche · " + "•••• 1190", "Creche · " + "•••• 1190"), t("Not a meal card: not supported yet", "Não é vale-refeição: ainda não é suportado"), "") + "</ul></div>" +
      '<p class="overline" style="margin-top:8px">' + t("First sync", "Primeira sincronização") + '</p><ol class="iv-runs">' +
      run("done", t("Signed in with the PIN", "Entrou com o PIN"), t("Without a code: Rahvo can sync on its own", "Sem código: o Rahvo consegue sincronizar sozinho")) +
      run("done", t("Balance", "Saldo"), eur(D.BALANCE)) +
      run("now", t("Movements", "Movimentos"), t("Reading what Edenred gives…", "Lendo o que a Edenred dá…")) + "</ol>" +
      '<p class="small muted">' + t("Edenred gives the movements it has in one go. If its history starts later than the card, the account says from when, and you can import the older ones from a file.", "A Edenred dá os movimentos que tem de uma vez. Se o histórico começar depois do cartão, a conta diz a partir de quando, e dá para importar os mais antigos de um ficheiro.") + "</p>" +
      acts(pair(btn("close", t("Close", "Fechar"), "secondary"), '<a class="btn" href="account.html">' + t("Open the account", "Abrir a conta") + "</a>")) + "</div>";
  }

  /* --------------------------------------------------- the manual import */
  function importPanel() {
    return '<form class="en-form" novalidate data-submit="preview">' + head(ACCOUNT, t("Import movements", "Importar movimentos")) +
      '<p class="small">' + t("For when Edenred can't be synced, or for the months before Rahvo's history starts (" + day(D.HISTORY_START) + ").", "Para quando a Edenred não sincroniza, ou para os meses antes do histórico do Rahvo começar (" + day(D.HISTORY_START) + ").") + "</p>" +
      '<ol class="iv-steps"><li>' + t("On <b>myedenred.pt</b> or in the Edenred app, open the card's movements.", "No <b>myedenred.pt</b> ou na app Edenred, abra os movimentos do cartão.") + "</li>" +
      "<li>" + t("Export them if it lets you, or select the list and copy it.", "Exporte se der, ou selecione a lista e copie.") + "</li>" +
      "<li>" + t("Paste it here or choose the file. Nothing is saved before you see what Rahvo read.", "Cole aqui ou escolha o ficheiro. Nada é salvo antes de você ver o que o Rahvo leu.") + "</li></ol>" +
      '<div class="field"><label class="field__label" for="paste">' + t("Movements", "Movimentos") + '</label><textarea class="input ed-paste" id="paste" rows="8" spellcheck="false">' + esc(D.PASTE) + "</textarea>" +
      '<span class="field__hint">' + t("Per line: date, description, amount, and the balance after if it has one.", "Por linha: data, descrição, valor, e o saldo depois se tiver.") + "</span></div>" +
      '<p class="small">' + moAct(t("Or choose a file (CSV, text)", "Ou escolher um ficheiro (CSV, texto)"), "file") + "</p>" +
      acts(btn("preview", t("Read it", "Ler"))) + "</form>";
  }
  function previewPanel() {
    var P = D.PREVIEW, n = function (s) { return P.filter(function (x) { return x.state === s; }); };
    var neu = n("new"), known = n("known"), bad = n("bad");
    var label = { "new": t("New", "Novo"), known: t("Already there", "Já existe"), bad: t("Can't read", "Não lido") };
    var chip = { "new": "chip--ok", known: "chip--plain", bad: "chip--bad" };
    var rows = P.map(function (x) {
      var meta = (x.date ? day(x.date) + " · " : "") + t("line ", "linha ") + x.line + (x.balance != null ? " · " + t("balance after ", "saldo depois ") + eur(x.balance) : "");
      if (x.state === "bad") meta = t("line " + x.line + " · not a movement: no date or amount", "linha " + x.line + " · não é movimento: sem data nem valor");
      return line(x.state === "new" ? '<input type="checkbox" checked aria-label="' + t("Import", "Importar") + '">' : '<input type="checkbox" disabled aria-label="' + t("Import", "Importar") + '">', esc(x.text), meta,
        (x.amount != null ? '<span class="amount d-block' + (x.amount > 0 ? " amount--in" : "") + '">' + plus(x.amount) + "</span>" : "") + '<span class="chip ' + chip[x.state] + '">' + label[x.state] + "</span>", null, x.state !== "new" ? " ed-dim" : "");
    });
    var sum = neu.reduce(function (a, x) { return a + x.amount; }, 0);
    return '<div class="en-form">' + head(ACCOUNT, t("What Rahvo read", "O que o Rahvo leu")) +
      '<dl class="mo-sum"><div><dt>' + t("Lines read", "Linhas lidas") + '</dt><dd class="num">' + P.length + "</dd></div>" +
      "<div><dt>" + t("New", "Novos") + '</dt><dd class="num">' + neu.length + " · " + day("2026-10-20") + " – " + day("2026-10-26") + "</dd></div>" +
      "<div><dt>" + t("Already in Rahvo", "Já no Rahvo") + '</dt><dd class="num">' + known.length + "</dd></div>" +
      "<div><dt>" + t("Can't read", "Não lidas") + '</dt><dd class="num">' + bad.length + "</dd></div></dl>" +
      ok(t("The balances link up: the last new line ends at " + eur(19140) + ", the balance before " + day(D.HISTORY_START) + ".", "Os saldos batem: a última linha nova termina em " + eur(19140) + ", o saldo antes de " + day(D.HISTORY_START) + ".")) +
      '<div class="card card--flush"><ul class="list">' + rows.join("") + "</ul></div>" +
      '<p class="small muted">' + t("“Already there” means the same date, amount and balance after. The new ones are written by hand: you can edit or delete them later. A positive amount is a top-up (income), a negative one a purchase.", "“Já existe” quer dizer mesma data, valor e saldo depois. Os novos ficam como escritos à mão: dá para editar ou apagar depois. Valor positivo é carregamento (rendimento), negativo é compra.") + "</p>" +
      acts(pair(btn("import", t("Back", "Voltar"), "secondary"), btn("imported", t("Import " + neu.length + " movements · " + plus(sum), "Importar " + neu.length + " movimentos · " + plus(sum))))) + "</div>";
  }
  function removePanel() {
    return '<div class="en-form">' + head(ACCOUNT, t("Remove the connection?", "Remover a conexão?")) +
      '<p class="small">' + t("Rahvo erases the Edenred sign-in token and your PIN. The account and its movements stay, as an account kept by hand: you can import files into it.", "O Rahvo apaga o token de acesso da Edenred e o seu PIN. A conta e os movimentos ficam, como conta mantida à mão: dá para importar ficheiros nela.") + "</p>" +
      '<p class="small muted">' + t("Edenred has no way for Rahvo to sign the token out there. Without the PIN it is useless.", "A Edenred não tem como o Rahvo encerrar o token lá. Sem o PIN ele não serve para nada.") + "</p>" +
      acts(pair(btn("close", t("Keep it", "Manter"), "secondary"), btn("close", t("Remove", "Remover"), "danger"))) + "</div>";
  }

  /* ---------------------------------------------------- screen: accounts */
  function edenredRow() {
    var st = {
      connected: [t("First sync · reading the movements…", "Primeira sincronização · lendo os movimentos…"), '<span class="chip chip--warn">' + t("Syncing", "Sincronizando") + "</span>"],
      "reauth-needed": [t("Edenred asks you to sign in again", "A Edenred pede para entrar de novo"), '<span class="chip chip--warn">' + t("Sign in", "Entrar") + "</span>"],
      failed: [t("Not syncing since " + day("2026-12-16") + ", 12:00", "Sem sincronizar desde " + day("2026-12-16") + ", 12:00"), '<span class="chip chip--bad">' + t("Failing", "Falhando") + "</span>"]
    }[start];
    return st ? line(LOGO, CARD, st[0], st[1], 'data-go="account.html"')
      : line(LOGO, CARD, t("Synced " + D.LAST_SYNC + " · topped up " + day("2026-11-27"), "Sincronizado às " + D.LAST_SYNC + " · carregado em " + day("2026-11-27")), '<span class="num d-block">' + eur(D.BALANCE) + "</span>", 'data-go="account.html"');
  }
  function accountsHTML() {
    var top = start === "reauth-needed" ? banner("warn", mark("half"), "<b>" + t("Edenred asks you to sign in again.", "A Edenred pede para você entrar de novo.") + "</b> " + t("The meal card isn't syncing until you do.", "O vale-refeição não sincroniza até você entrar."), moAct(t("Re-authenticate", "Reautenticar"), null, "reauth.html")) : "";
    return top + section(t("Bank connections", "Conexões com bancos"), list([
      line("BK", t("Your bank", "Seu banco"), t("Checking and Card · synced 5 min ago", "Conta corrente e Cartão · sincronizado há 5 min"), '<span class="chip chip--ok">' + t("Active", "Ativa") + "</span>")])) +
      section(t("Meal card", "Vale-refeição"), list([edenredRow()]), '<span class="amount">' + eur(D.BALANCE) + "</span>") +
      section(t("Kept by hand", "Mantidas à mão"), list([
        line(mark("square"), t("Cash", "Dinheiro"), t("5 transactions · last on ", "5 transações · última em ") + day("2026-12-16"), "")]));
  }
  function addPanel() {
    function opt(lead, title, meta, act) { return line(lead, title, meta, window.rahvoIcon("chevron"), 'data-do="' + act + '"'); }
    return '<div class="en-form">' + head(t("Accounts", "Contas"), t("Add an account", "Adicionar uma conta")) +
      '<div class="card card--flush"><ul class="list">' +
      opt("BK", t("A bank", "Um banco"), t("Sign in at your bank; its accounts sync on their own", "Entre no seu banco; as contas sincronizam sozinhas"), "close") +
      opt('<span class="iv-logo" aria-hidden="true">T2</span>', "Trading 212", t("Invest or Stocks ISA · with an API key, read-only", "Invest ou Stocks ISA · com uma chave de API, só leitura"), "close") +
      opt(LOGO, t("Edenred meal card", "Vale-refeição Edenred"), t("Refeição · with your Edenred login, a code and your PIN", "Refeição · com o login da Edenred, um código e o PIN"), "connect") +
      opt(mark("square"), t("Kept by hand", "Mantida à mão"), t("Cash: what nothing syncs", "Dinheiro: o que nada sincroniza"), "close") +
      '</ul></div><div class="en-pad"></div></div>';
  }

  /* --------------------------------------------------- screen: the account */
  function figure(n, h) {
    var parts = (Math.abs(n) / 100).toFixed(2).split("."), int = parts[0].replace(/\B(?=(\d{3})+(?!\d))/g, t(",", "."));
    return '<span class="figure" role="img" aria-label="' + eur(n) + '"><span class="figure__cur">' + DM.svg("€", { height: Math.round(h * .5) + "px" }) + "</span>" +
      '<span class="figure__int">' + DM.svg(int, { height: h + "px", shape: "square" }) + '</span><span class="figure__dec">' + DM.svg(t(".", ",") + parts[1], { height: Math.round(h * .5) + "px" }) + "</span></span>";
  }
  function hero() {
    var when = {
      maintenance: t("Balance · Edenred at " + day("2026-12-17") + ", 23:00", "Saldo · Edenred em " + day("2026-12-17") + ", 23:00"),
      "maintenance-long": t("Balance · Edenred at " + day("2026-12-17") + ", 18:00", "Saldo · Edenred em " + day("2026-12-17") + ", 18:00"),
      failed: t("Balance · last known, " + day("2026-12-16") + ", 12:00", "Saldo · último conhecido, " + day("2026-12-16") + ", 12:00"),
      "reauth-needed": t("Balance · last known, " + day("2026-12-18") + ", 07:15", "Saldo · último conhecido, " + day("2026-12-18") + ", 07:15")
    }[start] || t("Balance · Edenred at " + D.LAST_SYNC, "Saldo · Edenred às " + D.LAST_SYNC);
    return '<section class="card hero mo-hero iv-hero" aria-labelledby="bal"><div class="mo-hero__btn"><span class="overline" id="bal">' + when + "</span>" +
      '<span class="mo-hero__fig">' + figure(D.BALANCE, 44) + "</span></div>" +
      '<ul class="mo-hero__facts"><li><b>' + plus(D.TOPUP) + "</b> " + t("topped up " + day("2026-11-27"), "carregado em " + day("2026-11-27")) + "</li><li><b>" + eur(D.SPENT) + "</b> " + t("spent since", "gasto desde então") + "</li></ul></section>";
  }
  function stateBanner() {
    if (start === "maintenance") return banner("", mark("ring", "currentColor"), "<b>" + t("Edenred is in its nightly maintenance.", "A Edenred está na manutenção da noite.") + "</b> " +
      t("It usually lasts from 01:00 to 07:00. Rahvo doesn't sync then; the next sync is at 07:15. Nothing to do.", "Costuma ir das 01:00 às 07:00. O Rahvo não sincroniza nesse horário; a próxima é às 07:15. Nada a fazer."));
    if (start === "maintenance-long") return banner("", mark("ring", "currentColor"), "<b>" + t("Edenred has been in maintenance since " + day("2026-12-17") + ", 22:00.", "A Edenred está em manutenção desde " + day("2026-12-17") + ", 22:00.") + "</b> " +
      t("Its site shows a maintenance page. Rahvo keeps trying with each sync; nothing is lost while it waits.", "O site mostra uma página de manutenção. O Rahvo continua tentando a cada sincronização; nada se perde enquanto espera."));
    if (start === "failed") return banner("bad", mark("diamond", "currentColor"), "<b>" + t("Rahvo can't sync Edenred since " + day("2026-12-16") + ", 12:00.", "O Rahvo não sincroniza a Edenred desde " + day("2026-12-16") + ", 12:00.") + "</b> " +
      t("Edenred answers something Rahvo doesn't know: its app may have changed. What is here stays. Until a Rahvo update fixes it, you can import the movements from a file.", "A Edenred responde algo que o Rahvo não conhece: a app dela pode ter mudado. O que está aqui continua. Até uma atualização do Rahvo resolver, dá para importar os movimentos de um ficheiro."),
      moAct(t("Try now", "Tentar agora"), "retry") + moAct(t("Import a file", "Importar um ficheiro"), "import") + moAct(t("What happened", "O que aconteceu"), "runs"));
    if (start === "reauth-needed") return banner("warn", mark("half"), "<b>" + t("Edenred asks you to sign in again.", "A Edenred pede para você entrar de novo.") + "</b> " +
      t("It wants the e-mail code once more. Syncing has stopped until you do; nothing is lost.", "Ela quer o código do e-mail mais uma vez. A sincronização parou até você entrar; nada se perde."),
      moAct(t("Re-authenticate", "Reautenticar"), null, "reauth.html"));
    return ok(t("Balance matches Edenred · every movement links to the one before", "O saldo bate com a Edenred · cada movimento liga ao anterior"));
  }
  function connectionCard() {
    var st = {
      maintenance: '<span class="chip chip--plain">' + t("Maintenance · next try 07:15", "Manutenção · próxima tentativa 07:15") + "</span>",
      "maintenance-long": '<span class="chip chip--plain">' + t("Maintenance · trying each sync", "Manutenção · tentando a cada sincronização") + "</span>",
      failed: '<span class="chip chip--bad">' + t("Failing since " + day("2026-12-16"), "Falhando desde " + day("2026-12-16")) + "</span>",
      "reauth-needed": '<span class="chip chip--warn">' + t("Sign in again", "Entrar de novo") + "</span>"
    }[start] || '<span class="chip chip--ok">' + t("Synced " + D.LAST_SYNC, "Sincronizado às " + D.LAST_SYNC) + "</span>";
    return '<div class="card iv-conn"><p class="overline">' + t("Connection", "Conexão") + "</p>" + fields([
      [t("Status", "Status"), st],
      [t("Card", "Cartão"), CARD],
      [t("Kept", "Guardado"), t("Sign-in token and PIN, encrypted. Not your e-mail or password", "Token de acesso e PIN, cifrados. Nem e-mail nem senha")],
      [t("Syncs", "Sincroniza"), t("4 times a day, never 01:00–07:00 · next " + D.NEXT_SYNC, "4 vezes ao dia, nunca 01:00–07:00 · próxima às " + D.NEXT_SYNC)],
      [t("History", "Histórico"), t("From " + day(D.HISTORY_START) + ": Edenred gives nothing older", "Desde " + day(D.HISTORY_START) + ": a Edenred não dá nada mais antigo")]]) +
      '<div class="iv-conn__acts">' + (start === "reauth-needed" ? moAct(t("Re-authenticate", "Reautenticar"), null, "reauth.html") : moAct(t("Sync now", "Sincronizar agora"), "sync")) +
      moAct(t("Import movements", "Importar movimentos"), "import") + (start === "reauth-needed" ? "" : moAct(t("Re-authenticate", "Reautenticar"), null, "reauth.html")) + moAct(t("Remove the connection", "Remover a conexão"), "remove") + "</div></div>";
  }
  function moveRow(m) {
    var topup = m.type === 4040;
    var title = topup ? t("Top-up · employer", "Carregamento · empregador") : esc(m.merchant);
    var meta = topup ? t("Income · " + m.time + " · never a transfer", "Rendimento · " + m.time + " · nunca transferência")
      : (D.MCC[m.mcc] || t("No category", "Sem categoria")) + " · MCC " + m.mcc + " · " + m.time;
    return line(mark(topup ? "vbar" : "circle"), title, day(m.date) + " · " + meta,
      '<span class="amount d-block' + (topup ? " amount--in" : "") + '">' + plus(m.amount) + '</span><span class="iv-share d-block">' + eur(m.balance) + "</span>");
  }
  function accountHTML() {
    return stateBanner() + hero() +
      section(t("Movements · since the top-up", "Movimentos · desde o carregamento"), list(D.MOVES.map(moveRow)) +
        '<p class="en-foot iv-foot">' + t("Under each amount, the balance after it, as Edenred gives it. History from " + day(D.HISTORY_START) + ". ", "Debaixo de cada valor, o saldo depois dele, como a Edenred dá. Histórico desde " + day(D.HISTORY_START) + ". ") +
        '<a href="../entry/transactions.html">' + t("All transactions", "Todas as transações") + "</a></p>") +
      section(t("In the month", "No mês"), '<div class="card">' + '<dl class="mo-sum"><div><dt>' + t("Top-up · income", "Carregamento · rendimento") + '</dt><dd class="amount">' + plus(D.TOPUP) + "</dd></div>" +
        "<div><dt>" + t("Purchases · expenses", "Compras · despesas") + '</dt><dd class="amount">' + eur(-D.SPENT) + "</dd></div></dl>" +
        '<p class="mo-detail__foot">' + t("Free now includes " + eur(D.BALANCE) + " on the meal card, which only buys food (open decision 1).", "O Livre agora inclui " + eur(D.BALANCE) + " no vale-refeição, que só compra comida (decisão em aberto 1).") + "</p></div>") +
      (beside() ? "" : section(t("Connection", "Conexão"), connectionCard()));
  }

  /* ---------------------------------------------------------------- draw */
  var PANELS = { add: addPanel, step1: step1, step2: step2, step3: step3, connected: connectedPanel, import: importPanel, preview: previewPanel, remove: removePanel };
  function draw() {
    main.innerHTML = { accounts: accountsHTML, account: accountHTML }[view]();
    var panel = ui.mode && PANELS[ui.mode] ? PANELS[ui.mode]() : null;
    var inSheet = panel && !beside();
    if (aside) aside.innerHTML = beside() ? (panel || '<div class="en-pad">' + connectionCard() + "</div>") : "";
    sheet.querySelector(".mo-sheet-body").innerHTML = inSheet ? panel : "";
    sheet.classList.toggle("is-open", !!inSheet);
    document.documentElement.classList.toggle("en-open", !!inSheet);
    document.querySelector(".app").inert = !!inSheet;
  }
  function open(mode, more) { ui = Object.assign({ mode: mode, d: ui.d || blank(), reauth: ui.reauth }, more || {}); }
  function blank() { return { email: "", password: "", code: "", pin: "" }; }
  function filled(more) { return Object.assign({ email: D.EMAIL, password: "placeholder-pw", code: "", pin: "" }, more || {}); }
  var UNAVAILABLE = "<b>" + t("Edenred is in maintenance.", "A Edenred está em manutenção.") + "</b> " + t("It usually is from 01:00 to 07:00. Try again later; nothing was kept.", "Costuma estar das 01:00 às 07:00. Tente mais tarde; nada foi guardado.");

  var STARTS = {
    add: function () { open("add"); },
    connect: function () { open("step1", { d: filled() }); },
    "connect-wrong": function () { open("step1", { d: filled(), err: {
      top: "<b>" + t("Edenred didn't accept this e-mail and password.", "A Edenred não aceitou este e-mail e senha.") + "</b> " + t("Check them on myedenred.pt. After a few wrong tries Edenred may block sign-in for a while.", "Confira no myedenred.pt. Depois de algumas tentativas erradas a Edenred pode bloquear o acesso por um tempo."),
      email: t("Check this e-mail.", "Confira este e-mail."), password: t("Or this password.", "Ou esta senha.") } }); },
    "connect-down": function () { open("step1", { d: filled(), err: { kind: "warn", top: UNAVAILABLE } }); },
    code: function () { open("step2", { d: filled() }); },
    "code-wrong": function () { open("step2", { d: filled({ code: "482915" }), err: { code: t("Wrong code. Check the latest Edenred e-mail.", "Código errado. Veja o e-mail mais recente da Edenred.") } }); },
    "code-lost": function () { open("step2", { d: filled({ code: "482915" }), err: { lost: true,
      top: "<b>" + t("The sign-in expired.", "O acesso expirou.") + "</b> " + t("Edenred keeps a code only for a few minutes, in one session. Start again: Rahvo asks for a new code.", "A Edenred guarda um código só por alguns minutos, numa sessão. Comece de novo: o Rahvo pede um novo código.") } }); },
    pin: function () { open("step3", { d: filled({ pin: "0000" }) }); },
    "pin-wrong": function () { open("step3", { d: filled({ pin: "0000" }), err: { pin: t("Edenred didn't accept this PIN. Rahvo won't try it again on its own.", "A Edenred não aceitou este PIN. O Rahvo não vai tentar de novo sozinho.") } }); },
    connected: function () { open("connected"); },
    reauth: function () { ui = { reauth: true }; open("step1", { d: blank(), reauth: true }); },
    "reauth-code": function () { ui = { reauth: true }; open("step2", { d: filled(), reauth: true }); },
    "reauth-other": function () { ui = { reauth: true }; open("step3", { d: filled({ email: "outro@example.com", pin: "0000" }), reauth: true, err: {
      top: "<b>" + t("This is another Edenred login.", "Este é outro login da Edenred.") + "</b> " + t("It has none of this account's cards. To add that one, use Add → Edenred. This account keeps waiting for its own login.", "Ele não tem nenhum cartão desta conta. Para adicionar aquele, use Adicionar → Edenred. Esta conta continua esperando o próprio login.") } }); },
    import: function () { open("import"); },
    preview: function () { open("preview"); }
  };

  var NOTES = {
    accounts: [
      t("The meal card replaces the “Meal card” kept by hand of the earlier mockups. It gets a group of its own in Accounts, with its balance.", "O vale-refeição substitui o “Vale-refeição” mantido à mão dos mockups anteriores. Ganha um grupo próprio em Contas, com o saldo."),
      t("Setup is 3 steps: e-mail and password, the code Edenred e-mails, the PIN. The three run in one Edenred session that the server keeps in memory for 10 minutes; a restart or a slow code means starting again.", "O setup tem 3 passos: e-mail e senha, o código que a Edenred manda por e-mail, o PIN. Os três correm numa sessão da Edenred que o servidor guarda em memória por 10 minutos; um reinício ou um código lento obriga a começar de novo."),
      t("Kept, encrypted: the sign-in token Edenred gives at the PIN step, and the PIN. Not the e-mail or password (spec 10, open decision 3).", "Guardados, cifrados: o token de acesso que a Edenred dá no passo do PIN, e o PIN. Nem o e-mail nem a senha (spec 10, decisão em aberto 3)."),
      t("Only Refeição cards become accounts; others are listed as not supported (open decision 7).", "Só cartões Refeição viram conta; os outros aparecem como não suportados (decisão em aberto 7).")],
    account: [
      t("Like any account, with what the meal card adds: the balance after each movement, under its amount, which Rahvo checks link to link.", "Como qualquer conta, com o que o vale-refeição acrescenta: o saldo depois de cada movimento, debaixo do valor, que o Rahvo confere elo a elo."),
      t("The top-up is income from the employer: never a transfer, never the main income. Purchases are expenses, categorised from their MCC.", "O carregamento é rendimento do empregador: nunca transferência, nunca o rendimento principal. Compras são despesas, categorizadas pelo MCC."),
      t("Sync states: up to date (green line), maintenance (no colour: nightly window or Edenred's maintenance page, never an alert), sign in again (yellow), failing for 24 h (red, with the import).", "Estados do sync: em dia (linha verde), manutenção (sem cor: janela da noite ou página de manutenção da Edenred, nunca alerta), entrar de novo (amarelo), falhando há 24 h (vermelho, com o import)."),
      t("The import is Plan B: pasted text or a simple CSV, a preview, and nothing saved before “Import”. Imported lines are manual transactions.", "O import é o Plano B: texto colado ou um CSV simples, uma prévia, e nada salvo antes de “Importar”. Linhas importadas são transações manuais.")]
  };
  function frame() {
    var names = { month: t("Month", "Mês"), transactions: t("Transactions", "Transações"), review: t("Review", "Revisão"), accounts: t("Accounts", "Contas"), settings: t("Settings", "Ajustes") };
    var to = { month: "../month/month.html", transactions: "../entry/transactions.html", review: "../shell/review.html", accounts: "accounts.html", settings: "../shell/settings.html" };
    var word = { accounts: names.accounts, account: "Edenred" }[view], title = document.querySelector(".topbar__title");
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
    if (view === "accounts") title.insertAdjacentHTML("afterend", '<span class="en-add"><button class="icon-btn" type="button" data-do="add" aria-label="' + t("Add an account", "Adicionar uma conta") + '">' + DM.icon("plus", { shape: "square", height: "21px" }) + '</button><button class="btn" type="button" data-do="add">' + t("Add", "Adicionar") + "</button></span>");
    if (view === "account") title.insertAdjacentHTML("beforebegin", '<a class="icon-btn en-back" href="accounts.html" aria-label="' + t("Back", "Voltar") + '">' + window.rahvoIcon("back") + "</a>");
    document.querySelector(".mo-sub").textContent = { accounts: t("Where your money is", "Onde está o seu dinheiro"), account: CARD + " · " + t("in euros", "em euros") }[view];
    document.querySelector(".dn ul").innerHTML = NOTES[view].map(function (x) { return "<li>" + x + "</li>"; }).join("");
    var b = document.createElement("button");
    b.type = "button";
    b.textContent = t("EN → PT", "PT → EN");
    b.title = t("Ver em português", "See it in English");
    b.addEventListener("click", E.switchLang);
    document.querySelector(".mock").appendChild(b);
  }

  function act(k) {
    if (k === "close") { ui = { mode: null }; return draw(); }
    if (k === "add") { open("add"); return draw(); }
    if (k === "connect") { ui = {}; open("step1", { d: blank() }); return draw(); }
    if (k === "step1" || k === "resend") { open("step2", { err: null }); draw(); if (k === "resend") toast(t("Edenred sent a new code.", "A Edenred mandou um novo código.")); return; }
    if (k === "back1" || k === "restart") { open("step1", { err: null }); return draw(); }
    if (k === "step2") { open("step3", { err: null }); return draw(); }
    if (k === "step3") {
      if (ui.reauth) { ui = { mode: null }; draw(); return toast(t("Signed in again. Catching up from " + day("2026-12-18") + ": 2 new movements, the chain holds.", "Entrou de novo. Atualizando desde " + day("2026-12-18") + ": 2 movimentos novos, a corrente bate.")); }
      open("connected"); return draw();
    }
    if (k === "import") { open("import"); return draw(); }
    if (k === "preview") { open("preview"); return draw(); }
    if (k === "imported") { ui = { mode: null }; draw(); return toast(t("4 movements imported, 20–26 Oct. History now from 20 Oct.", "4 movimentos importados, 20–26 out. Histórico agora desde 20 out.")); }
    if (k === "remove") { open("remove"); return draw(); }
    if (k === "file") return toast(t("A file picker opens here.", "Aqui abre a escolha do ficheiro."));
    if (k === "sync") return toast(t("Syncing… Edenred answered: nothing new.", "Sincronizando… A Edenred respondeu: nada novo."));
    if (k === "retry") return toast(t("Trying… Edenred still answers something Rahvo doesn't know.", "Tentando… A Edenred ainda responde algo que o Rahvo não conhece."));
    if (k === "runs") return toast(t("The last runs: each one got an answer with no movement list.", "As últimas execuções: cada uma recebeu uma resposta sem lista de movimentos."));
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
    main = document.getElementById("en-main"); aside = document.querySelector(".mo-aside"); sheet = document.querySelector(".en-sheet");
    frame();
    if (STARTS[start]) STARTS[start]();
    draw();
    document.addEventListener("click", function (e) {
      var a = e.target.closest('a[href*=".html"]');
      if (a && a.getAttribute("href").indexOf("?") < 0) { var h = a.getAttribute("href").split("#"); a.setAttribute("href", h[0] + "?lang=" + E.lang + (h[1] ? "#" + h[1] : "")); return; }
      var b = e.target.closest("[data-do]");
      if (b) { e.preventDefault(); return act(b.dataset.do); }
      var go = e.target.closest("[data-go]");
      if (go) { location.href = go.dataset.go + "?lang=" + E.lang; return; }
      if (e.target.matches(".en-sheet .sheet__scrim")) { ui = { mode: null }; draw(); }
    });
    document.addEventListener("submit", function (e) { e.preventDefault(); var f = e.target.closest("[data-submit]"); if (f) act(f.dataset.submit); });
    document.addEventListener("keydown", function (e) { if (e.key === "Escape") { ui = { mode: null }; draw(); } });
    wide.addEventListener("change", function () { draw(); });
  });
})();
