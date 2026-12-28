<!-- What was printed so far: the last lines of the log. -->
<script lang="ts">
  import { lastPrinted, type Printed } from '$lib/backend';
  import * as Dialog from '$lib/components/ui/dialog';
  import { language } from '$lib/language.svelte';
  import { texts } from '$lib/texts';

  let { onclose }: { onclose: () => void } = $props();

  /** Not set until the log is read. */
  let prints = $state<Printed[]>();
  let error = $state('');

  async function read() {
    try {
      prints = await lastPrinted();
    } catch (message) {
      error = String(message);
    }
  }
  read();

  /** The time as the log has it, and in Persian with the Persian date. */
  function shownTime(time: string): string {
    if (language.code === 'en') return time;
    const date = new Date(time.replace(' ', 'T'));
    return date.toLocaleString('fa-IR', { dateStyle: 'short', timeStyle: 'short' });
  }

  const fileName = (path: string) => path.split('/').pop() || texts.topBar.untitled;
  const shownRows = (rows: string) => rows.replace(/\d+/g, (row) => texts.number(Number(row)));
</script>

<Dialog.Root bind:open={() => true, (open) => !open && onclose()}>
  <Dialog.Content class="flex max-h-[calc(100vh-2rem)] flex-col sm:max-w-3xl">
    <Dialog.Header class="pe-8">
      <Dialog.Title>{texts.printed.title}</Dialog.Title>
      <Dialog.Description>{texts.printed.last}</Dialog.Description>
    </Dialog.Header>
    {#if error}
      <p role="alert" class="text-destructive wrap-anywhere select-text">{texts.message(error)}</p>
    {:else if prints?.length === 0}
      <p>{texts.printed.nothing}</p>
    {:else if prints}
      <div class="min-h-0 overflow-auto">
        <table class="w-full">
          <thead class="text-muted-foreground text-xs">
            <tr class="*:p-1.5 *:text-start *:font-normal">
              <th>{texts.printed.time}</th>
              <th>{texts.printed.printer}</th>
              <th>{texts.printed.label}</th>
              <th>{texts.printed.labels}</th>
              <th>{texts.printed.rows}</th>
            </tr>
          </thead>
          <tbody>
            {#each prints as line}
              <tr class="border-t *:p-1.5">
                <td class="whitespace-nowrap">{shownTime(line.time)}</td>
                <!-- A long name or list of rows is cut short; the whole one is in the tooltip. -->
                <td>
                  <div class="max-w-40 truncate rtl:text-right" dir="auto" title={line.printer}>
                    {line.printer}
                  </div>
                </td>
                <td>
                  <div class="max-w-48 truncate rtl:text-right" dir="auto" title={line.label}>
                    {fileName(line.label)}
                  </div>
                </td>
                <td>{texts.number(line.labels)}</td>
                <td>
                  <div
                    class="max-w-40 truncate rtl:text-right"
                    dir="ltr"
                    title={shownRows(line.rows)}
                  >
                    {shownRows(line.rows)}
                  </div>
                </td>
              </tr>
            {/each}
          </tbody>
        </table>
      </div>
    {/if}
  </Dialog.Content>
</Dialog.Root>
