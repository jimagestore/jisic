<script lang="ts">
  import { ApiError, type AppDetail, errorText, getApp } from '../api.ts';
  import { session } from '../session.svelte.ts';
  import AppIcon from './AppIcon.svelte';
  import ConfigEditor from './ConfigEditor.svelte';
  import DangerZone from './DangerZone.svelte';
  import KeysForm from './KeysForm.svelte';
  import Note from './Note.svelte';

  let { code, tab }: { code: string; tab: string } = $props();
  const TABS = [
    ['config', 'Basic Info'],
    ['pricing', 'Pricing'],
    ['reviews', 'Reviews & Competitors'],
    ['keys', 'Keys'],
    ['danger', 'Danger zone'],
  ] as const;

  let app = $state.raw<AppDetail | null>(null);
  let error = $state('');

  async function load() {
    try {
      app = await getApp(code);
      error = '';
    } catch (e) {
      const missing = e instanceof ApiError && e.status === 404;
      error = missing ? `There is no app with the code “${code}”.` : errorText(e);
    }
  }
  load();

  /** After any change: the report may look different too. */
  async function changed() {
    await Promise.all([load(), session.refresh()]);
  }
</script>

<nav class="crumb" aria-label="Breadcrumb">
  <a href="/settings/apps">Settings</a><span>/</span><a href="/settings/apps">Apps</a><span>/</span
  ><span>{app?.config.name ?? code}</span>
</nav>
{#if error}<Note kind="bad">{error}</Note>{/if}
{#if app}
  <div class="row" style="gap: 14px">
    <AppIcon
      name={app.config.name}
      url={app.config.icon_url}
      size={44}
      muted={app.status === 'archived'}
    />
    <div style="display: flex; flex-direction: column; gap: 2px">
      <h1 style="font-size: 24px">{app.config.name}</h1>
      <span class="mono" style="color: #63625c">{app.code}</span>
    </div>
    <span class={['badge', app.status === 'active' ? 'b-ok' : 'b-mute']} style="margin-left: 4px"
      >{app.status === 'active' ? 'Active' : 'Archived'}</span
    >
  </div>
  <nav class="tabs2" aria-label="App sections">
    {#each TABS as [id, label] (id)}
      <a
        class={['tab2', tab === id && 'on']}
        aria-current={tab === id ? 'page' : undefined}
        href="/settings/apps/{encodeURIComponent(code)}/{id}">{label}</a
      >
    {/each}
  </nav>
  {#if tab === 'keys'}
    <KeysForm {code} onchange={changed} />
  {:else if tab === 'danger'}
    <DangerZone {app} onchange={changed} />
  {:else}
    {#key app.config_version}
      <!-- These tabs edit one draft, so moving between them keeps it. -->
      <ConfigEditor
        {app}
        tab={tab === 'pricing' || tab === 'reviews' ? tab : 'config'}
        onchange={changed}
      />
    {/key}
  {/if}
{:else if !error}
  <span class="sk" style="height: 300px; border-radius: 12px"></span>
{/if}
