import type { Api, MonthView } from '../api/client';

/**
 * The month on screen. It lives above the screen because the top bar shows its
 * name and moves to the months around it.
 */
export class MonthData {
  view = $state<MonthView | null>(null);
  loading = $state(false);
  error = $state<unknown>(null);

  /** The start of the period asked for; null is the open one. */
  #period: string | null = null;
  /** Only the newest answer counts. */
  #asked = 0;

  async load(api: Api, today: string, period: string | null = this.#period): Promise<void> {
    const asked = ++this.#asked;
    this.#period = period;
    this.loading = true;
    try {
      const view = await api.month(today, period);
      if (asked !== this.#asked) return;
      this.view = view;
      this.error = null;
    } catch (error) {
      if (asked === this.#asked) this.error = error;
    } finally {
      if (asked === this.#asked) this.loading = false;
    }
  }

  /** Forgets everything: someone else may sign in. */
  clear(): void {
    this.#asked++;
    this.#period = null;
    this.view = null;
    this.loading = false;
    this.error = null;
  }
}
