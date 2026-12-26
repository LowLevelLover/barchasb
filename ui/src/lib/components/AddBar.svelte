<!-- The tools that add objects: big buttons with the names. -->
<script lang="ts">
  import BarcodeIcon from '@lucide/svelte/icons/barcode';
  import CircleIcon from '@lucide/svelte/icons/circle';
  import MoreIcon from '@lucide/svelte/icons/ellipsis';
  import ImageIcon from '@lucide/svelte/icons/image';
  import LineIcon from '@lucide/svelte/icons/minus';
  import QrIcon from '@lucide/svelte/icons/qr-code';
  import EanIcon from '@lucide/svelte/icons/scan-barcode';
  import RectangleIcon from '@lucide/svelte/icons/square';
  import TextIcon from '@lucide/svelte/icons/type';
  import { DropdownMenu } from 'bits-ui';
  import type { Picture } from '$lib/backend';
  import { Button, type ButtonProps } from '$lib/components/ui/button';
  import { editor } from '$lib/editor.svelte';
  import { files, leaveField } from '$lib/files.svelte';
  import { align, round } from '$lib/geometry';
  import {
    KIND_GROUPS,
    KIND_NAMES,
    newObject,
    SAMPLES,
    type Kind,
    type ObjectType,
  } from '$lib/label';
  import { texts } from '$lib/texts';

  /** A new picture is at most this wide and high. */
  const PICTURE_MM = 30;

  const tools: { type: ObjectType; Icon: typeof TextIcon }[] = [
    { type: 'text', Icon: TextIcon },
    { type: 'code128', Icon: BarcodeIcon },
    { type: 'qr', Icon: QrIcon },
    { type: 'ean13', Icon: EanIcon },
    { type: 'barcode', Icon: MoreIcon },
    { type: 'rectangle', Icon: RectangleIcon },
    { type: 'ellipse', Icon: CircleIcon },
    { type: 'line', Icon: LineIcon },
    { type: 'image', Icon: ImageIcon },
  ];

  function add(type: ObjectType) {
    // The picture is read first, so a broken file adds nothing.
    if (type === 'image') {
      files.pickPicture(addPicture);
      return;
    }
    leaveField();
    editor.add(newObject(type, editor.label));
    if (type === 'text') editor.focusText = true;
  }

  /** Adds a barcode of the kind that was chosen in the menu. */
  function addCode(kind: Kind) {
    leaveField();
    const object = newObject('barcode', editor.label);
    Object.assign(object, { kind, data: SAMPLES[kind] });
    editor.add(object);
  }

  /** Adds an image object with the shape of the picture, which it keeps, in the
      middle. */
  function addPicture({ data, width, height }: Picture) {
    const { width_mm, height_mm } = editor.label;
    const scale = Math.min(
      Math.min(PICTURE_MM, width_mm) / width,
      Math.min(PICTURE_MM, height_mm) / height,
    );
    const object = newObject('image', editor.label);
    Object.assign(object, {
      data,
      width_mm: round(width * scale),
      height_mm: round(height * scale),
      lock_aspect: true,
    });
    align([object], 'centre', editor.label);
    align([object], 'middle', editor.label);
    editor.add(object);
  }
</script>

<nav class="bg-background flex min-h-0 flex-col gap-1 overflow-y-auto border-e p-1.5">
  {#each tools as { type, Icon } (type)}
    {#if type === 'barcode'}
      <!-- This button asks first which kind of barcode. -->
      <DropdownMenu.Root dir={texts.direction}>
        <DropdownMenu.Trigger>
          {#snippet child({ props })}
            {@render tool(type, Icon, props)}
          {/snippet}
        </DropdownMenu.Trigger>
        <DropdownMenu.Portal>
          <!-- It opens towards the label. The keys then act on the new object,
               not on the button. -->
          <DropdownMenu.Content
            side={texts.direction === 'rtl' ? 'left' : 'right'}
            sideOffset={4}
            class="data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-90 data-closed:zoom-out-95 data-[side=left]:slide-in-from-right-2 data-[side=right]:slide-in-from-left-2 snappy bg-popover text-popover-foreground ring-foreground/10 z-50 max-h-(--bits-dropdown-menu-content-available-height) min-w-36 origin-(--bits-dropdown-menu-content-transform-origin) overflow-y-auto rounded-lg shadow-md ring-1 outline-none"
            onCloseAutoFocus={(event) => event.preventDefault()}
          >
            {#each KIND_GROUPS as { group, kinds } (group)}
              <DropdownMenu.Group class="p-1">
                <DropdownMenu.GroupHeading class="text-muted-foreground px-1.5 py-1 text-xs">
                  {texts.settings.kinds[group]}
                </DropdownMenu.GroupHeading>
                {#each kinds as kind (kind)}
                  <DropdownMenu.Item
                    class="data-highlighted:bg-accent data-highlighted:text-accent-foreground cursor-default rounded-md px-1.5 py-1 text-sm outline-hidden select-none"
                    onSelect={() => addCode(kind)}
                  >
                    {KIND_NAMES[kind]}
                  </DropdownMenu.Item>
                {/each}
              </DropdownMenu.Group>
            {/each}
          </DropdownMenu.Content>
        </DropdownMenu.Portal>
      </DropdownMenu.Root>
    {:else}
      {@render tool(type, Icon, { onclick: () => add(type) })}
    {/if}
  {/each}
</nav>

{#snippet tool(type: ObjectType, Icon: typeof TextIcon, props: ButtonProps)}
  <Button
    variant="ghost"
    class="h-auto flex-col gap-1 px-0 py-2 text-xs"
    aria-label={texts.addBar(type)}
    {...props}
  >
    <Icon class="size-5" />
    {texts.objectNames[type]}
  </Button>
{/snippet}
