<!-- Choose what to print and how often, and print. With a list, every row to
     print is shown as a picture, and one wrong row stops the whole print. -->
<script lang="ts">
  import SettingsIcon from '@lucide/svelte/icons/settings';
  import { onDestroy } from 'svelte';
  import { printerNames, printLabels } from '$lib/backend';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import * as Select from '$lib/components/ui/select';
  import { editor } from '$lib/editor.svelte';
  import { files } from '$lib/files.svelte';
  import { list } from '$lib/list.svelte';
  import { chosenRows, labelOrder, wholeNumber, type Choices } from '$lib/print-order';
  import { texts } from '$lib/texts';
  import IconButton from './IconButton.svelte';
  import PrintChoices from './PrintChoices.svelte';
  import PrintedDialog from './PrintedDialog.svelte';
  import PrinterSettingsDialog from './PrinterSettingsDialog.svelte';
  import PrinterStatus from './PrinterStatus.svelte';
  import PrintPreview from './PrintPreview.svelte';

  /** Where the last used printer is remembered. */
  const REMEMBERED = 'printer';
  /** How long "Sent" stays before the dialog closes, in milliseconds. */
  const CLOSE_AFTER = 1500;
  /** Enough for a big order of several rolls; more is a mistake. */
  const MOST_LABELS = 9999;

  /** Not set while they are being looked for. */
  let printers = $state<string[]>();
  let printer = $state('');
  let error = $state('');
  /** The printer that got the labels. Empty until they are sent. */
  let sentTo = $state('');
  /** Set if the labels were printed but are not in the log: why not. */
  let notLogged = $state('');
  /** The two dialogs that open over this one. */
  let showPrinted = $state(false);
  let showSettings = $state(false);
  let form = $state<HTMLFormElement>();

  async function findPrinters() {
    printers = undefined;
    error = '';
    try {
      const found = await printerNames();
      const last = localStorage.getItem(REMEMBERED);
      printer = found.find((name) => name === last) ?? found[0] ?? '';
      printers = found;
    } catch (message) {
      printers = [];
      error = String(message);
    }
  }
  findPrinters();

  // A list with a column "copies" says itself how often each row is printed.
  const copiesColumn = list.hasList && list.values?.names.includes('copies') ? 'copies' : '';
  // Without a list only `fixed`, the number of copies, can be changed.
  let choices = $state<Choices>({
    which: 'all',
    typed: '',
    parity: 'all',
    source: copiesColumn ? 'column' : 'fixed',
    column: copiesColumn,
    fixed: texts.number(1),
    together: true,
    lastFirst: false,
  });

  /** Without a list there is one row. */
  const count = $derived(list.values?.rows.length ?? 0);
  /** The chosen rows. Not set if the typed rows are wrong. */
  const rows = $derived(
    chosenRows(choices.which, choices.parity, {
      count,
      current: list.current,
      ticked: list.ticked,
      typed: choices.typed,
    }),
  );

  const fixedNumber = $derived(wholeNumber(choices.fixed) ?? 0);
  const fixedIsWrong = $derived(
    choices.source === 'fixed' && (fixedNumber < 1 || fixedNumber > MOST_LABELS),
  );

  /** Not set for a cell that is not a whole number. */
  function copiesOf(row: number): number | undefined {
    if (choices.source === 'fixed') return fixedIsWrong ? 0 : fixedNumber;
    const cell = list.values!.rows[row][list.values!.names.indexOf(choices.column)];
    return cell && !cell.error ? wholeNumber(cell.plain) : undefined;
  }

  /** The chosen rows without those that have 0 copies. While the number for all
      is wrong, every chosen row stays in sight. */
  const printed = $derived(rows?.filter((row) => fixedIsWrong || copiesOf(row) !== 0) ?? []);
  const badCopies = $derived(new Set(printed.filter((row) => copiesOf(row) === undefined)));
  const total = $derived(printed.reduce((sum, row) => sum + (copiesOf(row) ?? 0), 0));
  /** The rows that cannot be drawn. */
  const broken = $derived(printed.filter((row) => list.colour(row) === 'red'));
  const checking = $derived(
    list.checking || !printed.every((row) => list.problems[row] !== undefined),
  );
  /** Without a list: why the label cannot be drawn. */
  const problem = $derived(
    list.hasList ? undefined : list.problems[0]?.find((found) => found.kind === 'broken'),
  );

  const blocked = $derived(
    !printer ||
      rows === undefined ||
      checking ||
      broken.length > 0 ||
      badCopies.size > 0 ||
      fixedIsWrong ||
      total === 0 ||
      total > MOST_LABELS ||
      files.busy ||
      sentTo !== '',
  );
  const buttonText = $derived(total > 0 ? texts.print.printLabels(total) : texts.print.print);

  const close = () => (files.printDialogOpen = false);
  let closing: ReturnType<typeof setTimeout>;
  onDestroy(() => clearTimeout(closing));

  /** The focus goes into the form and not to the button in the heading, so
      that Enter still prints. */
  function focusForm(event: Event) {
    event.preventDefault();
    form!.querySelector<HTMLElement>('input, button')!.focus();
  }

  function showRow(row: number) {
    list.current = row;
    list.full = false;
    close();
  }

  function print(event: SubmitEvent) {
    event.preventDefault();
    if (blocked) return;
    const { together, lastFirst } = choices;
    const labels = labelOrder(printed, (row) => copiesOf(row)!, together, lastFirst);
    files.run(async () => {
      error = '';
      try {
        // Another program can have changed the list since this dialog opened.
        if (!(await files.listUnchanged())) return;
        const reason = await printLabels(editor.label, list.values!, labels, printer, editor.path);
        localStorage.setItem(REMEMBERED, printer);
        sentTo = printer;
        // A reason has to be read, so then the dialog stays.
        if (reason) notLogged = reason;
        // Not while one of the dialogs over this one is open.
        else closing = setTimeout(() => !showPrinted && !showSettings && close(), CLOSE_AFTER);
      } catch (message) {
        error = String(message);
      }
    });
  }
