<script lang="ts">
  import { clock, when } from '../format.ts';
  import { navigate, router } from '../router.svelte.ts';
  import { session } from '../session.svelte.ts';
  import AppPicker from './AppPicker.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  const inSettings = $derived(router.path.startsWith('/settings'));
  const SOON: { label: string; icon: IconName }[] = [
    { label: 'Reviews', icon: 'reviews' },
    { label: 'Earnings', icon: 'earnings' },
    { label: 'Traffic', icon: 'traffic' },
  ];

  const app = $derived(session.app);
  const sync = $derived.by(() => {
    if (session.metaError) return { color: '#e5837a', text: 'Cannot reach the server', detail: '' };
    if (!app) return null;
    const s = app.sync;
    const times = [
      s.events_at && `Partner API ${clock(s.events_at)}`,
      s.shops_at && `Store-info ${clock(s.shops_at)}`,
    ].filter(Boolean);
    const detail = times.join(' · ');
    if (app.sync_error) return { color: '#e5837a', text: 'Sync failed', detail };
    if (!s.events_at) return { color: '#e0a945', text: 'First sync running', detail: '' };
    if (!s.backfill_done) return { color: '#e0a945', text: 'Loading history', detail };
    if (s.shops_total > 0)
      return {
        color: '#e0a945',
        text: `Loading store-info ${s.shops_done}/${s.shops_total}`,
        detail,
      };
    const last = s.shops_at && s.shops_at > s.events_at ? s.shops_at : s.events_at;
    return { color: '#4cc38a', text: `Synced · ${when(last)}`, detail };
  });

  function pick(code: string) {
    session.select(code);
    if (inSettings) navigate('/');
  }
</script>

{#snippet item(label: string, icon: IconName, href: string, on: boolean)}
  <a {href} class={['item', on && 'on']} aria-current={on ? 'page' : undefined}>
    <Icon name={icon} size={18} stroke={1.75} />{label}
  </a>
{/snippet}

<nav aria-label="Jisic">
  <div class="brand">
    <img src="/logo.png" alt="" width="30" height="30" />
    <div style="min-width: 0">
      <div class="jisic">Jisic</div>
      <div class="tag">Shopify apps Internal Console</div>
    </div>
  </div>
  <AppPicker apps={session.apps ?? []} {app} onpick={pick} />
  <div class="items">
    <span class="head">Reports</span>
    {@render item('App events', 'events', '/', !inSettings)}
  </div>
  <div class="items">
    <span class="head" style="color: #8a8983">Coming soon</span>
    {#each SOON as s (s.label)}
      <span class="item soon"><Icon name={s.icon} size={18} stroke={1.75} />{s.label}</span>
    {/each}
  </div>
  <div class="items" style="margin-top: auto">
    {@render item('Settings', 'settings', '/settings/apps', inSettings)}
  </div>
  {#if sync}
    <div class="sync">
      <div class="state"><span class="dot" style="--c: {sync.color}"></span>{sync.text}</div>
      {#if sync.detail}<span class="detail">{sync.detail}</span>{/if}
    </div>
  {/if}
</nav>

<style>
  nav {
    display: flex;
    flex-direction: column;
    gap: 20px;
    width: 100%;
    min-height: 100%;
    padding: 18px 12px 16px;
    background: #1b1b18;
    color: #edede8;
  }
  .brand {
    display: flex;
    align-items: center;
    gap: 10px;
    padding: 0 6px;
  }
  .jisic {
    color: #ffffff;
    font-size: 15px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
  .tag {
    overflow: hidden;
    color: #8a8983;
    font-size: 11px;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .items {
    display: flex;
    flex-direction: column;
    gap: 2px;
  }
  .head {
    padding: 0 10px 6px;
    color: #8a8983;
    font-size: 11px;
    font-weight: 600;
    letter-spacing: 0.06em;
    text-transform: uppercase;
  }
  .item {
    position: relative;
    display: flex;
    align-items: center;
    gap: 10px;
    min-height: 40px;
    padding: 0 10px;
    border-radius: 8px;
    color: #c9c8c0;
    font-weight: 500;
    text-decoration: none;
  }
  a.item:hover {
    background: #24241f;
    color: #ffffff;
  }
  .item.on {
    background: #2d2d27;
    color: #ffffff;
    font-weight: 600;
  }
  .item.on::before {
    position: absolute;
    top: 10px;
    bottom: 10px;
    left: -12px;
    width: 3px;
    border-radius: 0 3px 3px 0;
    background: #b57bff;
    content: '';
  }
  .item.soon {
    color: #6e6d66;
  }
  .item:focus-visible {
    outline-color: #8aa8f5;
    outline-offset: 0;
  }
  .sync {
    display: flex;
    flex-direction: column;
    gap: 4px;
    padding: 12px 10px 0;
    border-top: 1px solid #2c2c27;
  }
  .state {
    display: flex;
    align-items: center;
    gap: 8px;
    color: #d6d5ce;
    font-size: 12px;
    font-weight: 500;
  }
  .state .dot {
    background: var(--c);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--c) 18%, transparent);
  }
  .detail {
    padding-left: 16px;
    color: #8a8983;
    font-size: 11px;
  }
</style>
