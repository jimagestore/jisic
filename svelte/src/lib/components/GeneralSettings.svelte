<script lang="ts">
  import {
    ApiError, changePassword, errorText, getGeneral, saveGeneral, setReportPassword,
  } from '../api.ts';
  import { session } from '../session.svelte.ts';
  import Field from './Field.svelte';
  import Note from './Note.svelte';

  const CONFIRM = 'The passwords are not the same.';
  type Form = 'sync' | 'settings' | 'report';

  let interval = $state('');
  let version = $state('');
  let loaded = $state(false);
  let current = $state('');
  let next = $state('');
  let nextConfirm = $state('');
  let report = $state('');
  let reportConfirm = $state('');

  let errors = $state<Record<string, string>>({});
  let result = $state<{ form: Form; ok: boolean; text: string } | null>(null);
  let busy = $state(false);

  getGeneral().then(
    (g) => {
      interval = String(g.sync_interval_minutes);
      version = g.partner_api_version;
      loaded = true;
    },
    (e) => (result = { form: 'sync', ok: false, text: errorText(e) }),
  );

  async function run(e: SubmitEvent, form: Form, done: string, action: () => Promise<void>) {
    e.preventDefault();
    if (busy) return;
    busy = true;
    errors = {};
    result = null;
    try {
      await action();
      result = { form, ok: true, text: done };
    } catch (e) {
      if (e instanceof ApiError && e.status === 422) errors = e.fields;
      else if (e instanceof ApiError && e.status === 429)
        result = { form, ok: false, text: `Too many attempts. Try again in ${e.retryAfter} seconds.` };
      else result = { form, ok: false, text: errorText(e) };
    } finally {
      busy = false;
    }
  }

  const saveSync = (e: SubmitEvent) =>
    run(e, 'sync', 'Saved.', async () => {
      const minutes = Number(interval);
      if (!Number.isInteger(minutes) || minutes < 0) {
        const message = 'Enter a whole number.';
        throw new ApiError(422, '', { fields: [{ field: 'sync_interval_minutes', message }] });
      }
      await saveGeneral({ sync_interval_minutes: minutes, partner_api_version: version.trim() });
    });

  const savePassword = (e: SubmitEvent) =>
    run(e, 'settings', 'Password changed. Other Settings sessions were signed out.', async () => {
      if (next !== nextConfirm)
        throw new ApiError(422, '', { fields: [{ field: 'next_confirm', message: CONFIRM }] });
      await changePassword(current, next);
      current = next = nextConfirm = '';
    });

  const saveReport = (e: SubmitEvent) =>
    run(e, 'report', 'Report password set.', async () => {
      if (report !== reportConfirm)
        throw new ApiError(422, '', { fields: [{ field: 'report_confirm', message: CONFIRM }] });
      await setReportPassword(report);
      report = reportConfirm = '';
      await session.reload();
    });
</script>

{#snippet outcome(form: Form)}
  {#if result?.form === form}<Note kind={result.ok ? 'ok' : 'bad'}>{result.text}</Note>{/if}
{/snippet}

<div class="group narrow" style="gap: 20px">
  <form class="card" onsubmit={saveSync}>
    <h2>Sync</h2>
    <div class="grid2">
      <Field
        label="Sync every (minutes)"
        bind:value={interval}
        inputmode="numeric"
        error={errors.sync_interval_minutes}
        help="How often Jisic pulls new events and store-info."
        style="max-width: 160px"
        disabled={!loaded}
      />
      <Field
        label="Partner API version"
        mono
        bind:value={version}
        error={errors.partner_api_version}
        help="Shopify releases a new version every quarter."
        style="max-width: 200px"
        disabled={!loaded}
      />
    </div>
    {@render outcome('sync')}
    <div class="row end"><button class="btn p" disabled={busy || !loaded}>Save</button></div>
  </form>

  <form class="card" onsubmit={savePassword}>
    <h2>Settings password</h2>
    <div class="grid2">
      <Field
        label="Current password"
        type="password"
        autocomplete="current-password"
        bind:value={current}
        error={errors.old}
        required
      />
    </div>
    <div class="grid2">
      <Field
        label="New password"
        type="password"
        autocomplete="new-password"
        bind:value={next}
        error={errors.new}
        help="At least 12 characters."
        required
      />
      <Field
        label="Confirm new password"
        type="password"
        autocomplete="new-password"
        bind:value={nextConfirm}
        error={errors.next_confirm}
        required
      />
    </div>
    {@render outcome('settings')}
    <div class="row end"><button class="btn p" disabled={busy}>Change password</button></div>
  </form>

  <form class="card" onsubmit={saveReport}>
    <div class="row between">
      <h2>Report password</h2>
      {#if session.status?.has_report_password}
        <span class="badge b-ok">Set</span>
      {:else}
        <span class="badge b-mute">Not set</span>
      {/if}
    </div>
    {#if !session.status?.has_report_password}
      <Note
        >Until a Report password is set, Reports can only be opened with the Settings password.</Note
      >
    {/if}
    <div class="grid2">
      <Field
        label="New Report password"
        type="password"
        autocomplete="new-password"
        bind:value={report}
        error={errors.password}
        help="At least 12 characters."
        required
      />
      <Field
        label="Confirm"
        type="password"
        autocomplete="new-password"
        bind:value={reportConfirm}
        error={errors.report_confirm}
        required
      />
    </div>
    {@render outcome('report')}
    <div class="row end">
      <button class="btn p" disabled={busy}
        >{session.status?.has_report_password ? 'Change' : 'Set'} Report password</button
      >
    </div>
  </form>

  <div class="card">
    <div class="row between nowrap" style="gap: 20px">
      <div style="display: flex; flex-direction: column; gap: 6px">
        <h2>Session</h2>
        <p class="sub">
          You’re signed in to Settings. Sessions end after 30 minutes of inactivity.
        </p>
      </div>
      <button class="btn" type="button" onclick={() => session.signOut()}>Sign out</button>
    </div>
  </div>
</div>
