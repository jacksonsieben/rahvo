<!--
  The privacy policy and the terms of use: public, read without signing in.
  Their text is in the messages, one block per line: "## " starts a heading,
  "- " an item of a list.
-->
<script lang="ts">
  import { t } from '../lib/i18n/index.svelte';
  import { navigate } from '../lib/router.svelte';
  import Logo from '../lib/ui/Logo.svelte';

  let { page }: { page: 'privacy' | 'terms' } = $props();

  type Block = { kind: 'h' | 'p'; text: string } | { kind: 'ul'; items: string[] };

  const blocks = $derived.by(() => {
    const out: Block[] = [];
    for (const line of t(page === 'privacy' ? 'legal.privacy_body' : 'legal.terms_body').split(
      '\n',
    )) {
      if (line.startsWith('## ')) out.push({ kind: 'h', text: line.slice(3) });
      else if (line.startsWith('- ')) {
        const last = out.at(-1);
        if (last?.kind === 'ul') last.items.push(line.slice(2));
        else out.push({ kind: 'ul', items: [line.slice(2)] });
      } else out.push({ kind: 'p', text: line });
    }
    return out;
  });
</script>

<main class="auth legal">
  <article class="auth__box legal__box">
    <div class="auth__head">
      <Logo big />
      <h1>{t(page === 'privacy' ? 'legal.privacy' : 'legal.terms')}</h1>
    </div>
    {#each blocks as block, i (i)}
      {#if block.kind === 'h'}
        <h2>{block.text}</h2>
      {:else if block.kind === 'ul'}
        <ul>
          {#each block.items as item, j (j)}<li>{item}</li>{/each}
        </ul>
      {:else}
        <p>{block.text}</p>
      {/if}
    {/each}
    <p class="legal__updated">{t('legal.updated')}</p>
    <div class="auth__foot stack-sm">
      <p>
        <a
          href={page === 'privacy' ? '/terms' : '/privacy'}
          onclick={(e) => navigate(e, page === 'privacy' ? '/terms' : '/privacy')}
        >
          {t(page === 'privacy' ? 'legal.terms' : 'legal.privacy')}
        </a>
        ·
        <a href="/" onclick={(e) => navigate(e, '/')}>{t('legal.back')}</a>
      </p>
    </div>
  </article>
</main>
