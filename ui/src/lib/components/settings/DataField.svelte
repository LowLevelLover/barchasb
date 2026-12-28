<!-- A field of an object that can hold {values}, with the buttons that put them in. -->
<script lang="ts">
  import InsertColumns from '$lib/components/list/InsertColumns.svelte';
  import { Input } from '$lib/components/ui/input';
  import { editor } from '$lib/editor.svelte';

  let {
    label,
    value,
    onchange,
  }: {
    label: string;
    value: string;
    onchange: (value: string) => void;
  } = $props();

  let field = $state<HTMLInputElement | null>(null);
</script>

<label class="grid gap-1.5">
  <span class="text-muted-foreground text-xs">{label}</span>
  <!-- One stay in the field is one undo step. -->
  <Input
    bind:ref={field}
    dir="auto"
    {value}
    onfocus={() => editor.begin()}
    oninput={(event) => onchange(event.currentTarget.value)}
    onblur={() => editor.end()}
  />
</label>

<InsertColumns {field} {onchange} />
