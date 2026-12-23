/*
 * Rahvo mockups, issue #49: the made-up Trading 212 account the investment
 * pages share. Not app code. Language and money come from
 * ../entry/assets/data.js (window.rahvoEntry).
 *
 * Everything adds up the way spec 08 says it is stored:
 *   cash         = deposits − withdrawals + dividends + interest − fees − buys + sells
 *   investments  = Σ position value (Trading 212's walletImpact, in EUR)
 *   total        = cash + investments
 * Amounts are integers in cents. Names of instruments are public market
 * data; the account, its key and every figure are invented.
 */
(function () {
  "use strict";
  var E = window.rahvoEntry, t = E.t;

  var TODAY = "2026-12-18", AS_OF = "14:00", START = "2026-02-03";

  /* Open positions, from the last value refresh (GET /equity/positions).
   * price: instrument currency, kept as the decimal string the API gives.
   * value and cost: account currency (EUR), from walletImpact. */
  var POSITIONS = [
    { tk: "VWRL", isin: "IE00B3RBWM25", name: "Vanguard FTSE All-World (Dist)", kind: "ETF", cur: "EUR", q: 38.4213, price: "131.62", value: 505701, cost: 438000, since: "2026-02-03" },
    { tk: "EIMI", isin: "IE00BKM4GZ66", name: "iShares Core MSCI EM IMI", kind: "ETF", cur: "EUR", q: 52.1, price: "33.18", value: 172868, cost: 161040, since: "2026-04-02" },
    { tk: "AAPL", isin: "US0378331005", name: "Apple", kind: t("Stock", "Ação"), cur: "USD", q: 3.2, price: "253.95", value: 75639, cost: 69020, since: "2026-06-10" },
    { tk: "O", isin: "US7561091049", name: "Realty Income", kind: t("Stock", "Ação"), cur: "USD", q: 12, price: "58.66", value: 65620, cost: 70010, since: "2026-05-14" }
  ];
  var INVESTED = POSITIONS.reduce(function (a, p) { return a + p.value; }, 0);   // 819828
  var COST = POSITIONS.reduce(function (a, p) { return a + p.cost; }, 0);        // 738070
  var CASH = 14235, TOTAL = CASH + INVESTED;                                     // 834063

  /* Cash movements: the account's transactions (spec 08, "Transactions"). */
  function M(date, type, amount, more) { return Object.assign({ date: date, type: type, amount: amount }, more || {}); }
  var MOVES = [
    M("2026-02-03", "deposit", 500000, { pair: "checking" }),
    M("2026-04-02", "deposit", 170000, { pair: "checking" })
  ];
  ["03", "04", "05", "06", "07", "08", "09", "10", "11", "12"].forEach(function (m) {
    MOVES.push(M("2026-" + m + "-16", "deposit", 10000, { pair: "checking" }));
  });
  MOVES.push(M("2026-07-20", "withdraw", -25000, { pair: "checking" }));
  var DIVS = [
    M("2026-03-25", "dividend", 1312, { tk: "VWRL", dtype: "ORDINARY", shares: "33.1" }),
    M("2026-06-12", "dividend", 214, { tk: "O", dtype: "ORDINARY", shares: "12" }),
    M("2026-06-24", "dividend", 2208, { tk: "VWRL", dtype: "ORDINARY", shares: "35.5" }),
    M("2026-07-14", "dividend", 214, { tk: "O", dtype: "ORDINARY", shares: "12" }),
    M("2026-08-13", "dividend", 113, { tk: "AAPL", dtype: "ORDINARY", shares: "3.2" }),
    M("2026-08-14", "dividend", 216, { tk: "O", dtype: "ORDINARY", shares: "12" }),
    M("2026-09-12", "dividend", 217, { tk: "O", dtype: "ORDINARY", shares: "12" }),
    M("2026-09-24", "dividend", 1630, { tk: "VWRL", dtype: "ORDINARY", shares: "36.9" }),
    M("2026-10-14", "dividend", 218, { tk: "O", dtype: "ORDINARY", shares: "12" }),
    M("2026-11-13", "dividend", 112, { tk: "AAPL", dtype: "ORDINARY", shares: "3.2" }),
    M("2026-11-14", "dividend", 219, { tk: "O", dtype: "ORDINARY", shares: "12" }),
    M("2026-12-11", "dividend", 1847, { tk: "VWRL", dtype: "ORDINARY", shares: "37.66" }),
    M("2026-12-12", "dividend", 221, { tk: "O", dtype: "ORDINARY", shares: "12" })
  ];
  var INTEREST = [
    M("2026-09-01", "interest", 52), M("2026-10-01", "interest", 47),
    M("2026-11-01", "interest", 38), M("2026-12-01", "interest", 41)
  ];
  var ALL = MOVES.concat(DIVS, INTEREST).sort(function (a, b) { return a.date < b.date ? 1 : a.date > b.date ? -1 : 0; });
  function total(list, type) { return list.filter(function (x) { return !type || x.type === type; }).reduce(function (a, x) { return a + x.amount; }, 0); }
  var PUT_IN = total(MOVES, "deposit"), TAKEN_OUT = -total(MOVES, "withdraw"), NET_IN = PUT_IN - TAKEN_OUT;   // 770000, 25000, 745000
  var DIV_TOTAL = total(DIVS), INT_TOTAL = total(INTEREST);

  /* Fills, buys and sells (record layer, not transactions). A few per
   * holding are shown; "and n more" stands for the rest. */
  var FILLS = {
    VWRL: [
      { at: "2026-12-16", side: "buy", q: "0.7597", price: "131.63", cur: "EUR", net: -10000 },
      { at: "2026-11-17", side: "buy", q: "0.7752", price: "129.00", cur: "EUR", net: -10000 },
      { at: "2026-10-16", side: "buy", q: "0.7905", price: "126.50", cur: "EUR", net: -10000 },
      { at: "2026-09-16", side: "buy", q: "0.8130", price: "123.00", cur: "EUR", net: -10000 },
      { at: "2026-02-03", side: "buy", q: "30.0000", price: "118.20", cur: "EUR", net: -354600 }
    ],
    AAPL: [
      { at: "2026-06-10", side: "buy", q: "3.2000", price: "231.40", cur: "USD", net: -69020, fx: "0.9307", fee: 103 }
    ],
    O: [
      { at: "2026-05-14", side: "buy", q: "12.0000", price: "63.12", cur: "USD", net: -70010, fx: "0.9229", fee: 106 }
    ],
    EIMI: [
      { at: "2026-04-02", side: "buy", q: "52.1000", price: "30.91", cur: "EUR", net: -161040 }
    ]
  };
  var MORE_FILLS = { VWRL: 6, AAPL: 0, O: 0, EIMI: 0 };

  /* Value over time: Friday snapshots from the history start, as the daily
   * snapshot of that day (spec 08, "Value over time"). Net put in steps up on
   * each deposit; the value wanders around it. Deterministic, so every page
   * draws the same line. */
  function weekly() {
    var out = [], d = new Date(START + "T00:00:00Z"), drift = [0, .4, -.6, .9, 1.4, .8, 2.1, 1.6, 2.8, 3.4, 2.6, 3.9];
    var i = 0;
    while (d.toISOString().slice(0, 10) <= TODAY) {
      var iso = d.toISOString().slice(0, 10), net = 0;
      MOVES.forEach(function (x) { if (x.date <= iso) net += x.amount; });
      var m = d.getUTCMonth(), wob = Math.sin(i * 1.7) * .9 + Math.cos(i * .6) * .7;
      var pct = (drift[m - 1] || 0) + wob + i * .12;
      out.push({ date: iso, net: net, value: Math.round(net * (1 + pct / 100)) });
      d.setUTCDate(d.getUTCDate() + 7); i++;
    }
    out.push({ date: TODAY, net: NET_IN, value: TOTAL });
    return out;
  }

  window.rahvoInv = {
    TODAY: TODAY, AS_OF: AS_OF, START: START, POSITIONS: POSITIONS, INVESTED: INVESTED, COST: COST, CASH: CASH, TOTAL: TOTAL,
    MOVES: MOVES, DIVS: DIVS, INTEREST: INTEREST, ALL: ALL, PUT_IN: PUT_IN, TAKEN_OUT: TAKEN_OUT, NET_IN: NET_IN,
    DIV_TOTAL: DIV_TOTAL, INT_TOTAL: INT_TOTAL, FILLS: FILLS, MORE_FILLS: MORE_FILLS, weekly: weekly,
    /* Reported by Trading 212 (open decision 6): never computed by Rahvo */
    REPORTED: { unrealized: INVESTED - COST, realized: -1614 },
    KEY_END: "7Q2F", KEY_ADDED: "2026-02-03", KEY_EXPIRES: "2027-01-01"
  };
})();
