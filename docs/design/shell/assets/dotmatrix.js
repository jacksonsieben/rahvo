/*
 * Dot-matrix type for direction B ("Piste"), drawn for Rahvo.
 *
 * A 5×7 grid per character. Each lit cell is a geometric shape, not only a
 * dot: square, circle, diamond or triangle. The shapes are what the
 * direction is about: one alphabet, four textures.
 *
 *   rahvoDM.svg(text, { shape: "square" | "circle" | "diamond" | "triangle" | "mix",
 *                       ghost: true,   // draw unlit cells faintly, like a display
 *                       height: "1em" })
 *
 * Output is an inline SVG coloured with currentColor, so it takes the text
 * colour of its parent. It is decoration: callers keep the real text for
 * screen readers (aria-label or a visually hidden span).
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

  var SHAPES = ["square", "circle", "diamond", "triangle"];

  function cell(shape, x, y) {
    var cx = x + 0.5, cy = y + 0.5;
    switch (shape) {
      case "circle":   return '<circle cx="' + cx + '" cy="' + cy + '" r=".42"/>';
      case "diamond":  return '<path d="M' + cx + " " + (cy - .52) + "L" + (cx + .52) + " " + cy + "L" + cx + " " + (cy + .52) + "L" + (cx - .52) + " " + cy + 'Z"/>';
      case "triangle": return '<path d="M' + cx + " " + (cy - .46) + "L" + (cx + .48) + " " + (cy + .4) + "L" + (cx - .48) + " " + (cy + .4) + 'Z"/>';
      default:         return '<rect x="' + (x + .1) + '" y="' + (y + .1) + '" width=".8" height=".8"/>';
    }
  }

  /* Any bitmap (array of "0101" rows) to SVG. Used for glyphs and icons. */
  function bitmap(rows, opts) {
    opts = opts || {};
    var h = rows.length, w = rows[0].length, on = "", off = "";
    for (var y = 0; y < h; y++) for (var x = 0; x < w; x++) {
      var shape = opts.shape === "mix" ? SHAPES[(x + 2 * y) % 4] : (opts.shape || "square");
      if (rows[y][x] === "1") on += cell(shape, x, y);
      else if (opts.ghost) off += cell(shape, x, y);
    }
    var height = opts.height || "1em";
    return '<svg class="dm" viewBox="0 0 ' + w + " " + h + '" style="height:' + height + ";width:calc(" + height + " * " + (w / h).toFixed(4) + ')" fill="currentColor" aria-hidden="true">' +
      (off ? '<g opacity=".13">' + off + "</g>" : "") + on + "</svg>";
  }

  /* A string: glyphs side by side, one empty column between them. */
  function text(str, opts) {
    opts = opts || {};
    var chars = String(str).toUpperCase().split("");
    var rows = ["", "", "", "", "", "", ""];
    var perGlyph = opts.shape === "perglyph";
    var shapes = [];
    chars.forEach(function (c, i) {
      var g = G[c] || G[" "];
      for (var r = 0; r < 7; r++) rows[r] += g[r] + (i < chars.length - 1 ? "0" : "");
      for (var k = 0; k < g[0].length + (i < chars.length - 1 ? 1 : 0); k++) shapes.push(SHAPES[i % 4]);
    });
    if (!perGlyph) return bitmap(rows, opts);
    // One shape per letter: the wordmark.
    var h = 7, w = rows[0].length, on = "";
    for (var y = 0; y < h; y++) for (var x = 0; x < w; x++) if (rows[y][x] === "1") on += cell(shapes[x], x, y);
    var height = opts.height || "1em";
    return '<svg class="dm" viewBox="0 0 ' + w + " 7" + '" style="height:' + height + ";width:calc(" + height + " * " + (w / 7).toFixed(4) + ')" fill="currentColor" aria-hidden="true">' + on + "</svg>";
  }

  /* Icons for B: geometric, 7×7, built from the same cells. */
  var ICONS = {
    month:    ["1111111","0000000","1111100","0000000","1111000","0000000","1100000"],  // the cascade
    txs:      ["1011111","0000000","1011111","0000000","1011111","0000000","1011111"],
    review:   ["0001000","0010100","0100010","1000001","0100010","0010100","0001000"],  // a pair, to decide
    accounts: ["1110111","1110111","1110111","0000000","1110111","1110111","1110111"],
    settings: ["0001000","0001000","0001000","1111111","0001000","0001000","0001000"],
    plus:     ["0001000","0001000","0001000","1111111","0001000","0001000","0001000"],
    chevron:  ["0100000","0010000","0001000","0000100","0001000","0010000","0100000"],
    info:     ["0001000","0000000","0011000","0001000","0001000","0001000","0011100"],
    check:    ["0000000","0000001","0000010","1000100","0101000","0010000","0000000"],
    lock:     ["0011100","0100010","0100010","1111111","1110111","1110111","1111111"]
  };
  var ICON_SHAPE = { month: "square", txs: "square", review: "diamond", accounts: "square", settings: "square",
    plus: "square", chevron: "square", info: "square", check: "square", lock: "square" };

  function icon(name, opts) {
    opts = opts || {};
    if (!ICONS[name]) return "";
    return bitmap(ICONS[name], { shape: opts.shape || ICON_SHAPE[name], height: opts.height || "1em" });
  }

  window.rahvoDM = { svg: text, bitmap: bitmap, icon: icon, hasIcon: function (n) { return !!ICONS[n]; } };
})();
