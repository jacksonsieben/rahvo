import type { Api, Connection } from './api/client';

/**
 * The bank connections. They live above the screens: the month and the
 * accounts both say when an access is about to end, and the apps notify it.
 */
export class Connections {
  list = $state.raw<Connection[]>([]);

  /** An answer older than the one shown doesn't count. */
  #asked = 0;
  #shown = 0;

  /** The ones to ask a renewal for. */
  get warnings(): Connection[] {
    return this.list.filter((connection) => connection.warning);
  }

  /** Keeps what it had when the server doesn't answer: the next load brings it. */
  async load(api: Api): Promise<void> {
    const asked = ++this.#asked;
    try {
      const list = await api.connections();
      if (asked < this.#shown) return;
      this.#shown = asked;
      this.list = list;
    } catch {
      // The screens work without them, and say themselves what failed.
    }
  }

  /** Forgets everything: someone else may sign in. */
  clear(): void {
    this.#shown = ++this.#asked + 1;
    this.list = [];
  }
}
