# Design: identity, navigation and sign-in

Static HTML mockups for issue #3. They contain no app code. The
implementation (issue #4) follows whichever direction is approved here.

Open `index.html` in a browser, on a phone or a desktop. No server is
needed. It compares the two visual directions and links every screen.

Every page here is self-contained: its CSS, JavaScript and images are inlined,
so it works with no other file. That lets hosts that serve each page in a
sandbox with a strict Content-Security-Policy (no separate `.css` or `.js`)
show it. These pages are generated, so don't edit them. The sources are in
`design-src/shell/` at the repository root (kept outside `docs/design/`, so
hosts that show every HTML file there only see these pages). After changing one, rebuild and commit both:

```
python3 design-src/shell/build.py
```

## Two directions

| | A · Vuo | B · Piste |
|---|---|---|
| Idea | Serif and spine: cool greys, numbered ruled sections | A display made of shapes, in colour |
| Figures | Serif with tabular numerals, a marigold bar over the hero | Matrix whose cells are squares, circles, diamonds and triangles (`assets/dotmatrix.js`) |
| Colour | Oxblood brand, marigold accent, dark spine for the navigation | Ink plus five signal colours, each tied to one shape |
| Shape | Rules, not cards; square corners | Nine cell shapes in titles, charts, icons, dividers, chips and empty states |
| Dark | Deep blue-black | True black |

The logo is chosen: the symbol of option 3 (the waves of the current mark,
redrawn in dots, on a dark tile) with the wordmark of the current logo. Each
Foundations page shows it as app icon, header and favicon, in light and dark;
the other options are kept there under "Discarded options".

`charts.html` shows, for direction B only, how each kind of chart would look
in the matrix: headline number, cascade, bars, budgets, proportion (100% bar, 100 dots,
solid arcs),
balance line, month against month, calendar heatmap, six months, fixed costs
and sparklines. Ideas with made-up data, not screens.

Both directions share the same screens, navigation and flows: only the look
differs. On any screen, the pill at the top right switches direction (A/B),
switches theme (system, light, dark) and hides the design notes. The purple
boxes on each screen explain its decisions.

## What is decided here, whichever direction wins

- **Five places:** Month (home), Transactions, Review, Accounts, Settings.
- **Phone (under 720 px):** a bottom bar with four places, and Settings as the
  gear in the top bar. **Tablet:** a navigation rail. **Desktop (web and
  Tauri):** a sidebar with labels and the signed-in user.
- **First run, web:** *Create the first account*, with a one-time setup code
  from the server log, then the Month with no bank yet.
- **First run, Android or desktop app:** *Server address* (checks
  `GET /health`), then *Create the first account* or *Sign in*.
- **Sign in:** email and password. One error message for any wrong pair. No
  email reset: the admin resets passwords.
- **Number rules:** tabular figures; a real minus sign; money out in plain
  ink, money in with "+"; red only for a figure that is bad for you. A value
  that does not exist yet is a dash, never 0.00.
- **Empty states**, before any bank is connected, for every place.

Open questions are listed at the end of `index.html`.

## Files

```
shell/                   generated, self-contained pages (what gets published)
  index.html             comparison and links
  foundations.html       colour, type, numbers, spacing, components, icons (?d=a or ?d=b)
  charts.html            chart ideas, direction B only
  server.html            app only: where is your Rahvo
  setup.html             first run: create the first account
  login.html             sign in
  month.html             the Month before any bank
  transactions.html      empty
  review.html            empty
  accounts.html          empty, with the "Choose your bank" sheet
  settings.html          profile, theme, format, security, this server, sign out
../../design-src/shell/  sources (at the repository root): the same pages, linking the files below
  build.py               inlines everything into docs/design/shell/
  assets/base.css        shared structure, components and app shell
  assets/a-vuo.css       direction A tokens (applies unless <html data-dir="b">)
  assets/b-piste.css     direction B tokens and overrides (<html data-dir="b">)
  assets/dotmatrix.js    direction B matrix type and icons
  assets/mockup.js       mockup scaffolding (navigation, switches); not app code
  previews/              the two phone screenshots on the index page
```
