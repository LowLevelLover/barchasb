<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { cn } from "$lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		sideOffset = 4,
		...restProps
	}: DropdownMenuPrimitive.ContentProps = $props();
</script>

<DropdownMenuPrimitive.Portal>
	<!-- After a choice, the focus does not go back to the button: the keys then
	     act on the label or on the dialog that has opened. -->
	<DropdownMenuPrimitive.Content
		bind:ref
		{sideOffset}
		data-slot="dropdown-menu-content"
		class={cn(
			"bg-popover text-popover-foreground data-open:animate-in data-closed:animate-out data-open:fade-in-0 data-closed:fade-out-0 data-open:zoom-in-90 data-closed:zoom-out-95 data-[side=bottom]:slide-in-from-top-2 data-[side=left]:slide-in-from-right-2 data-[side=right]:slide-in-from-left-2 snappy ring-foreground/10 z-50 max-h-(--bits-dropdown-menu-content-available-height) min-w-36 origin-(--bits-dropdown-menu-content-transform-origin) overflow-y-auto rounded-lg shadow-md ring-1 outline-none",
			className
		)}
		onCloseAutoFocus={(event) => event.preventDefault()}
		{...restProps}
	/>
</DropdownMenuPrimitive.Portal>
