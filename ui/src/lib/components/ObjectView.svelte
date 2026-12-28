<!-- One object on the label: the picture that the app draws, and the box over it
     that is clicked. -->
<script lang="ts">
  import { onDestroy } from 'svelte';
  import { drawObject } from '$lib/backend';
  import { editor } from '$lib/editor.svelte';
  import { objectName, type LabelObject } from '$lib/label';
  import { list } from '$lib/list.svelte';
  import { glide, startDrawing } from '$lib/motion.svelte';
  import { texts } from '$lib/texts';
  import { halvingsAt, NOT_PRINTED_OPACITY, pixelBox } from '$lib/view.svelte';

  let {
    object,
    scale,
    selected,
    drag,
    onpointerdown,
    ondblclick,
  }: {
    object: LabelObject;
    /** Pixels per millimetre. */
    scale: number;
    selected: boolean;
    /** The CSS transform of an object that is being dragged, else not set. */
    drag: string | undefined;
    onpointerdown: (event: PointerEvent) => void;
    ondblclick: () => void;
  } = $props();

  let canvas: HTMLCanvasElement;
  const error = $derived(editor.errors[object.id]);

  // It is a text: an equal text draws nothing, so moving an object or showing
  // another row is free for most objects.
  const content = $derived(list.content(object));
  const halvings = $derived(halvingsAt(scale));

  // While one picture is drawn, only the newest one waits for its turn.
  let waiting: { content: string; halvings: number } | undefined;
  let drawing = false;
  /** How far the object was turned when the picture on the canvas was drawn. */
  let pictureRotation = 0;
  /** The object was removed; a picture that is still coming is not wanted. */
  let gone = false;

  // The new picture needs a moment. Until it is there, the old one is turned
  // with its object, so that it is never seen squeezed into the new box.
  $effect(() => {
    const { rotation = 0 } = object;
    if (rotation === pictureRotation || !canvas.width) return;
    const old = document.createElement('canvas');
    old.width = canvas.width;
    old.height = canvas.height;
    old.getContext('2d')!.drawImage(canvas, 0, 0);
    show(old, pictureRotation);
  });

  $effect(() => {
    waiting = { content, halvings };
    if (!drawing) draw();
  });

  // An error must not outlive its object: it would block printing.
  onDestroy(() => {
    gone = true;
    delete editor.errors[object.id];
  });

  /** Puts a picture of the object on the canvas, turned as the object is now. */
  function show(picture: ImageBitmap | HTMLCanvasElement, rotation: number) {
    const { rotation: wanted = 0 } = object;
    const degrees = wanted - rotation;
    const lying = degrees % 180 !== 0;
    canvas.width = lying ? picture.height : picture.width;
    canvas.height = lying ? picture.width : picture.height;
    const context = canvas.getContext('2d')!;
    context.translate(canvas.width / 2, canvas.height / 2);
    context.rotate((degrees * Math.PI) / 180);
    context.drawImage(picture, -picture.width / 2, -picture.height / 2);
    pictureRotation = wanted;
  }

  async function draw() {
    drawing = true;
    const drawn = startDrawing();
    while (waiting && !gone) {
      const next = waiting;
      waiting = undefined;
      try {
        const { object: asked, names, cells, list: listFile } = JSON.parse(next.content);
        const png = await drawObject(asked, names, cells, listFile, next.halvings);
        const picture = await createImageBitmap(new Blob([png], { type: 'image/png' }));
        if (gone) return drawn();
        show(picture, asked.rotation ?? 0);
        picture.close();
        delete editor.errors[object.id];
      } catch (message) {
        if (gone) return drawn();
        canvas.width = 0;
        editor.errors[object.id] = String(message);
      }
    }
    drawing = false;
    drawn();
  }

  const box = $derived(pixelBox(object, scale));
  // One string for the picture and for the box, so that they can never differ.
  const place = $derived(
    `width: ${box.width}px; height: ${box.height}px; ` +
      `translate: ${box.x}px ${box.y}px; transform: ${drag ?? 'none'}`,
  );
  // The pictures lie in the order of the file, so a later object hides an earlier
  // one. The boxes that are clicked lie above all pictures, the smaller ones on
  // top, so that a frame does not hide what is in it. The boxes of locked objects
  // lie below all other boxes, so that a click finds them last. A broken one lies
  // above all, so that nothing covers its message.
  const layer = $derived(
    (error ? 3_000_000 : object.locked ? 1_000_000 : 2_000_000) -
      Math.round(object.width_mm * object.height_mm),
  );
  // Low on the label, the message stands above the object: below it, the row
  // pager could cover it.
  const messageAbove = $derived(object.y_mm + object.height_mm / 2 > editor.label.height_mm / 2);
</script>

<!-- An object that is not printed is pale. A filter does that, because the
     opacity is animated from and to 1. -->
<canvas
  bind:this={canvas}
  class="absolute top-0 left-0"
  style={place}
  style:filter={object.not_printed ? `opacity(${NOT_PRINTED_OPACITY})` : undefined}
  {@attach glide(() => object)}
></canvas>
<!-- `after` makes thin objects easier to hit. -->
<div
  role="button"
  tabindex="-1"
  aria-label={objectName(object)}
  aria-pressed={selected}
  data-object={object.type}
  data-id={object.id}
  class={[
    'absolute top-0 left-0 outline-selection after:absolute after:-inset-1',
    object.locked ? 'cursor-default' : 'cursor-move',
    selected ? 'outline-[1.5px]' : 'hover:outline-1',
  ]}
  style={place}
  style:z-index={layer}
  {@attach glide(() => object)}
  {onpointerdown}
  {ondblclick}
>
  {#if object.not_printed}
    <div class="absolute inset-0 border border-dashed border-neutral-600"></div>
  {/if}
  {#if error}
    <!-- The same red in both themes, because the label is always white. -->
    <div class="absolute inset-0 border-2 border-dashed border-red-600"></div>
    <p
      dir={texts.direction}
      class={[
        'animate-in fade-in-0 bg-popover text-destructive pointer-events-none absolute left-0 w-max max-w-56 rounded-md border px-2 py-1 text-xs wrap-anywhere shadow-sm',
        messageAbove ? 'bottom-full mb-1.5' : 'top-full mt-1.5',
      ]}
    >
      {texts.objectError(object.type, error)}
    </p>
  {/if}
</div>
