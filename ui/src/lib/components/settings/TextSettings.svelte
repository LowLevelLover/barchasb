<!-- The words of a text object and how they look. -->
<script lang="ts">
  import TopIcon from '@lucide/svelte/icons/align-vertical-justify-start';
  import MiddleIcon from '@lucide/svelte/icons/align-vertical-justify-center';
  import BottomIcon from '@lucide/svelte/icons/align-vertical-justify-end';
  import ItalicIcon from '@lucide/svelte/icons/italic';
  import LeftIcon from '@lucide/svelte/icons/text-align-start';
  import CenterIcon from '@lucide/svelte/icons/text-align-center';
  import RightIcon from '@lucide/svelte/icons/text-align-end';
  import UnderlineIcon from '@lucide/svelte/icons/underline';
  import { Textarea } from '$lib/components/ui/textarea';
  import { Toggle } from '$lib/components/ui/toggle';
  import InsertColumns from '$lib/components/list/InsertColumns.svelte';
  import { editor } from '$lib/editor.svelte';
  import { lastFont } from '$lib/fonts.svelte';
  import type { LabelObject, TextObject } from '$lib/label';
  import { texts } from '$lib/texts';
  import Choice from './Choice.svelte';
  import { changeObject, leftToRight } from './fields';
  import FontPicker from './FontPicker.svelte';
  import NumberField from './NumberField.svelte';

  let { object }: { object: LabelObject & TextObject } = $props();

  let field = $state<HTMLTextAreaElement | null>(null);

  // A double click on the object, or adding it, puts the cursor here.
  $effect(() => {
    if (editor.focusText && field) {
      field.focus();
      field.select();
      editor.focusText = false;
    }
  });

  const weights = [
    { value: '400', name: texts.settings.regular },
    { value: '700', name: texts.settings.bold, class: 'font-bold' },
  ];
  const alignments = [
    { value: 'automatic', name: texts.settings.automatic, hint: texts.settings.automaticHint },
    ...leftToRight([
      { value: 'left' as const, name: texts.settings.left, Icon: LeftIcon },
      { value: 'center' as const, name: texts.settings.center, Icon: CenterIcon },
      { value: 'right' as const, name: texts.settings.right, Icon: RightIcon },
    ]),
  ] as const;
  const verticalAlignments = [
    { value: 'top', name: texts.settings.top, Icon: TopIcon },
    { value: 'middle', name: texts.settings.middle, Icon: MiddleIcon },
    { value: 'bottom', name: texts.settings.bottom, Icon: BottomIcon },
  ] as const;
  const wraps = [
    { value: 'words', name: texts.settings.wrapWords },
    { value: 'letters', name: texts.settings.wrapLetters },
    { value: 'none', name: texts.settings.wrapNone },
  ] as const;
  const backgrounds = [
    { value: 'none', name: texts.settings.backgroundNone },
    { value: 'white', name: texts.settings.white },
    { value: 'black', name: texts.settings.black },
  ] as const;
  // The label file leaves out a style that is off.
  const styles = [
    { field: 'italic', name: texts.settings.italic, Icon: ItalicIcon },
    { field: 'underline', name: texts.settings.underline, Icon: UnderlineIcon },
  ] as const;

  function chooseFont(font: string) {
    changeObject(object, { font });
    lastFont.remember(font);
  }
</script>

<label class="grid gap-1.5">
  <span class="text-muted-foreground text-xs">{texts.settings.text}</span>
  <!-- One stay in the field is one undo step. -->
  <Textarea
    bind:ref={field}
    dir="auto"
    value={object.text}
    onfocus={() => editor.begin()}
    oninput={(event) => changeObject(object, { text: event.currentTarget.value })}
    onblur={() => editor.end()}
  />
</label>

<InsertColumns {field} onchange={(text) => changeObject(object, { text })} />

<FontPicker value={object.font} onchange={chooseFont} />
{#if lastFont.missing?.id === object.id}
  <p role="status" class="bg-warn text-warn-foreground rounded-md px-2 py-1 text-sm wrap-anywhere">
    {texts.settings.fontMissing(lastFont.missing.font, object.font)}
  </p>
{/if}

<div class="grid grid-cols-2 items-end gap-2">
  <NumberField
    label={texts.settings.size}
    value={object.size_pt}
    min={1}
    onchange={(number) => changeObject(object, { size_pt: number })}
  />
  <NumberField
    label={texts.settings.lineSpacing}
    value={object.line_spacing ?? 1}
    min={0.5}
    max={3}
    onchange={(number) => changeObject(object, { line_spacing: number })}
  />
</div>

<div class="flex gap-2">
  <!-- Another weight from a file stays until one of these is chosen. -->
  <Choice
    value={String(object.weight)}
    options={weights}
    onchange={(weight) => changeObject(object, { weight: Number(weight) })}
  />
  {#each styles as { field, name, Icon } (field)}
    <!-- Pressed and hovered look like the buttons of a choice. -->
    <Toggle
      variant="outline"
      class="hover:bg-muted/60 aria-pressed:bg-foreground/10 data-[state=on]:bg-foreground/10"
      title={name}
      aria-label={name}
      bind:pressed={() => object[field] ?? false,
      (pressed) => changeObject(object, { [field]: pressed || undefined })}
    >
      <Icon />
    </Toggle>
  {/each}
</div>

<Choice
  label={texts.settings.textAlign}
  value={object.align ?? 'automatic'}
  options={alignments}
  onchange={(align) =>
    changeObject(object, { align: align === 'automatic' ? undefined : align })}
/>

<Choice
  label={texts.settings.verticalAlign}
  value={object.vertical_align}
  options={verticalAlignments}
  onchange={(vertical_align) => changeObject(object, { vertical_align })}
/>

<Choice
  label={texts.settings.wrap}
  value={object.wrap ?? 'words'}
  options={wraps}
  onchange={(wrap) => changeObject(object, { wrap })}
/>

<Choice
  label={texts.settings.background}
  value={object.background ?? 'none'}
  options={backgrounds}
  onchange={(background) => changeObject(object, { background })}
/>
