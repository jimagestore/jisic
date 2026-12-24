// Loads report numbers: cached, shared between charts, and canceled when the
// viewer picks something else before the answer arrives.
import { errorText, isAbort } from './api.ts';

const CACHE_SIZE = 20;
const cache = new Map<string, unknown>();

interface Pending {
  promise: Promise<unknown>;
  abort: AbortController;
  users: number;
}
const pending = new Map<string, Pending>();

export function clearCache() {
  cache.clear();
}

function remember(key: string, value: unknown) {
  cache.delete(key);
  cache.set(key, value);
  while (cache.size > CACHE_SIZE) cache.delete(cache.keys().next().value!);
}

/** Joins a request for the same key that is still running. */
function request<T>(key: string, fetcher: (signal: AbortSignal) => Promise<T>) {
  let entry = pending.get(key);
  if (!entry) {
    const abort = new AbortController();
    const promise = fetcher(abort.signal)
      .then((value) => {
        remember(key, value);
        return value;
      })
      .finally(() => {
        if (pending.get(key)?.abort === abort) pending.delete(key);
      });
    entry = { promise, abort, users: 0 };
    pending.set(key, entry);
  }
  const used = entry;
  used.users += 1;
  return {
    promise: used.promise as Promise<T>,
    release: () => {
      used.users -= 1;
      if (used.users === 0 && pending.get(key) === used) {
        pending.delete(key);
        used.abort.abort();
      }
    },
  };
}

/** `quiet`: the viewer did not ask for this request. */
type Fetcher<T> = (signal: AbortSignal, quiet: boolean) => Promise<T>;

export class Loader<T> {
  /** The last good answer. */
  data = $state.raw<T | null>(null);
  error = $state('');
  loading = $state(false);
  /** What `data` belongs to, without the data version. */
  #shown = '';
  #retry = $state(0);

  /** Blocks replace the numbers while another selection loads. */
  waiting = $derived(this.loading || (!this.data && !this.error));

  retry() {
    this.#retry += 1;
  }

  /**
   * Call inside an effect; returns its cleanup. `selection` is what the viewer
   * picked. A new `version` of the same data loads quietly. Nothing here
   * may read the reactive fields above, or a failed request would start over.
   */
  load(selection: string, version: number | string, fetcher: Fetcher<T>) {
    void this.#retry;
    const key = `${selection}|${version}`;
    const hit = cache.get(key) as T | undefined;
    if (hit) {
      remember(key, hit);
      this.#show(selection, hit);
      return;
    }
    const quiet = this.#shown === selection;
    this.loading = !quiet;
    this.error = '';
    let current = true;
    const { promise, release } = request(key, (signal) => fetcher(signal, quiet));
    promise.then(
      (value) => current && this.#show(selection, value),
      (e) => {
        if (!current || isAbort(e)) return;
        this.loading = false;
        this.error = errorText(e);
      },
    );
    return () => {
      current = false;
      release();
    };
  }

  #show(selection: string, value: T) {
    this.#shown = selection;
    this.data = value;
    this.error = '';
    this.loading = false;
  }
}
