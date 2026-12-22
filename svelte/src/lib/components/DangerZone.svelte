<script lang="ts">
  import { type AppDetail, archiveApp, deleteApp, errorText, restoreApp } from '../api.ts';
  import { clearCache } from '../loader.svelte.ts';
  import { navigate } from '../router.svelte.ts';
  import { session } from '../session.svelte.ts';
  import Dialog from './Dialog.svelte';
  import Field from './Field.svelte';
  import Note from './Note.svelte';

  let { app, onchange }: { app: AppDetail; onchange: () => Promise<void> } = $props();
  const archived = $derived(app.status === 'archived');

  let busy = $state(false);
  let error = $state('');
  let asking = $state(false);
  let typed = $state('');

  async function run(action: () => Promise<void>) {
    if (busy) return;
    busy = true;
    error = '';
    try {
      await action();
    } catch (e) {
      error = errorText(e);
    } finally {
      busy = false;
    }
  }

  const toggle = () =>
    run(async () => {
      await (archived ? restoreApp(app.code) : archiveApp(app.code));
      clearCache();
      await onchange();
    });

  const remove = (e: SubmitEvent) => {
    e.preventDefault();
    run(async () => {
      await deleteApp(app.code, typed);
      clearCache();
      asking = false;
      navigate('/settings/apps');
      await session.refresh();
    });
  };
</script>

<div class="group narrow" style="gap: 20px">
  {#if error && !asking}<Note kind="bad">{error}</Note>{/if}
  <div class="card" style="border-color: #e8d9b8">
    <div class="row between nowrap" style="gap: 20px">
      <div style="display: flex; flex-direction: column; gap: 6px">
        <h2>{archived ? 'Restore app' : 'Archive app'}</h2>
        <p class="sub">
          {archived
            ? 'Shows the app in reports again and syncs the events it missed.'
            : 'Stops syncing and hides the app from reports. All data is kept and you can restore it any time.'}
        </p>
      </div>
      <button class="btn" type="button" disabled={busy} onclick={toggle}
        >{archived ? 'Restore app' : 'Archive app'}</button
      >
    </div>
  </div>
  <div class="card" style="border-color: #e8b4ae">
    <div class="row between nowrap" style="gap: 20px">
      <div style="display: flex; flex-direction: column; gap: 6px">
        <h2 style="color: #a12c22">Delete app permanently</h2>
        <p class="sub">
          Deletes all events, shops, charge names, config versions and keys of this app. This can’t be
          undone.{archived ? '' : ' Archive the app first.'}
        </p>
      </div>
      <button
        class="btn dg"
        type="button"
        disabled={!archived || busy}
        onclick={() => {
          typed = '';
          error = '';
          asking = true;
        }}>Delete…</button
      >
    </div>
  </div>
</div>

{#if asking}
  <Dialog title="Delete {app.config.name}?" onclose={() => (asking = false)}>
    <form style="display: contents" onsubmit={remove}>
      <p class="sub" style="color: #1b1b18">
        This permanently deletes all events, shops, charge names, config versions and keys of
        <b>{app.code}</b>. Reports for this app can’t be recovered.
      </p>
      <Field
        label="Type {app.code} to confirm"
        mono
        bind:value={typed}
        error={error || undefined}
        data-autofocus
      />
      <div class="row end">
        <button class="btn" type="button" onclick={() => (asking = false)}>Cancel</button>
        <button class="btn d" disabled={busy || typed !== app.code}>Delete permanently</button>
      </div>
    </form>
  </Dialog>
{/if}
