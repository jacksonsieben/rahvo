# Design: identity, navigation and sign-in

Static HTML mockups for issue #3. They contain no app code.

**Approved direction: B · Piste** (the "nothing" look). The implementation
(issue #4) follows it. Direction A · Vuo was discarded; it is kept for
reference only, under "Discarded" at the end of `index.html`.

Open `index.html` in a browser, on a phone or a desktop. No server is
needed. It shows direction B and links every screen.

Every page here is self-contained: its CSS, JavaScript and images are inlined,
so it works with no other file. That lets hosts that serve each page in a
sandbox with a strict Content-Security-Policy (no separate `.css` or `.js`)
show it. These pages are generated, so don't edit them. The sources are in
`design-src/shell/` at the repository root (kept outside `docs/design/`, so
hosts that show every HTML file there only see these pages). After changing one, rebuild and commit both:

```
python3 design-src/shell/build.py
```

## Approved: direction B · Piste

- **Figures and titles:** a matrix whose cells are squares, circles, diamonds
  and triangles (`assets/dotmatrix.js`).
- **Colour:** black on light grey, or on true black in the dark theme, plus
  five signal colours, each tied to one shape: ● green, ■ blue, ▲ orange,
  ◗ yellow, ◆ red.
- **Shape:** nine cell shapes, used in titles, charts, icons, dividers, chips
  and empty states.

The logo is chosen: the symbol of option 3 (the waves of the current mark,
redrawn in dots, on a dark tile) with the current logo's RAHVO in the
dot matrix. The Foundations page shows it as app icon, header and favicon, in light and dark;
the other options are kept there under "Discarded options".

`charts.html` shows how each kind of chart would look
in the matrix: headline number, cascade, bars, budgets, proportion (100% bar, 100 dots,
solid arcs),
balance line, month against month, calendar heatmap, six months, fixed costs
and sparklines. Ideas with made-up data, not screens.

On any screen, the pill at the top right goes back to the index, switches
the theme (system, light, dark) and hides the design notes. The purple
boxes on each screen explain its decisions.

## What is decided here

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

## Discarded: direction A · Vuo

Serif and spine: cool greys, numbered ruled sections, an oxblood brand, a
marigold bar over the hero figure and a dark spine for the navigation. It
shared B's screens, navigation and flows. Its pages still open with `?d=a`
(for example `foundations.html?d=a`); the pill on them leads back to B.

## Files

```
shell/                   generated, self-contained pages (what gets published)
  index.html             direction B, links, and discarded direction A
  foundations.html       colour, type, numbers, spacing, components, icons, logo
  charts.html            chart ideas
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
  assets/a-vuo.css       discarded direction A tokens (only with ?d=a)
  assets/b-piste.css     direction B tokens and overrides (<html data-dir="b">)
  assets/dotmatrix.js    direction B matrix type and icons
  assets/mockup.js       mockup scaffolding (navigation, switches); not app code
  previews/              the phone screenshots on the index page
```
