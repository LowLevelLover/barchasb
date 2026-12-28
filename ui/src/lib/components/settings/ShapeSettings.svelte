<!-- The outline of a rectangle or an ellipse. -->
<script lang="ts">
  import type { EllipseObject, LabelObject, RectangleObject } from '$lib/label';
  import { texts } from '$lib/texts';
  import Choice from './Choice.svelte';
  import { changeObject } from './fields';
  import NumberField from './NumberField.svelte';

  let { object }: { object: LabelObject & (RectangleObject | EllipseObject) } = $props();

  const insides = [
    { value: 'see-through', name: texts.settings.seeThrough },
    { value: 'white', name: texts.settings.white },
    { value: 'black', name: texts.settings.black },
  ] as const;
  /** What the inside of the outline looks like. */
  const inside = $derived(
    object.filled ? 'black' : object.white_inside ? 'white' : 'see-through',
  );
</script>

<Choice
  label={texts.settings.inside}
  value={inside}
  options={insides}
  onchange={(chosen) =>
    changeObject(object, {
      filled: chosen === 'black',
      white_inside: chosen === 'white' || undefined,
    })}
/>

<div class="grid grid-cols-2 gap-2">
  <NumberField
    label={texts.settings.line}
    value={object.line_mm}
    min={0.1}
    onchange={(number) => changeObject(object, { line_mm: number })}
  />
  {#if object.type === 'rectangle'}
    <NumberField
      label={texts.settings.corner}
      value={object.corner_mm}
      min={0}
      onchange={(number) => changeObject(object, { corner_mm: number })}
    />
  {/if}
</div>
