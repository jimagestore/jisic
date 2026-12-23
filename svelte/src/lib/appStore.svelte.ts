// What the App Store shows for each handle typed in Settings. Kept until the page
// is reloaded, so moving between tabs does not ask again.
import { SvelteMap } from 'svelte/reactivity';
import { type Listing, errorText, getListing } from './api.ts';

export type Check =
  | { state: 'checking' }
  | { state: 'found'; listing: Listing }
  | { state: 'missing' }
  /** The App Store did not answer. The handle may still be right. */
  | { state: 'failed'; message: string };

const checks = new SvelteMap<string, Check>();

export const listingOf = (handle: string) => checks.get(handle);

export async function checkHandle(handle: string) {
  const old = checks.get(handle);
  if (old && old.state !== 'failed') return;
  checks.set(handle, { state: 'checking' });
  try {
    const listing = await getListing(handle);
    checks.set(handle, listing ? { state: 'found', listing } : { state: 'missing' });
  } catch (e) {
    checks.set(handle, { state: 'failed', message: errorText(e) });
  }
}
