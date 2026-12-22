<script lang="ts">
  import { fade, fly } from 'svelte/transition';
  import Icon from './lib/components/Icon.svelte';
  import LoginForm from './lib/components/LoginForm.svelte';
  import Note from './lib/components/Note.svelte';
  import ReportPage from './lib/components/ReportPage.svelte';
  import SettingsPage from './lib/components/SettingsPage.svelte';
  import Sidebar from './lib/components/Sidebar.svelte';
  import { trapFocus } from './lib/focus.ts';
  import { onLinkClick, router } from './lib/router.svelte.ts';
  import { session } from './lib/session.svelte.ts';

  const scope = $derived(router.path.startsWith('/settings') ? 'settings' : 'report');
  let menuOpen = $state(false);
  let width = $state(0);
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const ms = calm ? 0 : 200;

  // Leaving a page, picking an app or widening the window closes the menu.
  $effect(() => {
    void [router.path, session.selected, width >= 800];
    menuOpen = false;
  });

  session.start();
</script>

<svelte:document onclick={onLinkClick} />
<svelte:window onkeydown={(e) => menuOpen && e.key === 'Escape' && (menuOpen = false)} />

{#if !session.status}
  {#if session.error}
    <div style="max-width: 480px; margin: 20vh auto 0; padding: 16px" class="group">
      <Note kind="bad">{session.error}</Note>
      <button class="btn" type="button" style="align-self: center" onclick={() => session.reload()}
        >Retry</button
      >
    </div>
  {/if}
{:else if !session.status[scope]}
  {#key scope}<LoginForm {scope} />{/key}
{:else}
  <div class="shell" bind:clientWidth={width}>
    <div class="side"><Sidebar /></div>
    <div class="page" inert={menuOpen}>
      <header class="topbar">
        <button
          type="button"
          class="menu-btn"
          aria-label="Open menu"
          aria-controls="nav-drawer"
          aria-expanded={menuOpen}
          onclick={() => (menuOpen = true)}><Icon name="menu" size={22} stroke={1.75} /></button
        >
        <div class="tb-brand">
          <img src="/logo.png" alt="" width="24" height="24" />
          <span class="jisic">Jisic</span>
        </div>
      </header>
      {#if scope === 'settings'}
        <main class="main settings"><SettingsPage /></main>
      {:else}
        <main class="main">
          {#if session.app}
            <ReportPage app={session.app} />
          {:else if session.apps}
            <h1>App events</h1>
            <div class="card" style="align-items: center; padding: 40px 20px; text-align: center">
              <h2>No apps yet</h2>
              <p class="sub">Add an app in Settings to see its reports.</p>
              <a class="btn p" href="/settings/new-app">Add app</a>
            </div>
          {:else if session.metaError}
            <Note kind="bad"
              >{session.metaError}
              <button class="btn s" type="button" onclick={() => session.refresh()}>Retry</button
              ></Note
            >
          {:else}
            <span class="sk" style="width: 200px; height: 34px"></span>
            <span class="sk" style="height: 300px; border-radius: 12px"></span>
          {/if}
        </main>
      {/if}
    </div>
    {#if menuOpen}
      <div
        class="scrim"
        role="presentation"
        transition:fade={{ duration: ms }}
        onclick={() => (menuOpen = false)}
      ></div>
      <div
        class="drawer"
        id="nav-drawer"
        role="dialog"
        aria-modal="true"
        aria-label="Menu"
        transition:fly={{ x: -280, duration: ms, opacity: 1 }}
        {@attach trapFocus}
      >
        <Sidebar />
        <button
          type="button"
          class="menu-btn"
          aria-label="Close menu"
          data-autofocus
          onclick={() => (menuOpen = false)}><Icon name="close" size={20} /></button
        >
      </div>
    {/if}
  </div>
{/if}

<style>
  .jisic {
    font-size: 14px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
</style>
