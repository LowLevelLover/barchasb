<!-- A design with its picture. A click puts it in the window. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import DeleteIcon from '@lucide/svelte/icons/trash-2';
  import { designPicture, openDesign, type Design } from '$lib/backend';
  import IconButton from '$lib/components/IconButton.svelte';
  import { files } from '$lib/files.svelte';
  import type { Label } from '$lib/label';
  import { texts } from '$lib/texts';
  import StartCard from './StartCard.svelte';

  /** The room for the picture on the card, in pixels: `h-28 w-40` in
      `StartCard.svelte`. Change both together. */
  const PICTURE_WIDTH = 160;
  const PICTURE_HEIGHT = 112;

  let { design, name, ondelete }: { design: Design; name: string; ondelete: () => void } = $props();

  let label = $state.raw<Label>();

  /** Opens the design and gives the address of its picture. */
  async function draw(): Promise<string> {
    const opened = await openDesign(design);
    label = opened;
    const { width_mm, height_mm } = opened;
    // The longer side as it is seen, in pixels of the screen.
    const scale = Math.min(PICTURE_WIDTH / width_mm, PICTURE_HEIGHT / height_mm);
    const pixels = Math.ceil(Math.max(width_mm, height_mm) * scale * window.devicePixelRatio);
    const png = await designPicture(opened, pixels);
    return URL.createObjectURL(new Blob([png], { type: 'image/png' }));
  }

  const picture = draw();
  // A design without a picture has nothing to free.
  onDestroy(() => picture.then(URL.revokeObjectURL, () => {}));
</script>

<div class="relative">
  <StartCard {name} labelSize={label} onclick={() => label && files.useDesign(label)}>
    {#await picture then url}
      <img class="size-full object-contain" src={url} alt="" />
    {:catch message}
      <p
        role="alert"
        class="text-destructive size-full overflow-y-auto p-1 pt-8 text-xs whitespace-normal wrap-anywhere"
      >
        {texts.message(String(message))}
      </p>
    {/await}
  </StartCard>
  {#if design.own}
    <IconButton
      tooltip={texts.newLabel.deleteDesign(design.name)}
      variant="secondary"
      size="icon-sm"
      class="absolute end-1 top-1"
      onclick={ondelete}
    >
      <DeleteIcon />
    </IconButton>
  {/if}
</div>
