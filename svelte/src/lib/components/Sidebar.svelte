<script lang="ts">
  import { progress } from '../progress.svelte.ts';
  import { navigate, router } from '../router.svelte.ts';
  import { session } from '../session.svelte.ts';
  import { type Tone, syncView } from '../syncView.ts';
  import AppPicker from './AppPicker.svelte';
  import Icon, { type IconName } from './Icon.svelte';

  const inSettings = $derived(router.path.startsWith('/settings'));
  const inReviews = $derived(router.path.startsWith('/reviews'));
  const SOON: { label: string; icon: IconName }[] = [
    { label: 'Earnings', icon: 'earnings' },
    { label: 'Traffic', icon: 'traffic' },
  ];

  const app = $derived(session.app);
  const DOTS: Record<Tone, string> = {
    muted: '#4cc38a',
    ok: '#4cc38a',
    busy: '#e0a945',
    bad: '#e5837a',
  };
  const sync = $derived.by(() => {
    if (session.metaError)
      return { text: 'Cannot reach the server', tone: 'bad' as const, percent: null, detail: '' };
    return app && syncView(app, progress.now?.events ?? null, progress.extra('events')).side;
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
    {@render item('App events', 'events', '/', !inSettings && !inReviews)}
    {@render item('Reviews', 'reviews', '/reviews', inReviews)}
  </div>
  <div class="items">
    <span class="head" style="color: #6e6d66">Coming soon</span>
    {#each SOON as s (s.label)}
      <span class="item soon"><Icon name={s.icon} size={18} stroke={1.75} />{s.label}</span>
    {/each}
  </div>
  <!-- Hidden, not grayed out, for viewers who signed in with the Report password. -->
  {#if session.status?.settings}
    <div class="items" style="margin-top: auto">
      {@render item('Settings', 'settings', '/settings/apps', inSettings)}
    </div>
  {/if}
  {#if sync}
    <div class="sync" style={session.status?.settings ? '' : 'margin-top: auto'}>
      <div class={['state', sync.tone]}>
        <span class="dot" style="--c: {DOTS[sync.tone]}"></span>
        <span class="text" title={sync.text}>{sync.text}</span>
      </div>
      {#if sync.percent !== null}
        <span class="bar" aria-hidden="true"><span style="width: {sync.percent}%"></span></span>
      {/if}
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
    font-weight: 500;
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
  .state.busy {
    color: #a9c0ff;
  }
  .state.bad {
    color: #f29a8f;
  }
  .state .text {
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .bar {
    height: 4px;
    margin: 2px 0 2px 16px;
    border-radius: 999px;
    background: #34342e;
    overflow: hidden;
  }
  .bar span {
    display: block;
    height: 100%;
    border-radius: 999px;
    background: #3652ba;
  }
  .state .dot {
    flex: none;
    background: var(--c);
    box-shadow: 0 0 0 3px color-mix(in srgb, var(--c) 18%, transparent);
  }
  .detail {
    padding-left: 16px;
    color: #8a8983;
    font-size: 11px;
  }
</style>
