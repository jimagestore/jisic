// Follows the event sync and the review crawl of the selected app live.
import * as api from './api.ts';
import { session } from './session.svelte.ts';
import { type Extra, isBusy } from './syncView.ts';

/** Some tunnels hold a stream back, so without a first message we ask instead. */
const STREAM_PATIENCE_MS = 4_000;
const REOPEN_MS = 5_000;
const ASK_BUSY_MS = 2_000;
const ASK_IDLE_MS = 15_000;
const NO_NEWS_MS = 60_000;

const SOURCES: api.Source[] = ['events', 'reviews'];
const busyIn = (p: api.Progress | null, source: api.Source) => p !== null && isBusy(p[source]);

/** What this browser knows about one source. */
class Notes {
  failure = $state('');
  noNewsAt = $state<string | null>(null);
  /** From the server, or from a refused request. */
  waitUntil = $state<string | null>(null);
  #newsTimer: ReturnType<typeof setTimeout> | undefined;
  #waitTimer: ReturnType<typeof setTimeout> | undefined;

  /** Forgets the wait by itself when the time comes. */
  wait(until: string | null) {
    clearTimeout(this.#waitTimer);
    const left = until ? new Date(until).getTime() - Date.now() : 0;
    this.waitUntil = left > 0 ? until : null;
    if (left > 0) this.#waitTimer = setTimeout(() => (this.waitUntil = null), left);
  }

  noNews() {
    this.noNewsAt = new Date().toISOString();
    clearTimeout(this.#newsTimer);
    this.#newsTimer = setTimeout(() => (this.noNewsAt = null), NO_NEWS_MS);
  }

  /** A new refresh makes old results useless. */
  clear() {
    clearTimeout(this.#newsTimer);
    this.failure = '';
    this.noNewsAt = null;
  }
}

class LiveProgress {
  /** Null until the first message. */
  now = $state.raw<api.Progress | null>(null);
  #notes: Record<api.Source, Notes> = { events: new Notes(), reviews: new Notes() };

  #code = '';
  /** Version of the numbers when the running sync was first seen. */
  #before: number | null = null;
  #stream: EventSource | undefined;
  #timer: ReturnType<typeof setTimeout> | undefined;
  /** The current stream delivers messages. */
  #heard = false;

  extra(source: api.Source): Extra {
    return this.#notes[source];
  }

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
      this.now = null;
      for (const notes of Object.values(this.#notes)) {
        notes.clear();
        notes.wait(null);
      }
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
      this.#show(JSON.parse(message.data) as api.Progress);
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
      const next = await api.getProgress(code);
      if (code !== this.#code) return;
      this.#show(next);
    } catch {
      // The status poll of the session reports a server that is gone.
      if (code !== this.#code) return;
    }
    clearTimeout(this.#timer);
    const busy = SOURCES.some((source) => busyIn(this.now, source));
    this.#timer = setTimeout(() => this.#ask(), busy ? ASK_BUSY_MS : ASK_IDLE_MS);
  }

  #show(next: api.Progress) {
    const old = this.now;
    this.now = next;
    for (const source of SOURCES) {
      const notes = this.#notes[source];
      if (next[source].next_refresh_at !== old?.[source].next_refresh_at)
        notes.wait(next[source].next_refresh_at);
      if (busyIn(next, source)) notes.clear();
    }
    if (busyIn(next, 'events')) this.#before ??= session.app?.data_version ?? null;
    else if (busyIn(old, 'events')) this.#finishSync(next.events);

    // Every app is saved as soon as it is read, so its numbers can show at once.
    const nextApp = old !== null && next.reviews.app_index !== old.reviews.app_index;
    const ended = busyIn(old, 'reviews') && !busyIn(next, 'reviews');
    if (nextApp || ended) session.refresh(true);
  }

  async #finishSync({ state }: api.SyncProgress) {
    const [code, before] = [this.#code, this.#before];
    this.#before = null;
    // New numbers load by themselves when the version in the status changes.
    await session.refresh(true);
    if (code !== this.#code || state !== 'done' || session.metaError) return;
    if (this.now?.events.state === 'done' && session.app?.data_version === before) {
      this.#notes.events.noNews();
    }
  }

  async refresh(source: api.Source) {
    const code = this.#code;
    if (!code) return;
    const notes = this.#notes[source];
    notes.clear();
    try {
      await api.refresh(code, source);
    } catch (e) {
      if (code !== this.#code) return;
      if (e instanceof api.ApiError && e.status === 429)
        notes.wait(new Date(Date.now() + e.retryAfter * 1000).toISOString());
      else notes.failure = api.errorText(e);
      return;
    }
    if (code !== this.#code || this.#heard) return;
    // A short sync can end before we ask, so note here that it started.
    if (this.now) {
      const queued = { ...this.now[source], state: 'queued' };
      this.#show({ ...this.now, [source]: queued } as api.Progress);
    }
    this.#ask();
  }
}

export const progress = new LiveProgress();
