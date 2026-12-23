<script lang="ts">
  import { ApiError, createApp, errorText } from '../api.ts';
  import { emptyConfig } from '../config.ts';
  import { navigate } from '../router.svelte.ts';
  import { session } from '../session.svelte.ts';
  import AppInfoFields from './AppInfoFields.svelte';
  import Field from './Field.svelte';
  import Note from './Note.svelte';

  let code = $state('');
  let info = $state(emptyConfig());
  let token = $state('');
  let secret = $state('');
  let errors = $state<Record<string, string>>({});
  let failure = $state('');
  let busy = $state(false);

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    errors = {};
    failure = '';
    try {
      const app = await createApp(code.trim(), $state.snapshot(info), {
        partner_token: token,
        store_info_secret: secret,
      });
      await session.refresh();
      navigate(`/settings/apps/${app.code}`);
    } catch (e) {
      if (e instanceof ApiError && e.status === 422) errors = e.fields;
      failure = errorText(e);
    } finally {
      busy = false;
    }
  }
</script>

<nav class="crumb" aria-label="Breadcrumb">
  <a href="/settings/apps">Settings</a><span>/</span><a href="/settings/apps">Apps</a><span>/</span
  ><span>Add app</span>
</nav>
<h1>Add app</h1>
<form class="group narrow" style="gap: 20px" onsubmit={submit}>
  <div class="card">
    <h2>App</h2>
    <AppInfoFields bind:info bind:code {errors} />
  </div>
  <div class="card">
    <h2>Keys</h2>
    <p class="sub" style="margin-top: -8px">
      Jisic tests each key before saving. Saved keys are never shown again — only the last 4
      characters.
    </p>
    <div class="grid2">
      <Field
        label="Partner API token"
        type="password"
        reveal
        autocomplete="off"
        bind:value={token}
        error={errors.partner_token}
      />
      <Field
        label="Store-info shared secret"
        type="password"
        reveal
        autocomplete="off"
        bind:value={secret}
        error={errors.store_info_secret}
      />
    </div>
  </div>
  {#if failure}<Note kind="bad">{failure}</Note>{/if}
  <div class="row between">
    <span class="help" style="font-size: 13px"
      >After creating, Jisic starts syncing the app’s full event history. Add plans next.</span
    >
    <div class="row">
      <a class="btn" href="/settings/apps">Cancel</a>
      <button class="btn p" disabled={busy}>{busy ? 'Testing keys…' : 'Create app'}</button>
    </div>
  </div>
</form>