</script>

<!-- `spacing` keeps it clear of the edge, and of the button that closes the dialog. -->
{#snippet heading(spacing: string)}
  <Dialog.Header class={['flex-row items-center justify-between', spacing]}>
    <Dialog.Title>{texts.print.title}</Dialog.Title>
    <Button variant="ghost" size="sm" class="-my-1.5" onclick={() => (showPrinted = true)}>
      {texts.print.printedSoFar}
    </Button>
  </Dialog.Header>
{/snippet}

{#snippet printerChoice()}
  {#if printers === undefined}
    <p class="text-muted-foreground">{texts.print.looking}</p>
  {:else if printers.length === 0}
    <div class="flex items-center justify-between gap-2">
      <p>{texts.print.noPrinter}</p>
      <Button variant="outline" onclick={findPrinters}>{texts.print.lookAgain}</Button>
    </div>
  {:else}
    <!-- `min-w-0`: a long printer name is cut short and does not push the gear out. -->
    <div class="grid min-w-0 grid-cols-1 gap-1.5">
      <span class="text-muted-foreground text-xs">{texts.print.printer}</span>
      <div class="flex items-center gap-1">
        <Select.Root type="single" bind:value={printer}>
          <Select.Trigger class="min-w-0 flex-1" aria-label={texts.print.printer}>
            <span class="truncate">{printer}</span>
          </Select.Trigger>
          <Select.Content>
            {#each printers as name (name)}
              <Select.Item value={name} label={name} />
            {/each}
          </Select.Content>
        </Select.Root>
        <IconButton tooltip={texts.printer.title(printer)} onclick={() => (showSettings = true)}>
          <SettingsIcon />
        </IconButton>
      </div>
      <PrinterStatus {printer} />
    </div>
  {/if}
{/snippet}

<!-- Why Print is off, what went wrong, or that it was sent. -->
{#snippet messages()}
  {#if problem}
    <p class="text-destructive">
      {texts.print.fixFirst}
      {texts.objectError(editor.label.objects[problem.object].type, problem.message)}
    </p>
  {:else if fixedIsWrong}
    <p class="text-destructive">{texts.print.wrongCopies}</p>
  {:else if list.hasList}
    {#if rows === undefined}
      <p class="text-destructive">{texts.print.wrongRows(count)}</p>
    {:else if checking}
      <p class="text-muted-foreground" role="status">
        {texts.print.checking(list.checked, count)}
      </p>
    {:else if broken.length > 0}
      <p class="text-destructive">
        {texts.print.mustFix(texts.print.rowNames(broken.map((row) => row + 1)))}
      </p>
    {:else if badCopies.size > 0}
      <p class="text-destructive">{texts.print.badCopies([...badCopies][0] + 1)}</p>
    {:else if total > MOST_LABELS}
      <p class="text-destructive">{texts.print.tooMany}</p>
    {/if}
  {/if}
  {#if error}
    <p role="alert" class="text-destructive wrap-anywhere select-text">{texts.message(error)}</p>
  {/if}
  {#if sentTo}
    <p role="status" class="wrap-anywhere">{texts.print.sent(sentTo)}</p>
  {/if}
  {#if notLogged}
    <p role="alert" class="text-destructive wrap-anywhere select-text">
      {texts.print.notLogged}
      {texts.message(notLogged)}
    </p>
  {/if}
{/snippet}

<!-- While it prints, the dialog stays, so that an error is not lost. -->
<Dialog.Root bind:open={() => true, (open) => !open && !files.busy && close()}>
  <Dialog.Content
    class={list.hasList
      ? 'flex h-[calc(100vh-3rem)] gap-0 overflow-hidden p-0 sm:max-w-[min(84rem,calc(100vw-3rem))]'
      : 'grid-cols-1'}
    onOpenAutoFocus={focusForm}
  >
    <!-- With a list: the choices beside the pictures of the chosen rows. -->
    {#if list.hasList}
      <div class="flex w-80 shrink-0 flex-col border-e">
        {@render heading('p-4 pb-0')}
        <form bind:this={form} class="flex min-h-0 flex-1 flex-col" onsubmit={print}>
          <div class="grid min-h-0 flex-1 grid-cols-1 content-start gap-4 overflow-y-auto p-4">
            {@render printerChoice()}
            <PrintChoices bind:choices {count} />
          </div>
          <div class="grid gap-2 border-t p-4">
            <p class="text-muted-foreground">
              {texts.print.summary(printed.length)}<strong class="text-foreground"
                >{texts.print.willBeUsed(total)}</strong
              >{texts.print.used}
            </p>
            {@render messages()}
            <Button type="submit" class="h-10 w-full" disabled={blocked}>{buttonText}</Button>
          </div>
        </form>
      </div>
      <PrintPreview rows={printed} {badCopies} onshow={showRow} />
    {:else}
      {@render heading('pe-8')}
      <form bind:this={form} class="grid min-w-0 grid-cols-1 gap-4" onsubmit={print}>
        {@render printerChoice()}
        <label class="grid gap-1.5">
          <span class="text-muted-foreground text-xs">{texts.print.copies}</span>
          <Input
            class="rtl:text-right"
            inputmode="numeric"
            dir="ltr"
            bind:value={choices.fixed}
          />
        </label>
        {@render messages()}
        <Dialog.Footer>
          <Button type="submit" disabled={blocked}>{buttonText}</Button>
        </Dialog.Footer>
      </form>
    {/if}
  </Dialog.Content>
</Dialog.Root>

{#if showPrinted}
  <PrintedDialog onclose={() => (showPrinted = false)} />
{/if}
{#if showSettings}
  <PrinterSettingsDialog {printer} onclose={() => (showSettings = false)} />
{/if}
