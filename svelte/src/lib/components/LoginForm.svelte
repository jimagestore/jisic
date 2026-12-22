<script lang="ts">
  import { ApiError, type Scope, errorText, login, setup } from '../api.ts';
  import { plural } from '../format.ts';
  import { session } from '../session.svelte.ts';
  import Field from './Field.svelte';
  import Note from './Note.svelte';

  let { scope }: { scope: Scope } = $props();

  const firstRun = $derived(session.status?.has_password === false);
  let code = $state('');
  let password = $state('');
  let confirm = $state('');
  let errors = $state<Record<string, string>>({});
  let failure = $state('');
  let busy = $state(false);
  /** Seconds left before the next attempt. */
  let wait = $state(0);

  $effect(() => {
    if (wait <= 0) return;
    const timer = setTimeout(() => (wait -= 1), 1000);
    return () => clearTimeout(timer);
  });

  async function submit(e: SubmitEvent) {
    e.preventDefault();
    if (busy || wait > 0) return;
    errors = {};
    failure = '';
    if (firstRun && password !== confirm) {
      errors = { confirm: 'The passwords are not the same.' };
      return;
    }
    busy = true;
    try {
      await (firstRun ? setup(code, password) : login(scope, password));
      await session.reload();
    } catch (e) {
      if (e instanceof ApiError && e.status === 429) wait = e.retryAfter;
      else if (e instanceof ApiError && Object.keys(e.fields).length) errors = e.fields;
      else failure = errorText(e);
      if (e instanceof ApiError && e.status === 409) session.reload();
    } finally {
      busy = false;
    }
  }
</script>

<svelte:head><title>{firstRun ? 'Set up' : 'Sign in'} · Jisic</title></svelte:head>

<div class="center">
  <form class="card" onsubmit={submit}>
    <div class="row" style="gap: 10px">
      <img src="/logo.png" alt="" width="36" height="36" />
      <span class="jisic">Jisic</span>
    </div>
    <div style="display: flex; flex-direction: column; gap: 6px">
      <h1 style="font-size: 22px">
        {firstRun ? 'Set up Jisic' : scope === 'report' ? 'Sign in to reports' : 'Sign in to Settings'}
      </h1>
      <p class="sub">
        {#if firstRun}
          No password yet. Set the Settings password to finish setup.
        {:else if scope === 'report'}
          {session.status?.has_report_password
            ? 'Enter the Report password. The Settings password also works.'
            : 'Enter the Settings password. No Report password is set yet.'}
        {:else}
          Settings manage apps, keys and passwords.
        {/if}
      </p>
    </div>
    {#if wait > 0}
      <Note kind="bad"
        >Too many attempts. Try again in {wait > 60
          ? plural(Math.ceil(wait / 60), 'minute')
          : plural(wait, 'second')}.</Note
      >
    {:else if failure}
      <Note kind="bad">{failure}</Note>
    {:else if session.expired}
      <Note kind="info"
        >You were signed out after 30 minutes of inactivity. Sign in again to continue.</Note
      >
    {/if}
    {#if firstRun}
      <Field
        label="Setup code"
        mono
        bind:value={code}
        error={errors.setup_code}
        help="One-time code printed in the server log on first start."
        disabled={wait > 0}
        required
      />
    {/if}
    <!-- One field for both forms, so a password manager can fill it. -->
    <Field
      label={firstRun ? 'New Settings password' : scope === 'report' ? 'Password' : 'Settings password'}
      type="password"
      bind:value={password}
      error={errors.password}
      help={firstRun ? 'At least 12 characters.' : undefined}
      autocomplete={firstRun ? 'new-password' : 'current-password'}
      disabled={wait > 0}
      required
    />
    {#if firstRun}
      <Field
        label="Confirm password"
        type="password"
        bind:value={confirm}
        error={errors.confirm}
        autocomplete="new-password"
        disabled={wait > 0}
        required
      />
    {/if}
    <button class="btn p" type="submit" disabled={busy || wait > 0} style="justify-content: center">
      {firstRun ? 'Set password' : 'Sign in'}
    </button>
    {#if scope === 'settings' && session.status?.report}
      <a href="/" style="align-self: center; font-size: 13px">Back to reports</a>
    {/if}
  </form>
</div>

<style>
  .center {
    display: flex;
    align-items: center;
    justify-content: center;
    min-height: 100vh;
    padding: 40px 16px;
  }
  form {
    width: min(400px, 100%);
    padding: 32px;
    gap: 20px;
    box-shadow: 0 1px 2px rgba(0, 0, 0, 0.04);
  }
  .jisic {
    font-size: 16px;
    font-weight: 700;
    letter-spacing: 0.08em;
    text-transform: uppercase;
  }
</style>
