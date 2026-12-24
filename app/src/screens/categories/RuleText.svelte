<!-- What a rule fits, in words: the payee, account number or text stands out. -->
<script lang="ts">
  import type { CategoryKind, RuleConditions } from '../../lib/api/client';
  import { conditionTexts } from '../../lib/category-rules';

  let {
    when,
    kind,
    accounts,
    offered = false,
  }: {
    when: RuleConditions;
    /** Of the category it sets. */
    kind: CategoryKind;
    accounts: readonly { id: string; name: string }[];
    /** Inside a sentence about the payments. */
    offered?: boolean;
  } = $props();

  /** The conditions one after the other, with what goes between them. */
  const pieces = $derived(
    conditionTexts(when, kind, accounts, offered).flatMap((said, i) =>
      i === 0 ? said : [{ text: offered ? ', ' : ' · ', strong: false }, ...said],
    ),
  );
</script>

{#each pieces as { text, strong }, i (i)}{#if strong}<b>{text}</b>{:else}{text}{/if}{/each}
