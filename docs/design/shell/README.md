# Design: identity, navigation and sign-in

Static HTML mockups for issue #3. They contain no app code. The
implementation (issue #4) follows whichever direction is approved here.

Open `index.html` in a browser, on a phone or a desktop. There is no build
step and no server. It compares the two visual directions and links every
screen.

## Two directions

| | A · Vuo | B · Piste |
|---|---|---|
| Idea | Calm, numbers first | A display made of shapes |
| Figures | System typeface, tabular numerals | 5×7 dot-matrix whose cells are squares, circles, diamonds and triangles (`assets/dotmatrix.js`) |
| Colour | Deep teal, green in, red for bad figures | Monochrome, cobalt accent, orange for bad figures |
| Shape | Rounded, soft cards | Square, hairlines, a lattice of shapes behind empty states |
| Dark | Deep green-black | True black |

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
index.html          comparison and links
foundations.html    colour, type, numbers, spacing, components, icons (?d=a or ?d=b)
server.html         app only: where is your Rahvo
setup.html          first run: create the first account
login.html          sign in
month.html          the Month before any bank
transactions.html   empty
review.html         empty
accounts.html       empty, with the "Choose your bank" sheet
settings.html       profile, theme, format, security, this server, sign out
assets/base.css     shared structure, components and app shell
assets/a-vuo.css    direction A tokens
assets/b-piste.css  direction B tokens and component overrides
assets/dotmatrix.js direction B matrix type and icons
assets/mockup.js    mockup scaffolding (navigation, switches); not app code
```
