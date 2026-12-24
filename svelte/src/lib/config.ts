import type { AppConfig, PricingUnit } from './api.ts';

export const emptyConfig = (): AppConfig => ({
  name: '',
  partner_id: '',
  partner_app_id: '',
  store_info_base_url: '',
  icon_url: '',
  case_sensitive_regex: false,
  pricing: { yearly_regex_pattern: 'Year', subscriptions: [], one_times: [] },
  excluding: { excluding_field: 'Shop email', excluding_pattern: '' },
  reviews: { app_store_handle: '', competitors: [], bad_reasons: [] },
});

/** Letters allowed by the server. */
export const HANDLE = /^[a-z0-9-]+$/;

/** Takes the handle out of a pasted App Store link, like the server does. */
export function toHandle(text: string): string {
  const clean = text.trim();
  const host = 'apps.shopify.com/';
  const at = clean.indexOf(host);
  return (at < 0 ? clean : clean.slice(at + host.length)).split(/[/?#]/)[0]!;
}

/** A table row being edited: the price is text until it is saved. */
export interface Row extends Omit<PricingUnit, 'price'> {
  key: number;
  price: string;
}

let nextKey = 0;
export const newRow = (unit?: Partial<PricingUnit>): Row => ({
  key: nextKey++,
  code: unit?.code ?? '',
  name: unit?.name ?? '',
  regex_pattern: unit?.regex_pattern ?? '',
  price: unit?.price === undefined ? '' : String(unit.price),
  currency: unit?.currency ?? 'USD',
});

/** `null` when the text is not a number. */
export function parsePrice(text: string): number | null {
  const clean = text.trim();
  return /^\d+(\.\d+)?$/.test(clean) ? Number(clean) : null;
}

export const toUnit = ({ code, name, regex_pattern, price, currency }: Row): PricingUnit => ({
  code: code.trim(),
  name: name.trim(),
  regex_pattern,
  price: parsePrice(price) ?? 0,
  currency: currency.trim(),
});

/** Reads an exported file. Missing parts get their default. */
export function readConfig(text: string): AppConfig {
  const json: unknown = JSON.parse(text);
  if (typeof json !== 'object' || json === null || Array.isArray(json)) {
    throw new Error('This file is not an app config.');
  }
  const given = json as Partial<AppConfig>;
  const base = emptyConfig();
  const config: AppConfig = {
    ...base,
    ...given,
    pricing: { ...base.pricing, ...given.pricing },
    excluding: { ...base.excluding, ...given.excluding },
    reviews: { ...base.reviews, ...given.reviews },
  };
  const { pricing, reviews } = config;
  const lists = [pricing.subscriptions, pricing.one_times, reviews.competitors, reviews.bad_reasons];
  if (!lists.every(Array.isArray)) throw new Error('This file is not an app config.');
  return config;
}
