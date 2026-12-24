// Typed client of the server API.
import type { Group } from './interval.ts';

export type Scope = 'report' | 'settings';
export type SecretKind = 'partner_token' | 'store_info_secret';

export interface WarningCounts {
  unmatched_charges: number;
  multi_active_subs: number;
  shops_not_found: number;
  missing_keys: number;
}

export interface AppMeta {
  code: string;
  name: string;
  icon_url: string;
  data_version: number;
  sync: {
    /** Events are complete up to here. Null until the first sync is done. */
    events_at: string | null;
    shops_at: string | null;
    new_events: number;
    /** Events are complete back to here. */
    tail_at: string | null;
    backfill_done: boolean;
    shops_done: number;
    shops_total: number;
  };
  /** Null without the Settings password. */
  warning_counts: WarningCounts | null;
  /** Null when the app has no App Store handle. */
  reviews: {
    /** Null until the reviews of the app were read once. */
    crawled_at: string | null;
    /** Why the last crawl could not read a full list. */
    list_note: string | null;
    error: string | null;
  } | null;
  sync_error: string | null;
}

export type Source = 'events' | 'reviews';
type JobState = 'idle' | 'queued' | 'running' | 'done' | 'error';

/** Live progress of the event sync of one app. */
export interface SyncProgress {
  state: JobState;
  /** Set while running. */
  step: 'events' | 'emails' | 'updating' | null;
  new_events: number;
  shops_done: number;
  shops_total: number;
  /** Events are complete back to this day. Null once all history is loaded. */
  backfill_to: string | null;
  started_at: string | null;
  finished_at: string | null;
  /** A refresh is refused until then. */
  next_refresh_at: string | null;
  error: string | null;
}

/** Live progress of the App Store crawl of one app and its competitors. */
export interface CrawlProgress {
  state: JobState;
  handle: string | null;
  name: string | null;
  /** From 1. */
  app_index: number;
  app_total: number;
  page: number;
  /** Null when the crawl may stop at any page. */
  page_total: number | null;
  started_at: string | null;
  finished_at: string | null;
  next_refresh_at: string | null;
  errors: { handle: string; message: string }[];
}

export interface Progress {
  events: SyncProgress;
  reviews: CrawlProgress;
}

export interface PlanInfo {
  code: string;
  name: string;
  cycle: 'monthly' | 'yearly';
  free: boolean;
}

export interface PackInfo {
  code: string;
  name: string;
}

export interface PlanChange {
  from: number;
  to: number;
  kind: 'upgrade' | 'downgrade' | 'same_price' | 'cycle';
  merchants: number;
}

/** `*_sub` lists are indexed like `plans`, `one_time_by_pack` like `packs`. */
export interface Stats {
  installs: number;
  uninstalls: number;
  old_uninstalls: number;
  store_closed: number;
  store_reopened: number;
  one_time: number;
  one_time_by_pack: number[];
  churn_rate: number;
  total_churn_rate: number;
  paid_rate: number;
  merchants_gained: number;
  merchants_lost: number;
  new_sub: number[];
  lost_sub: number[];
  sub_growth: number[];
  upgrades: number;
  downgrades: number;
  same_price_switches: number;
  monthly_to_yearly: number;
  yearly_to_monthly: number;
  plan_changes: PlanChange[];
}

export interface StatsAnswer {
  data_version: number;
  plans: PlanInfo[];
  packs: PackInfo[];
  current: Stats;
  prev: Stats;
}

export interface SeriesAnswer {
  data_version: number;
  plans: PlanInfo[];
  packs: PackInfo[];
  columns: { from: string; to: string; stats: Stats }[];
}

export interface ReviewCounts {
  /** `new` + `back`. */
  gain: number;
  new: number;
  back: number;
  archived: number;
}

export interface StarGroup {
  stars: '5' | '3-4' | '1-2';
  apps: {
    handle: string;
    name: string;
    own: boolean;
    current: ReviewCounts;
    prev: ReviewCounts;
  }[];
}

export interface BadReviews {
  /** Longest waiting first. */
  unreplied: {
    stars: number;
    shop_name: string;
    country: string;
    usage_text: string;
    posted: string;
    posted_estimated: boolean;
    body: string;
  }[];
  /** Most frequent first. */
  reasons: { name: string; count: number; quote: string | null }[];
  bad_total: number;
}

export interface ReviewsAnswer {
  crawled_at: string | null;
  list_note: string | null;
  /** As the App Store shows it. */
  rating: string | null;
  total: number | null;
  groups: StarGroup[];
  /** Null without the Settings password. */
  bad: BadReviews | null;
}

