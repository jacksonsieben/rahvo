/*
 * Dot-matrix type for direction B ("Piste"), drawn for Rahvo.
 *
 * A 5×7 grid per character. Each lit cell is a geometric shape, not only a
 * dot: square, circle, diamond, triangle, bar, upright bar, half-moon,
 * quarter-circle or ring. One alphabet, many textures.
 *
 *   rahvoDM.svg(text, { shape: "square" | "circle" | … | "mix" | "perglyph",
 *                       ghost: true,     // draw unlit cells faintly, like a display
 *                       tint: true,      // colour each cell by its shape (B palette)
 *                       height: "1em" })
 *
 * Output is an inline SVG coloured with currentColor (or the shape colours
 * with tint), so it takes the colour of its parent. It is decoration:
 * callers keep the real text for screen readers.
 */
(function () {
  "use strict";

  var G = {
    "0": ["01110","10001","10011","10101","11001","10001","01110"],
    "1": ["00100","01100","00100","00100","00100","00100","01110"],
    "2": ["01110","10001","00001","00010","00100","01000","11111"],
    "3": ["11111","00010","00100","00010","00001","10001","01110"],
    "4": ["00010","00110","01010","10010","11111","00010","00010"],
    "5": ["11111","10000","11110","00001","00001","10001","01110"],
    "6": ["00110","01000","10000","11110","10001","10001","01110"],
    "7": ["11111","00001","00010","00100","01000","01000","01000"],
    "8": ["01110","10001","10001","01110","10001","10001","01110"],
    "9": ["01110","10001","10001","01111","00001","00010","01100"],
    "A": ["01110","10001","10001","11111","10001","10001","10001"],
    "B": ["11110","10001","10001","11110","10001","10001","11110"],
    "C": ["01110","10001","10000","10000","10000","10001","01110"],
    "D": ["11100","10010","10001","10001","10001","10010","11100"],
    "E": ["11111","10000","10000","11110","10000","10000","11111"],
    "F": ["11111","10000","10000","11110","10000","10000","10000"],
    "G": ["01110","10001","10000","10111","10001","10001","01111"],
    "H": ["10001","10001","10001","11111","10001","10001","10001"],
    "I": ["111","010","010","010","010","010","111"],
    "J": ["00111","00010","00010","00010","00010","10010","01100"],
    "K": ["10001","10010","10100","11000","10100","10010","10001"],
    "L": ["10000","10000","10000","10000","10000","10000","11111"],
    "M": ["10001","11011","10101","10101","10001","10001","10001"],
    "N": ["10001","10001","11001","10101","10011","10001","10001"],
    "O": ["01110","10001","10001","10001","10001","10001","01110"],
    "P": ["11110","10001","10001","11110","10000","10000","10000"],
    "Q": ["01110","10001","10001","10001","10101","10010","01101"],
    "R": ["11110","10001","10001","11110","10100","10010","10001"],
    "S": ["01111","10000","10000","01110","00001","00001","11110"],
    "T": ["11111","00100","00100","00100","00100","00100","00100"],
    "U": ["10001","10001","10001","10001","10001","10001","01110"],
    "V": ["10001","10001","10001","10001","10001","01010","00100"],
    "W": ["10001","10001","10001","10101","10101","10101","01010"],
    "X": ["10001","10001","01010","00100","01010","10001","10001"],
    "Y": ["10001","10001","10001","01010","00100","00100","00100"],
    "Z": ["11111","00001","00010","00100","01000","10000","11111"],
    "€": ["00111","01000","11110","01000","11110","01000","00111"],
    "−": ["0000","0000","0000","1111","0000","0000","0000"],
    "-": ["000","000","000","111","000","000","000"],
    "—": ["00000","00000","00000","11111","00000","00000","00000"],
    "+": ["00000","00100","00100","11111","00100","00100","00000"],
    ".": ["0","0","0","0","0","0","1"],
    ",": ["0","0","0","0","0","1","1"],
    ":": ["0","0","1","0","1","0","0"],
    "·": ["0","0","0","1","0","0","0"],
    "/": ["00001","00010","00010","00100","01000","01000","10000"],
    " ": ["000","000","000","000","000","000","000"]
  };

  var SHAPES = ["square", "circle", "diamond", "triangle", "half", "bar", "quarter", "ring", "vbar"];
  var CORE = ["square", "circle", "diamond", "triangle"];

  /* Each shape has a colour in B: the palette is in b-piste.css. */
  var TINT = {
    square: "var(--c-blue)", circle: "var(--c-green)", diamond: "var(--c-red)", triangle: "var(--c-orange)",
    half: "var(--c-yellow)", bar: "var(--ink)", vbar: "var(--c-blue)", quarter: "var(--c-orange)", ring: "var(--c-green)"
  };

  function n(v) { return Math.round(v * 1000) / 1000; }

  function cell(shape, x, y, fill) {
    var cx = x + 0.5, cy = y + 0.5, f = fill ? ' fill="' + fill + '"' : "";
    switch (shape) {
      case "circle":   return '<circle cx="' + cx + '" cy="' + cy + '" r=".42"' + f + "/>";
      case "diamond":  return '<path d="M' + cx + " " + n(cy - .52) + "L" + n(cx + .52) + " " + cy + "L" + cx + " " + n(cy + .52) + "L" + n(cx - .52) + " " + cy + 'Z"' + f + "/>";
      case "triangle": return '<path d="M' + cx + " " + n(cy - .46) + "L" + n(cx + .48) + " " + n(cy + .4) + "L" + n(cx - .48) + " " + n(cy + .4) + 'Z"' + f + "/>";
      case "half":     return '<path d="M' + n(x + .06) + " " + n(y + .74) + "A.44 .44 0 0 1 " + n(x + .94) + " " + n(y + .74) + 'Z"' + f + "/>";
      case "bar":      return '<rect x="' + n(x + .02) + '" y="' + n(y + .32) + '" width=".96" height=".36"' + f + "/>";
      case "vbar":     return '<rect x="' + n(x + .32) + '" y="' + n(y + .02) + '" width=".36" height=".96"' + f + "/>";
      case "quarter":  return '<path d="M' + n(x + .1) + " " + n(y + .9) + "V" + n(y + .1) + "A.8 .8 0 0 1 " + n(x + .9) + " " + n(y + .9) + 'Z"' + f + "/>";
      case "ring":     return '<path fill-rule="evenodd" d="M' + n(cx - .42) + " " + cy + "a.42 .42 0 1 0 .84 0a.42 .42 0 1 0-.84 0M" + n(cx - .2) + " " + cy + "a.2 .2 0 1 0 .4 0a.2 .2 0 1 0-.4 0" + '"' + f + "/>";
      default:         return '<rect x="' + n(x + .1) + '" y="' + n(y + .1) + '" width=".8" height=".8"' + f + "/>";
    }
  }

  function shapeAt(opts, x, y) {
    if (opts.shape === "mix") return SHAPES[(x + 2 * y) % SHAPES.length];
    if (opts.shape === "core") return CORE[(x + 2 * y) % 4];
    if (typeof opts.shape === "function") return opts.shape(x, y);
    return opts.shape || "square";
  }

  function wrap(w, h, body, opts, off) {
    var height = opts.height || "1em";
    return '<svg class="dm" viewBox="0 0 ' + w + " " + h + '" style="height:' + height + ";width:calc(" + height + " * " + (w / h).toFixed(4) + ')" fill="currentColor" aria-hidden="true">' +
      (off ? '<g opacity="' + (opts.ghostOpacity || ".13") + '" fill="currentColor">' + off + "</g>" : "") + body + "</svg>";
  }

  /* Any bitmap (array of rows) to SVG. Used for glyphs, icons and art.
     Rows are "0"/"1" strings; art can also use letters for a shape per cell:
     s square, c circle, d diamond, t triangle, h half-moon, b bar, v upright
     bar, q quarter, r ring. */
  var LETTER = { s: "square", c: "circle", d: "diamond", t: "triangle", h: "half", b: "bar", v: "vbar", q: "quarter", r: "ring" };
  function bitmap(rows, opts) {
    opts = opts || {};
    var h = rows.length, w = rows[0].length, on = "", off = "";
    for (var y = 0; y < h; y++) for (var x = 0; x < w; x++) {
      var ch = rows[y][x], shape = LETTER[ch] || shapeAt(opts, x, y);
      if (ch !== "0" && ch !== ".") on += cell(shape, x, y, opts.tint ? TINT[shape] : null);
      else if (opts.ghost) off += cell(opts.ghostShape || shapeAt(opts, x, y), x, y);
    }
    return wrap(w, h, on, opts, off);
  }

  /* A string: glyphs side by side, one empty column between them. */
  function text(str, opts) {
    opts = opts || {};
    var chars = String(str).toUpperCase().split("");
    var rows = ["", "", "", "", "", "", ""];
    var perGlyph = opts.shape === "perglyph";
    var glyphShapes = opts.glyphShapes || CORE;
    var shapes = [];
    chars.forEach(function (c, i) {
      var g = G[c] || G[" "];
      for (var r = 0; r < 7; r++) rows[r] += g[r] + (i < chars.length - 1 ? "0" : "");
      for (var k = 0; k < g[0].length + (i < chars.length - 1 ? 1 : 0); k++) shapes.push(glyphShapes[i % glyphShapes.length]);
    });
    if (!perGlyph) return bitmap(rows, opts);
    // One shape per letter: the wordmark.
    var w = rows[0].length, on = "", off = "";
    for (var y = 0; y < 7; y++) for (var x = 0; x < w; x++) {
      if (rows[y][x] === "1") on += cell(shapes[x], x, y, opts.tint ? TINT[shapes[x]] : null);
      else if (opts.ghost) off += cell(shapes[x], x, y);
    }
    return wrap(w, 7, on, opts, off);
  }

  /* Icons for B: geometric, 7×7, built from the same cells. */
  var ICONS = {
    month:    ["bbbbbbb","0000000","bbbbb00","0000000","bbb0000","0000000","h000000"],  // the cascade, ending in what is free
    txs:      ["c0bbbbb","0000000","c0bbbbb","0000000","c0bbbbb","0000000","c0bbbbb"],
    review:   ["0001000","0010100","0100010","1000001","0100010","0010100","0001000"],  // a pair, to decide
    accounts: ["sss0ccc","sss0ccc","sss0ccc","0000000","ttt0ddd","ttt0ddd","ttt0ddd"],
    settings: ["0v00000","0v00000","0vbbbbb","0v00000","00000v0","bbbbbv0","00000v0"],  // two sliders
    plus:     ["0001000","0001000","0001000","1111111","0001000","0001000","0001000"],
    chevron:  ["0100000","0010000","0001000","0000100","0001000","0010000","0100000"],
    info:     ["0001000","0000000","0011000","0001000","0001000","0001000","0011100"],
    check:    ["0000000","0000001","0000010","1000100","0101000","0010000","0000000"],
    lock:     ["0011100","0100010","0100010","1111111","1110111","1110111","1111111"]
  };
  var ICON_SHAPE = { month: "square", txs: "square", review: "diamond", accounts: "square", settings: "square",
    plus: "bar", chevron: "square", info: "square", check: "square", lock: "square" };

  function icon(name, opts) {
    opts = opts || {};
    if (!ICONS[name]) return "";
    return bitmap(ICONS[name], { shape: opts.shape || ICON_SHAPE[name], height: opts.height || "1em", tint: opts.tint });
  }

  window.rahvoDM = { svg: text, bitmap: bitmap, icon: icon, cell: cell, shapes: SHAPES, tint: TINT,
    hasIcon: function (k) { return !!ICONS[k]; } };
})();
