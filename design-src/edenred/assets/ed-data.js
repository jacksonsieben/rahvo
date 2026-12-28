/*
 * Rahvo mockups, issue #116: the made-up Edenred Refeição card the pages
 * share. Not app code. Language and money come from ../entry/assets/data.js
 * (window.rahvoEntry).
 *
 * Everything adds up the way spec 10 reads it: every movement carries the
 * balance after it, and previous balance + amount = balance, to the cent.
 * Amounts are integers in cents. Merchants, the card number, the e-mail and
 * every figure are invented.
 */
(function () {
  "use strict";
  var E = window.rahvoEntry, t = E.t;

  var TODAY = "2026-12-18", LAST_SYNC = "12:00", NEXT_SYNC = "18:00";
  var CARD_END = "4821", OPENING = 2135;   // the balance before 27 Nov

  /* [date (UTC), time (Lisbon), type, merchant, amount, mcc, Edenred's category] */
  var RAW = [
    ["2026-11-27", "08:12", 4040, null, 17600, "0", "Carregamento"],
    ["2026-11-28", "12:41", 4010, "CANTINA DO BAIRRO", -980, "5812", "Restauração"],
    ["2026-12-01", "13:05", 4010, "PADARIA AURORA", -645, "5462", "Padarias"],
    ["2026-12-03", "18:22", 4010, "MERCADO VERDE", -3270, "5411", "Supermercados"],
    ["2026-12-05", "12:30", 4010, "CANTINA DO BAIRRO", -980, "5812", "Restauração"],
    ["2026-12-09", "12:48", 4010, "TASCA DO LARGO", -1150, "5812", "Restauração"],
    ["2026-12-11", "19:10", 4010, "MERCADO VERDE", -2435, "5411", "Supermercados"],
    ["2026-12-15", "12:35", 4010, "CANTINA DO BAIRRO", -980, "5812", "Restauração"],
    ["2026-12-17", "13:02", 4010, "PADARIA AURORA", -590, "5462", "Padarias"]
  ];
  var bal = OPENING;
  var MOVES = RAW.map(function (r) {
    bal += r[4];
    return { date: r[0], time: r[1], type: r[2], merchant: r[3], amount: r[4], balance: bal, mcc: r[5], cat: r[6] };
  }).reverse();                                  // newest first, as the list shows them
  var BALANCE = bal;                             // 8705
  var TOPUP = 17600;
  var SPENT = -MOVES.filter(function (m) { return m.type === 4010; }).reduce(function (a, m) { return a + m.amount; }, 0);   // 11030

  /* Rahvo's category for each MCC (spec 05's merchant code signal) */
  var MCC = {
    "5812": t("Eating out", "Comer fora"),
    "5462": t("Groceries", "Mercado"),
    "5411": t("Groceries", "Mercado")
  };

  /* The text the import reads (Plan B). Lines 1 and 2 are already in Rahvo;
   * line 6 is a page footer, not a movement. Lines 3–7 are the days before
   * the first sync's history start (27 Oct): line 3's balance after, 191.40,
   * is the balance before the oldest synced movement, so the chain holds. */
  var PASTE = [
    "17/12/2026 13:02  Compra: PADARIA AURORA      -5,90   87,05",
    "15/12/2026 12:35  Compra: CANTINA DO BAIRRO   -9,80   92,95",
    "26/10/2026 08:05  Carregamento               176,00  191,40",
    "24/10/2026 12:52  Compra: CANTINA DO BAIRRO   -9,80   15,40",
    "22/10/2026 13:10  Compra: TASCA DO LARGO     -11,50   25,20",
    "— Página 1 de 2 —",
    "20/10/2026 18:40  Compra: MERCADO VERDE      -27,60   36,70"
  ].join("\n");
  var PREVIEW = [
    { line: 1, date: "2026-12-17", text: "PADARIA AURORA", amount: -590, balance: 8705, state: "known" },
    { line: 2, date: "2026-12-15", text: "CANTINA DO BAIRRO", amount: -980, balance: 9295, state: "known" },
    { line: 3, date: "2026-10-26", text: t("Top-up", "Carregamento"), amount: 17600, balance: 19140, state: "new" },
    { line: 4, date: "2026-10-24", text: "CANTINA DO BAIRRO", amount: -980, balance: 1540, state: "new" },
    { line: 5, date: "2026-10-22", text: "TASCA DO LARGO", amount: -1150, balance: 2520, state: "new" },
    { line: 6, date: null, text: "— Página 1 de 2 —", amount: null, balance: null, state: "bad" },
    { line: 7, date: "2026-10-20", text: "MERCADO VERDE", amount: -2760, balance: 3670, state: "new" }
  ];

  window.rahvoEd = {
    TODAY: TODAY, LAST_SYNC: LAST_SYNC, NEXT_SYNC: NEXT_SYNC, CARD_END: CARD_END, OPENING: OPENING,
    MOVES: MOVES, BALANCE: BALANCE, TOPUP: TOPUP, SPENT: SPENT, MCC: MCC,
    HISTORY_START: "2026-10-27", PASTE: PASTE, PREVIEW: PREVIEW,
    EMAIL_MASKED: "a•••@e•••.com", EMAIL: "alex@example.com"
  };
})();
