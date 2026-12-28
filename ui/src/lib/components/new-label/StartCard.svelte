<!-- One thing to start a new label from: its picture, its name and its size. -->
<script lang="ts">
  import { Button, type ButtonProps } from '$lib/components/ui/button';
  import type { Size } from '$lib/label';
  import { texts } from '$lib/texts';

  let {
    name,
    labelSize,
    children,
    ...rest
  }: ButtonProps & {
    name: string;
    /** Not set while a design is being opened, or if it cannot be opened. */
    labelSize?: Size;
  } = $props();
</script>

<Button variant="outline" class="h-auto w-44 flex-col gap-1 p-2" {...rest}>
  <span class="flex h-28 w-40 items-center justify-center rounded-md bg-white">
    {@render children?.()}
  </span>
  <span class="w-full truncate" dir="auto" title={name}>{name}</span>
  <!-- Without a size the line stays, so that all cards are equally high. -->
  <span class="text-muted-foreground h-4 text-xs" dir="ltr">
    {labelSize && texts.newLabel.size(labelSize.width_mm, labelSize.height_mm)}
  </span>
</Button>
