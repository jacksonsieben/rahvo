# Meal card: Edenred (issue #116)

## Resumo

Mockups do [spec 10](../../spec/10-edenred.md): conectar um cartão Edenred
Refeição em 3 passos, a conta com o estado do sync, a tela "Reautenticar
Edenred" e o import manual. Celular e desktop, em inglês e português (Brasil).
Nenhum código do app.

- O vale-refeição fica em **Contas**, num grupo próprio, e "Adicionar" oferece a
  Edenred. Substitui o "Vale-refeição" mantido à mão dos mockups anteriores.
- **Setup em 3 passos** (e-mail e senha, código do e-mail, PIN), com um
  indicador de passo. Cada passo tem os seus erros: login recusado, Edenred em
  manutenção, código errado, sessão expirada, PIN recusado.
- O passo 1 diz o que o Rahvo é (acesso não oficial, como a app da Edenred) e o
  que guarda: **um token de acesso e o PIN, cifrados**. Nem o e-mail nem a senha.
- **Estados do sync:** em dia (linha verde), manutenção (sem cor, nunca alerta:
  janela da noite ou página de manutenção da Edenred), entrar de novo (amarelo),
  falhando há 24 h (vermelho, com o import).
- **Reautenticar** repete os 3 passos; a conta e os movimentos ficam. Outro login
  da Edenred é recusado.
- **Import manual (Plano B):** colar texto ou escolher um ficheiro, ver o que o
  Rahvo leu (novo, já existe, não lido) e só então importar.

## The pages

Open each with `?lang=en` or `?lang=pt`; a wide window shows the desktop layout.

| Page | What |
|---|---|
| [`index.html`](index.html) | Every state below, in both languages, with what is decided and the open questions |
| [`accounts.html`](accounts.html) | Accounts with the meal card in a group of its own |
| [`add.html`](add.html) | Add an account: Edenred is one of the options |
| [`connect.html`](connect.html) | Step 1: e-mail and password, what Rahvo keeps and what it doesn't |
| [`connect-wrong.html`](connect-wrong.html) | Step 1: Edenred refused the login |
| [`connect-down.html`](connect-down.html) | Step 1: Edenred in its maintenance window (502) |
| [`code.html`](code.html) | Step 2: the code Edenred e-mailed, with a masked address and “send a new code” |
| [`code-wrong.html`](code-wrong.html) | Step 2: wrong code |
| [`code-lost.html`](code-lost.html) | Step 2: the setup session expired (10 min or a restart): start again |
| [`pin.html`](pin.html) | Step 3: the app's PIN |
| [`pin-wrong.html`](pin-wrong.html) | Step 3: PIN refused, never retried on its own |
| [`connected.html`](connected.html) | Connected: the Refeição card added, a non-meal card listed as not supported, the first sync |
| [`account.html`](account.html) | The account, up to date: balance, top-up, purchases with MCC, the balance after each movement |
| [`maintenance.html`](maintenance.html) | Nightly maintenance: no colour, no alert, next sync at 07:15 |
| [`maintenance-long.html`](maintenance-long.html) | Edenred's maintenance page for hours: Rahvo keeps trying |
| [`failed.html`](failed.html) | Failing for 24 h: red, Try now, Import a file |
| [`reauth-needed.html`](reauth-needed.html) | Edenred asks to sign in again (a code challenge on the PIN sign-in) |
| [`reauth.html`](reauth.html) | Re-authenticate Edenred, step 1 |
| [`reauth-code.html`](reauth-code.html) | Re-authenticate Edenred, step 2 |
| [`reauth-other.html`](reauth-other.html) | Re-authenticate with another Edenred login: refused |
| [`import.html`](import.html) | Manual import: paste or choose a file |
| [`import-preview.html`](import-preview.html) | Manual import: what Rahvo read, before saving |

## The data

Invented: the person, the card, the merchants (no real town or postcode) and
every amount.

- Card `Refeição •••• 4821`. Top-up €176.00 on 27 Nov, on a balance of €21.35:
  €197.35.
- Eight purchases from 28 Nov to 17 Dec, €110.30 in all: €87.05 left on 18 Dec,
  the date of the approved December.
- Each movement carries the balance after it, as Edenred gives it; they link up
  from €197.35 to €87.05.
- The import pastes 7 lines: 2 already in Rahvo, 4 new (20–26 Oct, ending at
  the balance before the synced history starts), and 1 page footer it can't read.

## Decided here

- The meal card lives in Accounts, in a group of its own; Edenred is one more
  thing "Add" offers.
- The three steps run in one sitting, with a stepper. The setup session lives
  in the server's memory for 10 minutes; past that, "start again".
- Step 1 says what Rahvo signs in as before anything is typed, and what it keeps.
- Maintenance is shown without colour and never alerts; only 24 h of failed
  scheduled syncs turn red, and that state offers the import.
- Re-authentication keeps the account, movements and rules. The e-mail isn't
  prefilled because it isn't kept (open decision 3).
- The account shows the balance after each movement, under its amount: it is
  what the chain check of spec 10 uses.
- The top-up is income from the employer, never a transfer; purchases are
  expenses, with the category from their MCC.
- The import shows a preview and saves nothing before "Import". Imported rows are
  manual transactions; "already there" means the same date, amount and balance
  after.

## Open decisions of spec 10

The nine are in [spec 10, Open](../../spec/10-edenred.md#open). The ones that
change a screen here:

1. **The meal card in the cascade.** The mockups show it as income and expenses,
   with "Free now includes €87.05 on the meal card". A pocket of its own would
   move that line out of Free now.
3. **Keep the e-mail.** Not kept, so re-authentication asks for it.
4. **When it counts as failing.** The maintenance page doesn't count, so
   `maintenance-long.html` is never red.
5. **The import's format.** Paste first, file second.
7. **Cards that are not Refeição.** `connected.html` lists them as not
   supported.

## Open questions about the design

- **The balance under each amount.** Useful to see, or noise?
- **Where the card counts in the month** (decision 1).
- **Paste or file first?** Paste, because no Edenred export is known yet.

## Rebuilding

The pages here are generated: the sources are in `design-src/edenred/`.

```sh
python3 design-src/edenred/build.py
```

It inlines every stylesheet and script, so each page opens on its own, and lists
the 22 pages it wrote. Edit the sources, then run it and commit both.
