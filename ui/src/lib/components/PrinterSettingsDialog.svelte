<!-- The settings of one printer: how dark and fast it prints, and a small shift. -->
<script lang="ts">
  import { printerSettings, savePrinterSettings, type PrinterSettings } from '$lib/backend';
  import NumberField from '$lib/components/settings/NumberField.svelte';
  import SliderField from '$lib/components/settings/SliderField.svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Switch } from '$lib/components/ui/switch';
  import { texts } from '$lib/texts';

  /** Where the two start when the printer no longer keeps its own. */
  const DARKNESS = 8;
  const SPEED = 3;

  let { printer, onclose }: { printer: string; onclose: () => void } = $props();

  /** Not set until the settings are read. */
  let draft = $state<PrinterSettings>();
  let error = $state('');

  async function read() {
    try {
      draft = await printerSettings(printer);
    } catch (message) {
      error = String(message);
    }
  }
  read();

  async function save(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    try {
      await savePrinterSettings(printer, draft!);
      onclose();
    } catch (message) {
      error = String(message);
    }
  }
</script>

<Dialog.Root bind:open={() => true, (open) => !open && onclose()}>
  <Dialog.Content class="max-h-[calc(100vh-2rem)] grid-cols-1 overflow-y-auto sm:max-w-md">
    <Dialog.Header class="pe-8">
      <Dialog.Title class="leading-snug wrap-anywhere">{texts.printer.title(printer)}</Dialog.Title>
    </Dialog.Header>
    <form class="grid gap-4" onsubmit={save}>
      {#if draft}
        <label class="flex items-center justify-between gap-2">
          {texts.printer.darknessAsIs}
          <Switch
            bind:checked={
              () => draft!.darkness === undefined,
              (asIs) => (draft!.darkness = asIs ? undefined : DARKNESS)
            }
          />
        </label>
        {#if draft.darkness !== undefined}
          <SliderField
            label={texts.printer.darkness}
            value={draft.darkness}
            min={0}
            max={15}
            step={1}
            onchange={(number) => (draft!.darkness = number)}
          />
        {/if}

        <label class="flex items-center justify-between gap-2">
          {texts.printer.speedAsIs}
          <Switch
            bind:checked={
              () => draft!.speed === undefined,
              (asIs) => (draft!.speed = asIs ? undefined : SPEED)
            }
          />
        </label>
        {#if draft.speed !== undefined}
          <NumberField
            label={texts.printer.speed}
            value={draft.speed}
            min={1}
            max={14}
            onchange={(number) => (draft!.speed = number)}
          />
        {/if}

        <div class="grid gap-1.5">
          <div class="grid grid-cols-2 gap-2">
            <NumberField
              label={texts.printer.shiftRight}
              value={draft.shift_x_mm}
              min={-10}
              max={10}
              onchange={(number) => (draft!.shift_x_mm = number)}
            />
            <NumberField
              label={texts.printer.shiftDown}
              value={draft.shift_y_mm}
              min={-10}
              max={10}
              onchange={(number) => (draft!.shift_y_mm = number)}
            />
          </div>
          <p class="text-muted-foreground text-xs">{texts.printer.shiftHint}</p>
        </div>
      {/if}

      {#if error}
        <p role="alert" class="text-destructive wrap-anywhere select-text">{texts.message(error)}</p>
      {/if}

      <!-- Without the settings there is nothing to save. -->
      {#if draft}
        <Dialog.Footer>
          <Button variant="outline" onclick={onclose}>{texts.printer.cancel}</Button>
          <Button type="submit">{texts.printer.save}</Button>
        </Dialog.Footer>
      {/if}
    </form>
  </Dialog.Content>
</Dialog.Root>
