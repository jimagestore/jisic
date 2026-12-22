<script lang="ts">
  import type { SecretInfo } from '../api.ts';
  let { secret, prefix }: { secret: SecretInfo; prefix: string } = $props();
  const LOOK = {
    db: ['b-ok', 'DB'],
    env: ['b-warn', 'env'],
    missing: ['b-bad', 'Missing'],
  } as const;
  const [look, text] = $derived(LOOK[secret.source]);
</script>

<span class="badge {look}">{prefix} · {text}</span>
