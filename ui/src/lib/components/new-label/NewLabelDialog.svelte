<!-- The window for a new label: the sizes on one side, the designs on the other. -->
<script lang="ts">
  import DeleteIcon from '@lucide/svelte/icons/trash-2';
  import { deleteDesign, designs, type Design } from '$lib/backend';
  import IconButton from '$lib/components/IconButton.svelte';
  import NumberField from '$lib/components/settings/NumberField.svelte';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { files, leaveField } from '$lib/files.svelte';
  import { keepInside } from '$lib/geometry';
  import { language } from '$lib/language.svelte';
  import { emptyLabel, type Size } from '$lib/label';
  import { COMMON, deleteSize, lastSize, ownSizes, sizeOf } from '$lib/sizes';
  import { texts } from '$lib/texts';
  import DeleteDesignDialog from './DeleteDesignDialog.svelte';
  import DesignCard from './DesignCard.svelte';
  import StartCard from './StartCard.svelte';

  /** The size in the fields, for an empty label. */
  let size = $state(lastSize());
  let sizes = $state(ownSizes());
  let found = $state<Design[]>([]);
  /** The name of the design that the user is asked about. */
  let toDelete = $state<string>();
  let error = $state('');
  let form = $state<HTMLFormElement>();

  // Of the ready-made designs, only those in the language of the window.
  const shown = $derived(
    found.filter((design) => design.own || design.name.endsWith(`.${language.code}`)),
  );

  const designName = (design: Design) =>
    design.own ? design.name : texts.newLabel.designs[design.name.split('.')[0]];

  async function readDesigns() {
    try {
      found = await designs();
    } catch (message) {
      error = String(message);
    }
  }
  readDesigns();

  /** Takes a size into the fields, corrected as in the settings of the label. */
  function choose(chosen: Size) {
    const label = emptyLabel(chosen);
    keepInside(label);
    size = sizeOf(label);
  }

  /** For the buttons of the sizes. */
  function pick(chosen: Size) {
    // A number that is still being typed must not come after the chosen size.
    leaveField();
    choose(chosen);
    // Enter then makes the label.
    form!.querySelector<HTMLElement>('[type="submit"]')!.focus();
  }

  function removeSize(name: string) {
    deleteSize(name);
    sizes = ownSizes();
  }

  async function removeDesign(name: string) {
    toDelete = undefined;
    error = '';
    try {
      await deleteDesign(name);
      found = await designs();
    } catch (message) {
      error = String(message);
    }
  }

  function create(event: SubmitEvent) {
    event.preventDefault();
    // A number that is still being typed is taken first.
    leaveField();
    files.newLabel(size);
  }

  /** A number field keeps Enter for itself, so it is sent on to the form here. */
  function submitOnEnter(event: KeyboardEvent) {
    if (event.key !== 'Enter') return;
    // Else the key would also press the button that gets the focus next.
    event.preventDefault();
    form!.requestSubmit();
  }

  function focusWidth(event: Event) {
    event.preventDefault();
    const width = form!.querySelector('input')!;
    width.focus();
    width.select();
  }
</script>

<!-- While a design is being opened, the dialog stays. -->
<Dialog.Root bind:open={() => true, (open) => !open && !files.busy && (files.newLabelOpen = false)}>
  <Dialog.Content
    class="flex h-[calc(100vh-3rem)] gap-0 overflow-hidden p-0 sm:max-w-[min(70rem,calc(100vw-3rem))]"
    onOpenAutoFocus={focusWidth}
  >
    <form bind:this={form} class="flex min-h-0 min-w-0 flex-1" onsubmit={create}>
      <div class="flex w-72 shrink-0 flex-col border-e">
        <Dialog.Header class="p-4 pb-0">
          <Dialog.Title>{texts.newLabel.title}</Dialog.Title>
        </Dialog.Header>

        <div class="grid min-h-0 flex-1 grid-cols-1 content-start gap-4 overflow-y-auto p-4">
          {#if sizes.length > 0}
            <div class="grid grid-cols-1 gap-1.5">
              <h3 class="text-muted-foreground text-xs">{texts.newLabel.ownSizes}</h3>
              {#each sizes as own (own.name)}
                <div class="flex items-center gap-1">
                  <Button
                    variant="outline"
                    class="min-w-0 flex-1 justify-between"
                    onclick={() => pick(own)}
                  >
                    <span class="truncate" dir="auto" title={own.name}>{own.name}</span>
                    <span class="text-muted-foreground" dir="ltr">
                      {texts.newLabel.size(own.width_mm, own.height_mm)}
                    </span>
                  </Button>
                  <IconButton
                    tooltip={texts.newLabel.deleteSize(own.name)}
                    onclick={() => removeSize(own.name)}
                  >
                    <DeleteIcon />
                  </IconButton>
                </div>
              {/each}
            </div>
          {/if}
          <div class="grid gap-1.5">
            <h3 class="text-muted-foreground text-xs">{texts.newLabel.commonSizes}</h3>
            <div class="grid grid-cols-2 gap-1.5">
              {#each COMMON as common (common)}
                <Button variant="outline" dir="ltr" onclick={() => pick(common)}>
                  {texts.newLabel.size(common.width_mm, common.height_mm)}
                </Button>
              {/each}
            </div>
          </div>
        </div>

        <div class="grid gap-2 border-t p-4">
          <!-- svelte-ignore a11y_no_noninteractive_element_interactions (only for Enter) -->
          <div class="grid grid-cols-2 items-end gap-2" role="group" onkeydown={submitOnEnter}>
            <!-- Another width or height is another size, which is not turned. -->
            <NumberField
              label={texts.settings.width}
              value={size.width_mm}
              onchange={(number) => choose({ ...size, width_mm: number, rotation: undefined })}
            />
            <NumberField
              label={texts.settings.height}
              value={size.height_mm}
              onchange={(number) => choose({ ...size, height_mm: number, rotation: undefined })}
            />
            <NumberField
              label={texts.settings.gap}
              value={size.gap_mm}
              onchange={(number) => choose({ ...size, gap_mm: number })}
            />
          </div>
          <p class="text-muted-foreground text-xs">{texts.newLabel.measure}</p>
        </div>
      </div>

      <!-- The room at the top is for the button that closes the dialog. It does
           not scroll, so the button never lies over a card. -->
      <div class="bg-muted flex min-w-0 flex-1 flex-col pt-11">
        <div class="min-h-0 flex-1 overflow-y-auto p-4 pt-1">
          {#if error}
            <p role="alert" class="text-destructive mb-4 wrap-anywhere select-text">
              {texts.message(error)}
            </p>
          {/if}
          <div class="grid grid-cols-[repeat(auto-fill,11rem)] justify-center gap-4">
            <StartCard type="submit" name={texts.newLabel.empty} labelSize={size}>
              <svg
                class="size-full overflow-visible"
                viewBox="0 0 {size.width_mm} {size.height_mm}"
                aria-hidden="true"
              >
                <rect
                  class="fill-white stroke-neutral-400"
                  width={size.width_mm}
                  height={size.height_mm}
                  vector-effect="non-scaling-stroke"
                />
              </svg>
            </StartCard>
            {#each shown as design (`${design.own} ${design.name}`)}
              <DesignCard {design} name={designName(design)} ondelete={() => (toDelete = design.name)} />
            {/each}
          </div>
        </div>
      </div>
    </form>
  </Dialog.Content>
</Dialog.Root>

{#if toDelete !== undefined}
  <DeleteDesignDialog
    name={toDelete}
    onclose={() => (toDelete = undefined)}
    ondelete={() => removeDesign(toDelete!)}
  />
{/if}
