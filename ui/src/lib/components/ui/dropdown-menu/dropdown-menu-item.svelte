<script lang="ts">
	import { DropdownMenu as DropdownMenuPrimitive } from "bits-ui";
	import { cn } from "$lib/utils.js";

	let {
		ref = $bindable(null),
		class: className,
		...restProps
	}: DropdownMenuPrimitive.ItemProps = $props();
</script>

<DropdownMenuPrimitive.Item
	bind:ref
	data-slot="dropdown-menu-item"
	class={cn(
		"data-highlighted:bg-accent data-highlighted:text-accent-foreground cursor-default rounded-md px-1.5 py-1 text-sm outline-hidden select-none",
		className
	)}
	{...restProps}
/>
