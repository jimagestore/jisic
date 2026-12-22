<script lang="ts">
  import type { AppConfig } from '../api.ts';
  import AppIcon from './AppIcon.svelte';
  import Field from './Field.svelte';

  let { info = $bindable(), code = $bindable(), errors }: {
    info: AppConfig;
    /** Only while creating an app: the code never changes later. */
    code?: string;
    errors: Record<string, string>;
  } = $props();
</script>

{#if code !== undefined}
  <div class="grid2">
    <Field
      label="App code"
      mono
      bind:value={code}
      error={errors.code}
      help="Lowercase letters and numbers. Can’t be changed later."
      required
    />
    <Field label="Name" bind:value={info.name} error={errors.name} required />
  </div>
  <div class="grid2">
    {@render ids()}
  </div>
  {@render url()}
{:else}
  <div class="grid2">
    <Field label="Name" bind:value={info.name} error={errors.name} />
    <Field label="Partner ID" mono bind:value={info.partner_id} error={errors.partner_id} />
  </div>
  <div class="grid2">
    <Field label="Partner app ID" mono bind:value={info.partner_app_id} error={errors.partner_app_id} />
    {@render url()}
  </div>
{/if}
<div class="row nowrap" style="align-items: flex-start">
  <span style="margin-top: 22px"><AppIcon name={info.name || '?'} url={info.icon_url} size={40} /></span>
  <div style="flex: 1; min-width: 0">
    <Field
      label="Icon link"
      mono
      bind:value={info.icon_url}
      error={errors.icon_url}
      help="Preview updates as you type."
    />
  </div>
</div>

{#snippet ids()}
  <Field label="Partner ID" mono bind:value={info.partner_id} error={errors.partner_id} required />
  <Field
    label="Partner app ID"
    mono
    bind:value={info.partner_app_id}
    error={errors.partner_app_id}
    help="The number at the end of the app’s Partner Dashboard URL."
    required
  />
{/snippet}
{#snippet url()}
  <Field
    label="Store-info URL"
    mono
    placeholder="https://app.example.com"
    bind:value={info.store_info_base_url}
    error={errors.store_info_base_url}
    help="Domain of the app’s server, without a path."
  />
{/snippet}