export interface ReviewSeriesAnswer {
  columns: { from: string; to: string }[];
  /** `new`: new reviews per column. */
  apps: { handle: string; name: string; own: boolean; new: number[] }[];
}

export interface Warnings {
  unmatched_charges: { name: string; one_time: boolean; events: number }[];
  multi_active_subs: { shop: string; subs: number }[];
  shops_not_found: { shop: string; error: string }[];
  missing_keys: SecretKind[];
}

export interface SessionStatus {
  has_password: boolean;
  has_report_password: boolean;
  report: boolean;
  settings: boolean;
}

export interface General {
  sync_interval_minutes: number;
  partner_api_version: string;
}

export interface SecretInfo {
  kind: SecretKind;
  source: 'db' | 'env' | 'missing';
  last4: string | null;
  updated_at: string | null;
  env_name: string;
}

export interface AppRow {
  code: string;
  name: string;
  icon_url: string;
  status: 'active' | 'archived';
  config_version: number;
  secrets: SecretInfo[];
  synced_at: string | null;
  sync_error: string | null;
  warning_counts: WarningCounts;
}

export interface PricingUnit {
  code: string;
  name: string;
  regex_pattern: string;
  price: number;
  currency: string;
}

export interface AppConfig {
  name: string;
  partner_id: string;
  partner_app_id: string;
  store_info_base_url: string;
  icon_url: string;
  case_sensitive_regex: boolean;
  pricing: {
    yearly_regex_pattern: string;
    subscriptions: PricingUnit[];
    one_times: PricingUnit[];
  };
  excluding: { excluding_field: string; excluding_pattern: string };
  /** App Store pages to read reviews from. */
  reviews: {
    app_store_handle: string;
    competitors: { handle: string }[];
    bad_reasons: BadReason[];
  };
}

/** Used to guess why a review is bad. */
export interface BadReason {
  /** Empty for a new reason: the server makes one. */
  code: string;
  name: string;
  regex_pattern: string;
}

export interface BadReview {
  review_id: number;
  stars: number;
  shop_name: string;
  posted: string;
  body: string;
  /** Codes of the reasons in use. */
  reasons: string[];
  /** Picked by hand, not guessed. */
  picked: boolean;
}

export interface ConfigVersion {
  version: number;
  created_at: string;
  created_by: string;
  active: boolean;
}

export interface AppDetail {
  code: string;
  status: 'active' | 'archived';
  config_version: number;
  config: AppConfig;
  versions: ConfigVersion[];
}

/** An app as the App Store shows it. */
export interface Listing {
  name: string;
  /** Empty when there is no rating yet. */
  rating: string;
  total: number;
}

export interface Preview {
  charges: { name: string; one_time: boolean; events: number; matched: string | null }[];
  unmatched: number;
  excluded: number;
  excluded_now: number;
}

export class ApiError extends Error {
  status: number;
  /** Message per form field. */
  fields: Record<string, string>;
  /** Seconds to wait after too many attempts. */
  retryAfter: number;

  constructor(status: number, message: string, body: ErrorBody = {}) {
    super(message);
    this.status = status;
    this.retryAfter = body.retry_after ?? 0;
    this.fields = {};
    for (const f of body.fields ?? []) this.fields[f.field] ??= f.message;
  }
}

interface ErrorBody {
  error?: string;
  retry_after?: number;
  fields?: { field: string; message: string }[];
}

interface Options {
  body?: unknown;
  signal?: AbortSignal;
  /** A request the user did not ask for: it must not keep the session alive. */
  background?: boolean;
}

/** Called when the server says the session is over. */
let onSignedOut = () => {};
export function setSignedOutHandler(handler: () => void) {
  onSignedOut = handler;
}

async function call<T>(method: string, path: string, options: Options = {}): Promise<T> {
  const headers: Record<string, string> = { accept: 'application/json' };
  if (options.body !== undefined) headers['content-type'] = 'application/json';
  if (options.background) headers['x-jisic-background'] = '1';
  let response: Response;
  try {
    response = await fetch(`/api/${path}`, {
      method,
      headers,
      body: options.body === undefined ? undefined : JSON.stringify(options.body),
      signal: options.signal,
    });
  } catch (e) {
    if (isAbort(e)) throw e;
    throw new ApiError(0, 'Cannot reach the server.');
  }
  if (response.ok) {
    const empty = response.status === 202 || response.status === 204;
    return (empty ? undefined : await response.json()) as T;
  }
  const body: ErrorBody = await response.json().catch(() => ({}));
  if (response.status === 401) onSignedOut();
  throw new ApiError(response.status, body.error ?? 'The server had a problem.', body);
}

export function isAbort(e: unknown): boolean {
  return e instanceof DOMException && e.name === 'AbortError';
}

