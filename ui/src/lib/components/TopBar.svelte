<!-- The slim bar on top: the file, undo, zoom and print. -->
<script lang="ts">
  import { onMount } from 'svelte';
  import DownloadIcon from '@lucide/svelte/icons/download';
  import FitIcon from '@lucide/svelte/icons/maximize';
  import DarkIcon from '@lucide/svelte/icons/moon';
  import NewIcon from '@lucide/svelte/icons/file-plus';
  import OpenIcon from '@lucide/svelte/icons/folder-open';
  import PrintIcon from '@lucide/svelte/icons/printer';
  import RedoIcon from '@lucide/svelte/icons/redo-2';
  import ListIcon from '@lucide/svelte/icons/table';
  import SaveIcon from '@lucide/svelte/icons/save';
  import SaveAsIcon from '@lucide/svelte/icons/save-pen';
  import LightIcon from '@lucide/svelte/icons/sun';
  import UndoIcon from '@lucide/svelte/icons/undo-2';
  import ZoomInIcon from '@lucide/svelte/icons/zoom-in';
  import ZoomOutIcon from '@lucide/svelte/icons/zoom-out';
  import { Button } from '$lib/components/ui/button';
  import * as DropdownMenu from '$lib/components/ui/dropdown-menu';
  import { editor } from '$lib/editor.svelte';
  import { files, leaveField } from '$lib/files.svelte';
  import { language } from '$lib/language.svelte';
  import { list } from '$lib/list.svelte';
  import { release } from '$lib/release.svelte';
  import { texts } from '$lib/texts';
  import { theme } from '$lib/theme.svelte';
  import { view } from '$lib/view.svelte';
  import ErrorDialog from './ErrorDialog.svelte';
  import ColumnDialog from './list/ColumnDialog.svelte';
  import IconButton from './IconButton.svelte';
  import NameDialog from './NameDialog.svelte';
  import NewLabelDialog from './new-label/NewLabelDialog.svelte';
  import PrintDialog from './PrintDialog.svelte';
  import UnsavedDialog from './UnsavedDialog.svelte';

  const fileName = $derived(editor.path?.split('/').pop() ?? texts.topBar.untitled);

  onMount(() => {
    const stop = files.watchClose();
    return () => stop.then((unlisten) => unlisten());
  });

  function undo() {
    leaveField();
    editor.undo();
  }

  function redo() {
    leaveField();
    editor.redo();
  }
</script>

<header class="bg-background flex h-full items-center gap-1 border-b px-2">
  <IconButton tooltip={texts.topBar.new} disabled={files.busy} onclick={() => files.askNewLabel()}>
    <NewIcon />
  </IconButton>
  <IconButton tooltip={texts.topBar.open} disabled={files.busy} onclick={() => files.openLabel()}>
    <OpenIcon />
  </IconButton>
  <IconButton tooltip={texts.topBar.save} disabled={files.busy} onclick={() => files.save()}>
    <SaveIcon />
  </IconButton>
  <DropdownMenu.Root dir={texts.direction}>
    <DropdownMenu.Trigger disabled={files.busy}>
      {#snippet child({ props })}
        <IconButton tooltip={texts.topBar.saveAs} {...props}>
          <SaveAsIcon />
        </IconButton>
      {/snippet}
    </DropdownMenu.Trigger>
    <DropdownMenu.Content align="start" class="p-1">
      <DropdownMenu.Item onSelect={() => files.saveAs()}>
        {texts.topBar.saveAsFile}
      </DropdownMenu.Item>
      <DropdownMenu.Item onSelect={() => files.askName('design')}>
        {texts.topBar.saveAsDesign}
      </DropdownMenu.Item>
    </DropdownMenu.Content>
  </DropdownMenu.Root>
  <div class="bg-border mx-1 h-5 w-px"></div>
  <IconButton tooltip={texts.topBar.undo} disabled={!editor.canUndo} onclick={undo}>
    <UndoIcon class="rtl:-scale-x-100" />
  </IconButton>
  <IconButton tooltip={texts.topBar.redo} disabled={!editor.canRedo} onclick={redo}>
    <RedoIcon class="rtl:-scale-x-100" />
  </IconButton>

  <p class="flex min-w-0 flex-1 items-center justify-center gap-2 text-sm">
    <span class="truncate" dir="auto">{fileName}</span>
    {#if editor.unsaved}
      <span class="animate-in zoom-in-0 snappy bg-foreground size-2 shrink-0 rounded-full" title={texts.topBar.unsaved}></span>
    {/if}
  </p>

  {#if release.newer}
    <Button
      variant="outline"
      class="animate-in fade-in snappy"
      title={texts.topBar.newerReleaseHint(release.newer)}
      disabled={files.busy}
      onclick={() => release.openPage()}
    >
      <DownloadIcon />
      {texts.topBar.newerRelease(release.newer)}
    </Button>
    <div class="bg-border mx-1 h-5 w-px"></div>
  {/if}
  <IconButton tooltip={texts.topBar.zoomOut} onclick={() => view.zoomOut()}>
    <ZoomOutIcon />
  </IconButton>
  <span class="w-12 text-center text-xs ltr:tabular-nums">{texts.topBar.zoom(view.percent)}</span>
  <IconButton tooltip={texts.topBar.zoomIn} onclick={() => view.zoomIn()}>
    <ZoomInIcon />
  </IconButton>
  <IconButton tooltip={texts.topBar.fit} onclick={() => view.fit()}>
    <FitIcon />
  </IconButton>
  <div class="bg-border mx-1 h-5 w-px"></div>
  <Button variant="ghost" onclick={() => language.toggle()}>{texts.otherLanguage}</Button>
  <IconButton
    tooltip={theme.dark ? texts.topBar.lightTheme : texts.topBar.darkTheme}
    onclick={() => theme.toggle()}
  >
    {#if theme.dark}
      <LightIcon class="animate-in spin-in-90 zoom-in-50 snappy" />
    {:else}
      <DarkIcon class="animate-in spin-in-90 zoom-in-50 snappy" />
    {/if}
  </IconButton>
  <Button
    variant={list.open ? 'secondary' : 'outline'}
    title={texts.topBar.listHint}
    aria-pressed={list.open}
    onclick={() => list.toggle()}
  >
    <ListIcon />
    {texts.topBar.list}
  </Button>
  <Button title={texts.topBar.printHint} disabled={files.busy} onclick={() => files.askPrint()}>
    <PrintIcon />
    {texts.topBar.print}
  </Button>
</header>

{#if files.newLabelOpen}
  <NewLabelDialog />
{/if}
{#if files.naming}
  <NameDialog />
{/if}
{#if files.column}
  <ColumnDialog />
{/if}
{#if files.answer}
  <UnsavedDialog />
{/if}
{#if files.printDialogOpen}
  <PrintDialog />
{/if}
{#if files.error}
  <ErrorDialog />
{/if}
