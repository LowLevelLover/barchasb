<!-- Asks before a design of the user is deleted. -->
<script lang="ts">
  import { Button } from '$lib/components/ui/button';
  import * as Dialog from '$lib/components/ui/dialog';
  import { texts } from '$lib/texts';

  let { name, ondelete, onclose }: { name: string; ondelete: () => void; onclose: () => void } =
    $props();
</script>

<!-- Escape and a click beside the dialog mean Cancel. -->
<Dialog.Root bind:open={() => true, (open) => !open && onclose()}>
  <Dialog.Content showCloseButton={false}>
    <Dialog.Header>
      <Dialog.Title class="leading-snug wrap-anywhere">
        {texts.newLabel.deleteQuestion(name)}
      </Dialog.Title>
      <Dialog.Description>{texts.newLabel.deleteBody}</Dialog.Description>
    </Dialog.Header>
    <Dialog.Footer>
      <Button variant="outline" onclick={onclose}>{texts.newLabel.cancel}</Button>
      <Button variant="destructive" onclick={ondelete}>{texts.newLabel.delete}</Button>
    </Dialog.Footer>
  </Dialog.Content>
</Dialog.Root>
