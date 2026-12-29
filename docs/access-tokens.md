# Access tokens

A personal access token lets a script or an AI assistant **read** your Rahvo
data through the API: your accounts, transactions, rules, transfers, the month
with its cascade and carry-over, and why each transaction was classified as it
was. Use one when someone helps you with your budget, or to plug Rahvo into an
MCP server. No token can change anything.

- **Make one** in Settings → Security → Access tokens. Give it a name (who or
  what uses it) and a validity: 30 days by default, 90 at most.
- **Copy it then.** Rahvo shows the token once and keeps only its SHA-256 hash.
  If you lose a token, revoke it and make another.
- **It only reads.** Rahvo answers `GET` and `HEAD` requests made with the
  token. It refuses any other request with `403` and the code `read_only_token`.
  A token cannot make or revoke tokens, sign out, or change your email.
- **Revoke it** in the same sheet when you no longer need it. A revoked or
  expired token gets `401` on every request.
- **Every use is recorded**: when, the method and the path (never the query
  string). Settings shows each token's last use, refused ones included.

The token is a secret that reads your finances. Keep it out of chats, tickets
and repositories, and give it the shortest validity that works.

## With curl

Send the token in the `Authorization` header. The examples use the shell
variables `RAHVO` (your server, such as `https://rahvo.app`) and `TOKEN` (the
token, which starts with `rahvo_pat_`):

```sh
export RAHVO=https://<domain>
export TOKEN='<token>'

# Who the token belongs to
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/me"

# The month: the cascade, the carry-over and what is left
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/month"

# The accounts, and December's transactions
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/accounts"
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/transactions?from=2026-12-01&to=2026-12-31"

# Why a transaction has its category, its rule and its transfer
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/transactions/<id>/category-rules"
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/transactions/<id>/rule"
curl -H "Authorization: Bearer $TOKEN" "$RAHVO/api/transactions/<id>/transfer"

# Any write is refused: 403 {"error":{"code":"read_only_token",…}}
curl -X POST -H "Authorization: Bearer $TOKEN" "$RAHVO/api/accounts"
```

The token works only in that header, never as a cookie.

### What it reads

| Route | What |
|---|---|
| `GET /api/me` | Who you are |
| `GET /api/month` (`?today=`, `?period=`) | The month with its cascade and carry-over |
| `GET /api/accounts`, `GET /api/cards`, `GET /api/instalments` | Accounts, cards and their instalments |
| `GET /api/transactions` (`?from=`, `?to=`, `?category=`) | Transactions |
| `GET /api/transactions/{id}/history` | A transaction's history |
| `GET /api/transactions/{id}/category-rules`, `/rule`, `/transfer` | Why it was classified as it was |
| `GET /api/rules`, `GET /api/category-rules`, `GET /api/categories` | Your rules and categories |
| `GET /api/plan-items`, `GET /api/plan-items/history`, `GET /api/review`, `GET /api/transfers/rejected` | The plan, the months from before it, what awaits review, rejected transfers |
| `GET /api/analytics/spending`, `/trends`, `/projection` | Analytics |
| `GET /api/investments/{account}` | An investment account |

Each route answers only with your own data: another person's id gets `404`.

## In a read-only MCP server

An MCP server lets an AI assistant call these routes as tools. The one below is
a small sketch in Python with the [MCP SDK](https://github.com/modelcontextprotocol/python-sdk)
(`pip install mcp`). It only ever sends `GET`, and the token would refuse
anything else anyway.

```python
# rahvo_mcp.py: Rahvo, read-only, as MCP tools.
import json
import os
import urllib.error
import urllib.parse
import urllib.request

from mcp.server.fastmcp import FastMCP

RAHVO = os.environ["RAHVO"].rstrip("/")  # e.g. https://rahvo.app
TOKEN = os.environ["RAHVO_TOKEN"]        # rahvo_pat_…; never logged

mcp = FastMCP("rahvo")


def get(path: str, **query: str | None) -> dict | list:
    params = {k: v for k, v in query.items() if v}
    url = f"{RAHVO}{path}" + (f"?{urllib.parse.urlencode(params)}" if params else "")
    request = urllib.request.Request(url, headers={"Authorization": f"Bearer {TOKEN}"})
    with urllib.request.urlopen(request, timeout=30) as answer:
        return json.load(answer)


@mcp.tool()
def month(today: str | None = None) -> dict:
    """The month: income, the cascade of plan items, carry-over and what is left. today: YYYY-MM-DD."""
    return get("/api/month", today=today)


@mcp.tool()
def accounts() -> list:
    """The accounts with their balances."""
    return get("/api/accounts")


@mcp.tool()
def transactions(start: str | None = None, end: str | None = None) -> list:
    """Transactions booked from start to end (YYYY-MM-DD, both included)."""
    return get("/api/transactions", **{"from": start, "to": end})


@mcp.tool()
def why(transaction_id: str) -> dict:
    """Why a transaction has its category, its rule and its transfer."""
    path = f"/api/transactions/{urllib.parse.quote(transaction_id)}"
    answer = {}
    for part in ("category-rules", "rule", "transfer"):
        try:
            answer[part] = get(f"{path}/{part}")
        except urllib.error.HTTPError as error:
            answer[part] = {"status": error.code}
    return answer


if __name__ == "__main__":
    mcp.run()  # stdio
```

Run it from your MCP client with the two variables set, for example in its
configuration:

```json
{
  "mcpServers": {
    "rahvo": {
      "command": "python",
      "args": ["rahvo_mcp.py"],
      "env": { "RAHVO": "https://<domain>", "RAHVO_TOKEN": "<token>" }
    }
  }
}
```

Add a tool for any other route in the table above the same way.
