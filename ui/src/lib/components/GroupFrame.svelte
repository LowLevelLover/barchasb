<!-- The frame around a selected group, which shows that it is one. -->
<script lang="ts">
  import { around } from '$lib/geometry';
  import type { LabelObject } from '$lib/label';
  import { glide } from '$lib/motion.svelte';
  import { pixelBox } from '$lib/view.svelte';

  let {
    objects,
    scale,
    drag,
  }: {
    /** All objects of the group. */
    objects: LabelObject[];
    /** Pixels per millimetre. */
    scale: number;
    /** The CSS transform of a group that is being dragged, else not set. */
    drag: string | undefined;
  } = $props();

  const whole = $derived({ ...around(objects), id: objects[0].id });
  const box = $derived(pixelBox(whole, scale));
</script>

<div
  data-group
  class="outline-selection pointer-events-none absolute top-0 left-0 outline-1 outline-offset-4 outline-dashed will-change-transform"
  style:width="{box.width}px"
  style:height="{box.height}px"
  style:translate="{box.x}px {box.y}px"
  style:transform={drag}
  {@attach glide(() => whole)}
></div>
