<script lang="ts">
  import type { AppMeta } from '../api.ts';
  import { moveFocus, trapFocus } from '../focus.ts';
  import { session } from '../session.svelte.ts';
  import AppIcon from './AppIcon.svelte';
  import Icon from './Icon.svelte';

  let { apps, app, onpick }: {
    apps: AppMeta[];
    app: AppMeta | null;
    onpick: (code: string) => void;
  } = $props();
  let open = $state(false);
  let box = $state<HTMLElement>();

  function pick(code: string) {
    open = false;
    onpick(code);
  }
</script>

<svelte:window
  onkeydown={(e) => open && e.key === 'Escape' && (open = false)}
  onpointerdown={(e) => open && !box?.contains(e.target as Node) && (open = false)}
/>

<div class="picker" bind:this={box}>
  <button
    type="button"
    class="now"
    aria-haspopup="listbox"
    aria-expanded={open}
    aria-label="App: {app?.name ?? 'none'}. Switch app"
    disabled={!apps.length}
    onclick={() => (open = !open)}
  >
    {#if app}<AppIcon name={app.name} url={app.icon_url} size={20} />{/if}
    <span class="name">{app?.name ?? 'No apps yet'}</span>
    <span class="arrow"><Icon name="updown" /></span>
  </button>
  {#if open}
    <div class="list" {@attach trapFocus}>
      <div
        role="listbox"
        tabindex="-1"
        aria-label="Apps"
        class="options"
        onkeydown={(e) => moveFocus(e, '[role=option]')}
      >
        {#each apps as a (a.code)}
          {const on = $derived(a.code === app?.code)}
          <button
            type="button"
            role="option"
            aria-selected={on}
            tabindex={on ? 0 : -1}
            data-autofocus={on ? '' : undefined}
            class="opt"
            onclick={() => pick(a.code)}
          >
            <AppIcon name={a.name} url={a.icon_url} size={26} />
            <span class="names"><span class="name">{a.name}</span><span class="code2">{a.code}</span></span>
            {#if on}<span style="color: #b57bff; display: flex"><Icon name="check" stroke={2.4} /></span>{/if}
          </button>
        {/each}
      </div>
      {#if session.status?.settings}
        <div class="sep"></div>
        <a href="/settings/apps" onclick={() => (open = false)}
          ><Icon name="settings" stroke={1.75} />Manage apps</a
        >
      {/if}
    </div>
  {/if}
</div>

<style>
  .picker {
    position: relative;
  }
  .now {
    display: flex;
    align-items: center;
    gap: 10px;
    width: 100%;
    height: 32px;
    padding: 0 8px;
    border: 1px solid #34342e;
    border-radius: 8px;
    background: #24241f;
    color: #f2f1ec;
    font: 600 14px var(--sans);
    text-align: left;
    cursor: pointer;
  }
  .now:hover {
    border-color: #4a4a43;
  }
  .now:disabled {
    cursor: default;
    color: #8a8983;
  }
  .name {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .arrow {
    display: flex;
    color: #8a8983;
  }
  .list {
    position: absolute;
    top: calc(100% + 8px);
    left: 0;
    right: 0;
    z-index: 5;
    display: flex;
    flex-direction: column;
    gap: 2px;
    padding: 6px;
    border: 1px solid #34342e;
    border-radius: 12px;
    background: #24241f;
    box-shadow: 0 16px 36px rgba(0, 0, 0, 0.45);
  }
  .options {
    display: flex;
    flex-direction: column;
    gap: 2px;
    max-height: 50vh;
    overflow-y: auto;
  }
  .opt {
    display: flex;
    flex: none;
    align-items: center;
    gap: 10px;
    height: 48px;
    padding: 0 10px;
    border: none;
    border-radius: 8px;
    background: none;
    color: #f2f1ec;
    font: 500 14px var(--sans);
    text-align: left;
    cursor: pointer;
  }
  .opt[aria-selected='true'],
  .opt:hover {
    background: #2d2d27;
  }
  .opt[aria-selected='true'] {
    font-weight: 600;
  }
  .names {
    flex: 1;
    min-width: 0;
    display: flex;
    flex-direction: column;
    line-height: 1.25;
  }
  .code2 {
    font: 400 11.5px var(--mono);
    color: #8a8983;
  }
  .sep {
    height: 1px;
    margin: 4px 2px;
    background: #34342e;
  }
  .list a {
    display: flex;
    align-items: center;
    gap: 10px;
    height: 40px;
    padding: 0 10px;
    border-radius: 8px;
    color: #c9c8c0;
    font-size: 13px;
    font-weight: 500;
    text-decoration: none;
  }
  .list a:hover {
    background: #2d2d27;
  }
  .picker :focus-visible {
    outline-color: #8aa8f5;
    outline-offset: 0;
  }
</style>
