<!-- What the print system says about a printer, asked again and again. It is
     only a hint: it can be old, and it never stops a print. -->
<script lang="ts">
  import { printerState, type PrinterState } from '$lib/backend';
  import { texts } from '$lib/texts';

  /** The pause between an answer and the next question, in milliseconds. */
  const ASK_AGAIN_AFTER = 5000;

  let { printer }: { printer: string } = $props();

  /** Not set while nothing is known. */
  let answer = $state<PrinterState | null>(null);

  $effect(() => {
    const name = printer;
    let wanted = true;
    let timer: ReturnType<typeof setTimeout>;
    async function ask() {
      const found = await printerState(name);
      // Another printer may have been chosen in the meantime.
      if (!wanted) return;
      answer = found;
      timer = setTimeout(ask, ASK_AGAIN_AFTER);
    }
    answer = null;
    ask();
    return () => {
      wanted = false;
      clearTimeout(timer);
    };
  });

  const wrong = $derived(answer?.status === 'stopped' || Boolean(answer?.alerts.length));
  const words = $derived(
    answer
      ? [
          texts.print.statuses[answer.status],
          ...answer.alerts.map((alert) => texts.print.alerts[alert] ?? alert),
        ].join(' · ')
      : '',
  );
</script>

<!-- As high while nothing is known, so that Print does not move. -->
<p class="text-muted-foreground min-h-4 text-xs">
  {#if answer}
    {texts.print.reports}
    <span class={[wrong && 'bg-warn text-warn-foreground rounded-md px-2 py-0.5']}>{words}</span>
  {/if}
</p>