export function errorText(e: unknown): string {
  return e instanceof Error ? e.message : String(e);
}

const id = encodeURIComponent;
const timeZone = () => Intl.DateTimeFormat().resolvedOptions().timeZone || 'UTC';
const query = (params: Record<string, string>) => new URLSearchParams(params).toString();

// Report
export const getMeta = (background = false) =>
  call<{ apps: AppMeta[] }>('GET', 'meta', { background });
export const getStats = (app: string, from: string, to: string, options?: Options) =>
  call<StatsAnswer>('GET', `stats?${query({ app, from, to, tz: timeZone() })}`, options);
export const getSeries = (app: string, from: string, to: string, group: Group, options?: Options) =>
  call<SeriesAnswer>('GET', `series?${query({ app, from, to, group, tz: timeZone() })}`, options);
export const getWarnings = (app: string, options?: Options) =>
  call<Warnings>('GET', `warnings?${query({ app })}`, options);

export const getReviews = (app: string, from: string, to: string, options?: Options) =>
  call<ReviewsAnswer>('GET', `reviews?${query({ app, from, to, tz: timeZone() })}`, options);
export const getReviewSeries = (
  app: string,
  from: string,
  to: string,
  group: Group,
  options?: Options,
) =>
  call<ReviewSeriesAnswer>('GET', `reviews/series?${query({ app, from, to, group })}`, options);

/** Asks the server for new data now. It answers before the work starts. */
export const refresh = (app: string, source: Source) =>
  call<void>('POST', `refresh?${query({ app, source })}`);
export const progressUrl = (app: string) => `/api/progress?${query({ app })}`;
/** The same as one message of the stream at `progressUrl`. */
export const getProgress = (app: string) =>
  call<Progress>('GET', `progress?${query({ app })}`, { background: true });

// Sign-in
export const getSessionStatus = () => call<SessionStatus>('GET', 'settings/status');
export const setup = (setup_code: string, password: string) =>
  call<void>('POST', 'settings/setup', { body: { setup_code, password } });
export const login = (scope: Scope, password: string) =>
  call<void>('POST', 'settings/login', { body: { scope, password } });
export const logout = () => call<void>('POST', 'settings/logout');
export const changePassword = (old: string, new_: string) =>
  call<void>('PUT', 'settings/password', { body: { old, new: new_ } });
export const setReportPassword = (password: string) =>
  call<void>('PUT', 'settings/report-password', { body: { password } });

// Settings
export const getGeneral = () => call<General>('GET', 'settings/general');
export const saveGeneral = (body: General) => call<void>('PUT', 'settings/general', { body });
export const listApps = () => call<AppRow[]>('GET', 'settings/apps');
export const createApp = (
  code: string,
  config: AppConfig,
  keys: Partial<Record<SecretKind, string>>,
) => call<{ code: string }>('POST', 'settings/apps', { body: { code, config, keys } });
export const getApp = (code: string) => call<AppDetail>('GET', `settings/apps/${id(code)}`);
export const previewConfig = (code: string, body: AppConfig, signal?: AbortSignal) =>
  call<Preview>('POST', `settings/apps/${id(code)}/preview`, { body, signal });
export const saveConfig = (code: string, body: AppConfig) =>
  call<{ version: number }>('PUT', `settings/apps/${id(code)}/config`, { body });
export const rollbackConfig = (code: string, version: number) =>
  call<void>('POST', `settings/apps/${id(code)}/rollback/${version}`);
export const getSecrets = (code: string) =>
  call<SecretInfo[]>('GET', `settings/apps/${id(code)}/secrets`);
export const setSecret = (code: string, kind: SecretKind, value: string) =>
  call<void>('PUT', `settings/apps/${id(code)}/secrets/${kind}`, { body: { value } });
/** Fails with 404 when the App Store has no such app. */
export const checkHandle = (handle: string) =>
  call<Listing>('GET', `settings/app-store/${id(handle)}`);
export const getBadReviews = (code: string) =>
  call<BadReview[]>('GET', `settings/apps/${id(code)}/bad-reviews`);
/** Null goes back to the guess. */
export const setReviewReasons = (code: string, reviewId: number, reasons: string[] | null) =>
  call<void>('PUT', `settings/apps/${id(code)}/reviews/${reviewId}/reasons`, { body: { reasons } });
export const archiveApp = (code: string) =>
  call<void>('POST', `settings/apps/${id(code)}/archive`);
export const restoreApp = (code: string) =>
  call<void>('POST', `settings/apps/${id(code)}/restore`);
export const deleteApp = (code: string, confirm_code: string) =>
  call<void>('DELETE', `settings/apps/${id(code)}`, { body: { confirm_code } });
