# The month: the cascade (issue #5)

Mockups of Rahvo's home screen, from [spec 04](../../spec/04-month.md), in the
approved direction B of the [shell design](../shell/README.md). Design only: no
app code.

Open [`index.html`](index.html) in a browser. It links to every state:

| Page | State |
|---|---|
| `month.html` | A normal month: free now, days to salary, an amount a day; every line opens what is behind it |
| `over.html` | Over budget: free now negative; signal "heavier than usual" |
| `late.html` | Salary late: the period stays open; signal "fixed item missing" |
| `calendar.html` | No main income confirmed: calendar months, a salary suggestion, nothing carried |
| `close.html` | Closing November on payday: carry all, nothing or part (`close.html#carry` opens the choice) |

Phone first (under 720 px a line opens in a bottom sheet); from 1100 px the
screen uses the width, with the selected line's detail in a panel beside the
cascade. The pill at the top right switches the theme and hides the design
notes. The index lists the decisions and the open questions.

Every page is self-contained (CSS, JS and images inlined). The sources are in
`design-src/month/`, on top of the shell's in `design-src/shell/assets/`; after
changing them, rebuild with:

    python3 design-src/month/build.py
