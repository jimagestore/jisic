// Follows the sync of the selected app live.
import * as api from './api.ts';
import { session } from './session.svelte.ts';
import { type Extra, isBusy } from './syncView.ts';

/** Some tunnels hold a stream back, so without a first message we ask instead. */
const STREAM_PATIENCE_MS = 4_000;
const REOPEN_MS = 5_000;
const ASK_BUSY_MS = 2_000;
const ASK_IDLE_MS = 15_000;
const NO_NEWS_MS = 60_000;

/** Shown until the server tells more. */
const QUEUED: api.SyncProgress = {
  state: 'queued',
  step: null,
  new_events: 0,
  shops_done: 0,
  shops_total: 0,
  backfill_to: null,
  started_at: null,
  error: null,
};

class LiveProgress {
  /** Null until the first message. */
  events = $state.raw<api.SyncProgress | null>(null);
  extra = $state.raw<Extra>({ failure: '', noNewsAt: null, waitUntil: null });

  #code = '';
  /** Version of the numbers when the running sync was first seen. */
  #before: number | null = null;
  #stream: EventSource | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  #extraTimer: ReturnType<typeof setTimeout> | undefined;
  /** The current stream delivers messages. */
  #heard = false;

  /** Call inside an effect; returns its cleanup. */
  follow(code: string) {
    this.#code = code;
    this.#open();
    return () => {
      this.#code = '';
      this.#stream?.close();
      clearTimeout(this.#timer);
      this.#before = null;
      this.#heard = false;
      this.events = null;
      this.#note({});
    };
  }

  #open() {
    const stream = new EventSource(api.progressUrl(this.#code));
    this.#stream = stream;
    this.#heard = false;
    this.#timer = setTimeout(() => this.#ask(), STREAM_PATIENCE_MS);
    stream.onmessage = (message) => {
      if (!this.#heard) clearTimeout(this.#timer);
      this.#heard = true;
      this.#show((JSON.parse(message.data) as api.Progress).events);
    };
    stream.onerror = () => {
      // The browser reconnects by itself, except after an HTTP error.
      if (stream.readyState !== EventSource.CLOSED) return;
      clearTimeout(this.#timer);
      if (this.#heard) this.#timer = setTimeout(() => this.#open(), REOPEN_MS);
      else this.#ask();
    };
  }

  /** Gives up on the stream and asks for the progress again and again. */
  async #ask() {
    this.#stream?.close();
    clearTimeout(this.#timer);
    const code = this.#code;
    try {
      const { events } = await api.getProgress(code);
      if (code !== this.#code) return;
      this.#show(events);
    } catch {
      // The status poll of the session reports a server that is gone.
      if (code !== this.#code) return;
    }
    clearTimeout(this.#timer);
    const wait = this.events && isBusy(this.events) ? ASK_BUSY_MS : ASK_IDLE_MS;
    this.#timer = setTimeout(() => this.#ask(), wait);
  }

  #show(next: api.SyncProgress) {
    const wasBusy = this.events !== null && isBusy(this.events);
    this.events = next;
    if (isBusy(next)) {
      this.#before ??= session.app?.data_version ?? null;
      this.#note({});
    } else if (wasBusy) this.#finish(next);
  }

  async #finish({ state }: api.SyncProgress) {
    const [code, before] = [this.#code, this.#before];
    this.#before = null;
    // New numbers load by themselves when the version in the status changes.
    await session.refresh(true);
    if (code !== this.#code || state !== 'done' || session.metaError) return;
    if (this.events?.state === 'done' && session.app?.data_version === before) {
      this.#note({ noNewsAt: new Date().toISOString() }, NO_NEWS_MS);
    }
  }

  #note(extra: Partial<Extra>, forMs?: number) {
    clearTimeout(this.#extraTimer);
    this.extra = { failure: '', noNewsAt: null, waitUntil: null, ...extra };
    if (forMs) this.#extraTimer = setTimeout(() => this.#note({}), forMs);
  }

  async refresh() {
    const code = this.#code;
    if (!code) return;
    try {
      await api.refreshEvents(code);
    } catch (e) {
      if (code !== this.#code) return;
      if (e instanceof api.ApiError && e.status === 429) {
        const wait = e.retryAfter * 1000;
        this.#note({ waitUntil: new Date(Date.now() + wait).toISOString() }, wait);
      } else this.#note({ failure: api.errorText(e) });
      return;
    }
    if (code !== this.#code || this.#heard) return;
    // A short sync can end before we ask, so note here that it started.
    this.#show({ ...QUEUED, backfill_to: this.events?.backfill_to ?? null });
    this.#ask();
  }
}

export const progress = new LiveProgress();
