/** Long enough not to ask at every key. */
const PAUSE_MS = 250;

/**
 * Asks the API what a change would do, each time it is another one and typing
 * pauses. Call it while a component is made. `change` is null while there is
 * nothing to try.
 */
export function previewOf<C, R>(change: () => C | null, ask: (change: C) => Promise<R>) {
  const asked = $derived(JSON.stringify(change()));
  let answer = $state.raw<R | null>(null);
  let failed = $state(false);

  $effect(() => {
    const key = asked;
    if (key === 'null') {
      answer = null;
      failed = false;
      return;
    }
    let current = true;
    const timer = setTimeout(async () => {
      try {
        const found = await ask(JSON.parse(key));
        if (!current) return;
        answer = found;
        failed = false;
      } catch {
        if (current) {
          answer = null;
          failed = true;
        }
      }
    }, PAUSE_MS);
    return () => {
      current = false;
      clearTimeout(timer);
    };
  });

  return {
    /** There is something to try. */
    get asked() {
      return asked !== 'null';
    },
    /** The last answer, also while the next one is worked out. */
    get answer() {
      return answer;
    },
    get failed() {
      return failed;
    },
  };
}
