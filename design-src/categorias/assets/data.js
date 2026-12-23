/*
 * Rahvo mockups, issue #46: the categories, rules and assignments the pages
 * share, on top of the December of the entry mockups (../entry/assets/data.js).
 * Spec 05. Names, merchants and figures are invented. Not app code.
 */
(function () {
  "use strict";
  var E = window.rahvoEntry, t = E.t, D = "2026-12-";

  /* ---------------------------------------------------------- categories
   * The default list of spec 05, plus one of the user's own (Pets, never
   * used, so it can be deleted) and one archived (Hobbies). A child takes its
   * parent's mark. The mark is a shape of the matrix, and the shape brings
   * its colour (direction B ties each colour to one shape). */
  var cats = [];
  function C(id, kind, en, pt, parent, shape, more) {
    var c = Object.assign({ id: id, kind: kind, name: t(en, pt), parent: parent || null, shape: shape || null, n: 0, archived: false, def: true }, more);
    cats.push(c);
    return c;
  }
  C("housing", "expense", "Housing", "Moradia", null, "square", { n: 4 });
  C("rent", "expense", "Rent", "Aluguel", "housing", null, { n: 24 });
  C("utilities", "expense", "Utilities", "Contas da casa", "housing", null, { n: 22 });
  C("home", "expense", "Home", "Casa", "housing", null, { n: 9 });
  C("groceries", "expense", "Groceries", "Mercado", null, "triangle", { n: 212 });
  C("eating", "expense", "Eating out", "Comer fora", null, "quarter", { n: 96 });
  C("transport", "expense", "Transport", "Transporte", null, "vbar", { n: 3 });
  C("fuel", "expense", "Fuel", "Combustível", "transport", null, { n: 0 });
  C("public", "expense", "Public transport", "Transporte público", "transport", null, { n: 61 });
  C("car", "expense", "Car", "Carro", "transport", null, { n: 14 });
  C("health", "expense", "Health", "Saúde", null, "circle", { n: 31 });
  C("shopping", "expense", "Shopping", "Compras", null, "half", { n: 12 });
  C("clothes", "expense", "Clothes", "Roupas", "shopping", null, { n: 8 });
  C("electronics", "expense", "Electronics", "Eletrônicos", "shopping", null, { n: 3 });
  C("leisure", "expense", "Leisure", "Lazer", null, "ring", { n: 5 });
  C("subs", "expense", "Subscriptions", "Assinaturas", "leisure", null, { n: 24 });
  C("travel", "expense", "Travel", "Viagens", "leisure", null, { n: 6 });
  C("bills", "expense", "Bills and fees", "Contas e tarifas", null, "bar", { n: 0 });
  C("phone", "expense", "Phone and internet", "Telefone e internet", "bills", null, { n: 24 });
  C("fees", "expense", "Bank fees", "Tarifas bancárias", "bills", null, { n: 7 });
  C("insurance", "expense", "Insurance", "Seguros", "bills", null, { n: 2 });
  C("taxes", "expense", "Taxes", "Impostos", "bills", null, { n: 1 });
  C("education", "expense", "Education", "Educação", null, "square", { n: 2 });
  C("gifts", "expense", "Gifts and donations", "Presentes e doações", null, "triangle", { n: 11 });
  C("pets", "expense", "Pets", "Animais", null, "half", { def: false });
  C("hobbies", "expense", "Hobbies", "Hobbies", null, "quarter", { def: false, archived: true, n: 14 });
  C("salary", "income", "Salary", "Salário", null, "circle", { n: 24 });
  C("otherin", "income", "Other income", "Outras receitas", null, "ring", { n: 2 });
  C("refunds", "income", "Refunds from the state", "Restituições do governo", "otherin", null, { n: 2 });
  C("interest", "income", "Interest", "Juros", "otherin", null, { n: 11 });
  C("sales", "income", "Sales", "Vendas", "otherin", null, { n: 5 });

  /* Defaults a user may add back from "Add a default category" */
  var spare = [
    { key: "childcare", kind: "expense", name: t("Childcare", "Filhos") },
    { key: "beauty", kind: "expense", name: t("Personal care", "Cuidados pessoais") },
    { key: "cash", kind: "expense", name: t("Cash withdrawals", "Saques") },
    { key: "benefits", kind: "income", name: t("Benefits", "Benefícios") }
  ];

  /* --------------------------------------------------------------- rules
   * In the user's order. Two set a flow (spec 03) and run first; they are
   * shown greyed on the rules screen, which lists what sets a category. */
  var rules = [
    { id: "r1", when: [["cp", "Mercado Aurora"]], cat: "groceries", n: 142, closed: 131 },
    { id: "r2", when: [["iban", "PT50 •••• 4410"], ["sign", "in"]], label: "Northwind Ltd", cat: "salary", n: 24, closed: 23 },
    { id: "r3", when: [["iban", "PT50 •••• 0072"]], label: t("City utilities", "Companhia de luz e água"), cat: "utilities", n: 22, closed: 21 },
    { id: "r4", when: [["desc", "Streaming"]], cat: "subs", n: 24, closed: 23 },
    { id: "r5", when: [["cp", "Rail"]], cat: "public", n: 38, closed: 35 },
    { id: "r6", when: [["cp", t("Phone", "Celular")]], cat: "phone", n: 24, closed: 23 },
    { id: "r7", when: [["cp", t("Gym", "Academia")]], cat: "health", n: 12, closed: 11 },
    { id: "r8", when: [["cp", "Hobby Hub"]], cat: "hobbies", n: 9, closed: 9 },
    { id: "r9", when: [["cp", "Lumo Rides"]], cat: "transport", n: 31, closed: 27 }
  ];
  var flowRules = [
    { when: t("To Wise Jar", "Para o cofrinho da Wise"), does: t("is a saving", "é poupança") }
  ];

  /* ------------------------------------------------------------ the plan
   * Which categories each plan item covers (spec 05, "Categories and plan
   * items"). A category is covered by one item at most. */
  var covers = { groceries: ["groceries"], eating: ["eating"], transport: ["transport"], personal: ["shopping"],
    rent: ["rent"], power: ["utilities"], phone: ["phone"], stream: ["subs"], insurance: ["insurance"] };

  /* -------------------------------------------------- the transactions
   * Each one of the entry mockups gets a counterparty and, maybe, a
   * category: by you (user), by a rule, or suggested with a confidence. */
  var U = function (c) { return { cat: c, src: "user" }; };
  var R = function (c, r) { return { cat: c, src: "rule", rule: r }; };
  var S = function (c, conf, why) { return { cat: c, src: "suggestion", conf: conf, why: why }; };
  var market = t("Supermarket", "Supermercado");
  var plan = [
    // [description, date] → counterparty, assignment
    ["Northwind Ltd", "2026-11-27", "Northwind Ltd", R("salary", "r2")],
    [market, "2026-11-28", "Mercado Aurora", R("groceries", "r1")],
    [t("Pizzeria", "Pizzaria"), "2026-11-29", "Pizzaria Napoli", S("eating", 0.9, "iban")],
    [t("Rent", "Aluguel"), D + "01", t("Landlord", "Proprietário"), U("rent")],
    [t("Bakery", "Padaria"), D + "01", t("Golden Crust bakery", "Padaria Trigo Dourado"), S("groceries", 0.9, "name")],
    [t("Train", "Trem"), D + "02", "Rail", R("public", "r5")],
    [t("City utilities", "Companhia de luz e água"), D + "03", t("City utilities", "Companhia de luz e água"), R("utilities", "r3")],
    [market, D + "03", "Mercado Aurora", R("groceries", "r1")],
    [t("Pharmacy", "Farmácia"), D + "04", t("Moon Pharmacy", "Farmácia Lua"), S("health", 0.5, "mcc")],
    [t("Lunch", "Almoço"), D + "04", null, U("eating")],
    [t("Phone", "Celular"), D + "05", t("Phone", "Celular"), R("phone", "r6")],
    [t("Greengrocer", "Hortifrúti"), D + "05", t("Green Corner", "Hortifrúti Verde"), S("groceries", 0.6, "name1")],
    [t("Haircut", "Corte de cabelo"), D + "06", null, null],
    [t("Dinner with friends", "Jantar com amigos"), D + "06", "Tasca do Rio", U("eating")],
    [t("Bookshop", "Livraria"), D + "07", t("Dot Bookshop", "Livraria Ponto"), null],
    [market, D + "07", "Mercado Aurora", R("groceries", "r1")],
    [t("Transport pass", "Passe de transporte"), D + "08", "Rail", R("public", "r5")],
    [t("Marketplace sale", "Venda de usados"), D + "09", t("Marketplace", "Marketplace"), U("sales")],
    [t("Butcher", "Açougue"), D + "09", t("Prime Cuts", "Açougue Bom Corte"), S("groceries", 0.9, "iban")],
    [t("Lunch", "Almoço"), D + "10", null, U("eating")],
    [t("Bus tickets", "Passagens de ônibus"), D + "10", t("City buses", "Ônibus da cidade"), S("public", 0.9, "iban")],
    [market, D + "11", "Mercado Aurora", R("groceries", "r1")],
    [market, D + "12", "Mercado Aurora", U("home")],
    [t("Birthday gift", "Presente de aniversário"), D + "12", null, U("gifts")],
    [t("Street market", "Feira"), D + "13", null, U("groceries")],
    [t("Restaurant", "Restaurante"), D + "13", "Tasca do Rio", S("eating", 0.9, "name")],
    [t("Taxi", "Táxi"), D + "14", "Lumo Rides", R("transport", "r9")],
    [t("Cosmetics", "Cosméticos"), D + "14", t("Glow Store", "Loja Brilho"), U("shopping")],
    [t("Gym", "Academia"), D + "15", t("Gym", "Academia"), R("health", "r7")],
    [market, D + "15", "Mercado Aurora", R("groceries", "r1")],
    [t("Parking", "Estacionamento"), D + "16", null, U("car")],
    [t("Bakery", "Padaria"), D + "17", t("Golden Crust bakery", "Padaria Trigo Dourado"), S("groceries", 0.9, "name")],
    [t("Lunch", "Almoço"), D + "17", null, U("eating")],
    ["Streaming", D + "18", "Streaming", R("subs", "r4")]
  ];
  E.txs.forEach(function (x) {
    var p = plan.filter(function (p) { return p[0] === x.name && p[1] === x.date && !p.used; })[0];
    if (!p) return;
    p.used = true;
    x.cp = p[2]; x.as = p[3];
  });
  /* More from the bank, for the review queue and the history of a rule */
  var count = 0;
  function X(date, name, cp, amount, more) {
    return Object.assign({ id: "c" + (++count), date: date, name: name, cp: cp, amount: amount, item: null, acc: "card", flow: amount > 0 ? "income" : "expense", history: [], as: null }, more);
  }
  E.txs.push(
    X(D + "05", t("Taxi", "Táxi"), "Lumo Rides", -920, { item: "transport", as: R("transport", "r9") }),
    X(D + "16", t("Food delivery", "Entrega de comida"), "Lumo Rides", -1840, { item: "transport", as: R("transport", "r9"), id: "lumo" }),
    X(D + "08", t("Kiosk", "Quiosque"), t("Corner Kiosk", "Quiosque da Esquina"), -350),
    X(D + "11", t("Kiosk", "Quiosque"), t("Corner Kiosk", "Quiosque da Esquina"), -420),
    X(D + "16", t("Kiosk", "Quiosque"), t("Corner Kiosk", "Quiosque da Esquina"), -280),
    X(D + "02", t("To my other bank", "Para meu outro banco"), t("Me, other bank", "Eu, outro banco"), -50000, { acc: "checking", flow: "transfer", as: { cat: "rent", src: "user", inert: true }, id: "moved" })
  );
  E.txs.forEach(function (x) {
    if (x.cp === t("Dot Bookshop", "Livraria Ponto")) x.id = "bookshop";
    if (x.cp === t("Moon Pharmacy", "Farmácia Lua")) x.id = "pharmacy";
    if (x.cp === t("Green Corner", "Hortifrúti Verde")) x.id = "greengrocer";
    if (x.date === D + "12" && x.cp === "Mercado Aurora") x.id = "market";
    if (x.date === D + "15" && x.cp === "Mercado Aurora") x.id = "market2";
    if (x.date === D + "13" && x.cp === "Tasca do Rio") x.id = "restaurant";
    if (x.flow === "saving") x.id = "saving";
  });

  /* How many earlier transactions a rule on a counterparty would also change
   * (none of them chosen by you): what the history of the user holds. */
  var past = { "Lumo Rides": 27, "Mercado Aurora": 141 };
  past[t("Corner Kiosk", "Quiosque da Esquina")] = 0;
  past[t("Moon Pharmacy", "Farmácia Lua")] = 5;
  past[t("Dot Bookshop", "Livraria Ponto")] = 2;
  past[t("Green Corner", "Hortifrúti Verde")] = 8;
  past["Tasca do Rio"] = 11;

  function cat(id) { return cats.filter(function (c) { return c.id === id; })[0]; }
  function kids(id) { return cats.filter(function (c) { return c.parent === id; }); }
  function markOf(c) { return c.shape || (c.parent && cat(c.parent).shape) || "square"; }
  function coveredBy(id) {
    var c = cat(id), ids = [id].concat(c && c.parent ? [c.parent] : []);
    return Object.keys(covers).filter(function (k) { return covers[k].some(function (x) { return ids.indexOf(x) > -1; }); })[0] || null;
  }
  /* Spec 05: the category that counts. A suggestion counts at 0.85 or more,
   * none counts on a transfer, a saving or an ignored transaction. */
  var THRESHOLD = 0.85;
  function counted(x, never) {
    var a = x.as;
    if (!a || a.inert || x.flow === "transfer" || x.flow === "saving" || x.flow === "ignored") return null;
    if (a.src === "suggestion" && (never || a.conf < THRESHOLD)) return null;
    return a.cat;
  }

  window.rahvoCat = { cats: cats, spare: spare, rules: rules, flowRules: flowRules, covers: covers, past: past,
    cat: cat, kids: kids, markOf: markOf, coveredBy: coveredBy, counted: counted, THRESHOLD: THRESHOLD };
})();
