<script lang="ts">
  import { router } from '../router.svelte.ts';
  import AppForm from './AppForm.svelte';
  import AppList from './AppList.svelte';
  import AppPage from './AppPage.svelte';
  import GeneralSettings from './GeneralSettings.svelte';

  // /settings/apps, /settings/apps/<code>/<section>, /settings/new-app, /settings/general
  const parts = $derived(router.path.split('/').slice(2));
  const section = $derived(parts[0] || 'apps');
</script>

<svelte:head><title>Settings · Jisic</title></svelte:head>

{#if section === 'new-app'}
  <AppForm />
{:else if section === 'apps' && parts[1]}
  {#key parts[1]}
    <AppPage code={decodeURIComponent(parts[1])} tab={parts[2] ?? 'config'} />
  {/key}
{:else}
  <h1>Settings</h1>
  <nav class="tabs2" aria-label="Settings sections">
    {#each [['apps', 'Apps'], ['general', 'General']] as const as [id, label] (id)}
      <a
        class={['tab2', section === id && 'on']}
        aria-current={section === id ? 'page' : undefined}
        href="/settings/{id}">{label}</a
      >
    {/each}
  </nav>
  {#if section === 'general'}<GeneralSettings />{:else}<AppList />{/if}
{/if}
