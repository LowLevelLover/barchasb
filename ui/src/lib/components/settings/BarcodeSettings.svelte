<!-- What a barcode or a QR code holds, and how the value of a barcode is written. -->
<script lang="ts">
  import InsertColumns from '$lib/components/list/InsertColumns.svelte';
  import { Input } from '$lib/components/ui/input';
  import * as Select from '$lib/components/ui/select';
  import { Switch } from '$lib/components/ui/switch';
  import { editor } from '$lib/editor.svelte';
  import { leaveField } from '$lib/files.svelte';
  import {
    KIND_GROUPS,
    KIND_NAMES,
    SAMPLES,
    SHOP_KINDS,
    type BarcodeObject,
    type Code128Object,
    type Ean13Object,
    type Kind,
    type LabelObject,
    type QrObject,
  } from '$lib/label';
  import { texts } from '$lib/texts';
  import Choice from './Choice.svelte';
  import { changeObject } from './fields';
  import FontPicker from './FontPicker.svelte';
  import NumberField from './NumberField.svelte';

  let {
    object,
  }: { object: LabelObject & (Code128Object | QrObject | Ean13Object | BarcodeObject) } = $props();

  let field = $state<HTMLInputElement | null>(null);

  const places = [
    { value: 'below', name: texts.settings.below },
    { value: 'above', name: texts.settings.above },
  ] as const;

  /** Data that is still the sample of the old kind becomes that of the new one. */
  function chooseKind(barcode: LabelObject & BarcodeObject, kind: Kind) {
    const data = barcode.data === SAMPLES[barcode.kind] ? SAMPLES[kind] : barcode.data;
    changeObject(barcode, { kind, data });
  }

  function leaveFieldWhenClosed(open: boolean) {
    if (!open) leaveField();
  }
</script>

{#if object.type === 'barcode'}
  <div class="grid gap-1.5">
    <span class="text-muted-foreground text-xs">{texts.settings.kind}</span>
    <!-- After the list is closed, the keys act on the label again. -->
    <Select.Root
      type="single"
      bind:value={() => object.kind, (kind) => chooseKind(object, kind as Kind)}
      onOpenChange={leaveFieldWhenClosed}
    >
      <Select.Trigger aria-label={texts.settings.kind} class="w-full">
        {KIND_NAMES[object.kind]}
      </Select.Trigger>
      <Select.Content dir={texts.direction}>
        {#each KIND_GROUPS as { group, kinds } (group)}
          <Select.Group>
            <Select.GroupHeading>{texts.settings.kinds[group]}</Select.GroupHeading>
            {#each kinds as kind (kind)}
              <Select.Item value={kind} label={KIND_NAMES[kind]} />
            {/each}
          </Select.Group>
        {/each}
      </Select.Content>
    </Select.Root>
  </div>
{/if}

<label class="grid gap-1.5">
  <span class="text-muted-foreground text-xs">{texts.settings.data}</span>
  <!-- One stay in the field is one undo step. -->
  <Input
    bind:ref={field}
    dir="auto"
    value={object.data}
    onfocus={() => editor.begin()}
    oninput={(event) => changeObject(object, { data: event.currentTarget.value })}
    onblur={() => editor.end()}
  />
</label>

<InsertColumns {field} onchange={(data) => changeObject(object, { data })} />

{#if object.type !== 'qr'}
  <label class="flex items-center justify-between gap-2 text-sm">
    {texts.settings.showText}
    <Switch
      bind:checked={() => object.show_text,
      (checked) => changeObject(object, { show_text: checked })}
    />
  </label>

  {#if object.show_text}
    <FontPicker
      value={object.value_font ?? 'Dastkhat'}
      onchange={(value_font) => changeObject(object, { value_font })}
    />
    <!-- The digits of EAN-13 and the shop codes stand between the bars, which
         give them their size and place. -->
    {#if object.type === 'code128' || (object.type === 'barcode' && !SHOP_KINDS.includes(object.kind))}
      <!-- A smaller value cannot be drawn. -->
      <NumberField
        label={texts.settings.size}
        value={object.value_size_pt ?? 7}
        min={4}
        onchange={(value_size_pt) => changeObject(object, { value_size_pt })}
      />
      <Choice
        label={texts.settings.valuePlace}
        value={object.value_place ?? 'below'}
        options={places}
        onchange={(value_place) => changeObject(object, { value_place })}
      />
    {/if}
  {/if}
{/if}
