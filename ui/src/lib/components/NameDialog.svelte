<!-- Asks for a name, to save the size or the whole label as a design. -->
<script lang="ts">
  import { designs, saveDesign } from '$lib/backend';
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { Input } from '$lib/components/ui/input';
  import { editor } from '$lib/editor.svelte';
  import { files } from '$lib/files.svelte';
  import { ownSizes, saveSize } from '$lib/sizes';
  import { texts } from '$lib/texts';

  const what = files.naming!;
  let name = $state('');
  /** The names that are in use. Not set until they are read. */
  let taken = $state<string[]>();
  let error = $state('');

  async function readTaken() {
    if (what === 'size') {
      taken = ownSizes().map((size) => size.name);
      return;
    }
    try {
      taken = (await designs()).filter((design) => design.own).map((design) => design.name);
    } catch (message) {
      error = String(message);
    }
  }
  readTaken();

  const replaces = $derived(taken?.includes(name.trim()));

  async function save(event: SubmitEvent) {
    event.preventDefault();
    error = '';
    try {
      if (what === 'size') saveSize(name.trim(), editor.label);
      else await saveDesign(name.trim(), editor.label);
      files.naming = undefined;
    } catch (message) {
      error = String(message);
    }
  }
</script>

<Dialog.Root bind:open={() => true, (open) => !open && (files.naming = undefined)}>
  <Dialog.Content>
    <Dialog.Header class="pe-8">
      <Dialog.Title>{texts.naming[what]}</Dialog.Title>
    </Dialog.Header>
    <form class="grid gap-4" onsubmit={save}>
      <label class="grid gap-1.5">
        <span class="text-muted-foreground text-xs">{texts.naming.name}</span>
        <Input dir="auto" maxlength={50} bind:value={name} />
      </label>
      {#if replaces}
        <p role="status">{texts.naming.taken}</p>
      {/if}
      {#if error}
        <p role="alert" class="text-destructive wrap-anywhere select-text">{texts.message(error)}</p>
      {/if}
      <Dialog.Footer>
        <Button variant="outline" onclick={() => (files.naming = undefined)}>
          {texts.naming.cancel}
        </Button>
        <Button type="submit" disabled={!name.trim() || !taken}>
          {replaces ? texts.naming.replace : texts.naming.save}
        </Button>
      </Dialog.Footer>
    </form>
  </Dialog.Content>
</Dialog.Root>
