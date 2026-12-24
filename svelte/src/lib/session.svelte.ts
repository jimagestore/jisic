// Who is signed in, and the light status of every app.
import * as api from './api.ts';
import { isNew } from './format.ts';
import { clearCache } from './loader.svelte.ts';

const SELECTED_KEY = 'jisic.app';
const POLL_MS = 60_000;
const POLL_NEW_APP_MS = 5_000;

class Session {
  /** Null until the first answer. */
  status = $state<api.SessionStatus | null>(null);
  /** The server ended the session, rather than the viewer signing out. */
  expired = $state(false);
  error = $state('');

  apps = $state.raw<api.AppMeta[] | null>(null);
  metaError = $state('');
  selected = $state(localStorage.getItem(SELECTED_KEY) ?? '');

  /** The selected app, or the first one when it is gone. */
  app = $derived(this.apps?.find((a) => a.code === this.selected) ?? this.apps?.[0] ?? null);

  #timer: ReturnType<typeof setTimeout> | undefined;

  start() {
    api.setSignedOutHandler(() => {
      if (this.status?.report) this.expired = true;
      this.#clear();
    });
    addEventListener('focus', () => this.refresh(true));
    this.reload();
  }

  #clear() {
    clearTimeout(this.#timer);
    this.apps = null;
    // Some answers hold more for the Settings password.
    clearCache();
    if (this.status) this.status = { ...this.status, report: false, settings: false };
  }

  /** Asks the server which pages are open, after a sign-in for example. */
  async reload() {
    this.error = '';
    try {
      this.status = await api.getSessionStatus();
    } catch (e) {
      this.error = api.errorText(e);
      return;
    }
    if (this.status.report) {
      this.expired = false;
      await this.refresh();
    }
  }

  /** Loads the status of the apps, then again on a timer. */
  async refresh(background = false) {
    if (!this.status?.report) return;
    clearTimeout(this.#timer);
    try {
      this.apps = (await api.getMeta(background)).apps;
      this.metaError = '';
    } catch (e) {
      this.metaError = api.errorText(e);
    }
    if (!this.status?.report) return;
    clearTimeout(this.#timer);
    const wait = this.app && isNew(this.app) ? POLL_NEW_APP_MS : POLL_MS;
    this.#timer = setTimeout(() => this.refresh(true), wait);
  }

  select(code: string) {
    this.selected = code;
    localStorage.setItem(SELECTED_KEY, code);
  }

  async signOut() {
    await api.logout();
    this.#clear();
    this.expired = false;
  }
}

export const session = new Session();
