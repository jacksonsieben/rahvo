/* What an address says after its path. */

export function param(search: string, name: string): string | null {
  return new URLSearchParams(search).get(name);
}

/** The query of a card's address, with one of its statements or the one to look at. */
export function cardQuery(id: string, statement: string | null = null): string {
  return `?${new URLSearchParams({ id, ...(statement && { statement }) })}`;
}
