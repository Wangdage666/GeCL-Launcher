<script setup lang="ts">
import { UploadIcon } from '@modrinth/assets'
import { Avatar, Button, defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'
import { convertFileSrc, invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { ref } from 'vue'

defineProps<{ label?: string }>()
const path = defineModel<string | null>({ default: null })
const busy = ref(false)
const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	images: { id: 'gecl.artwork.images', defaultMessage: '图片' },
	icon: { id: 'gecl.artwork.icon', defaultMessage: '整合包图标' },
	processing: { id: 'gecl.artwork.processing', defaultMessage: '处理中…' },
	choose: { id: 'gecl.artwork.choose', defaultMessage: '选择图标' },
})
async function choose() {
	try {
		const source = await open({
			multiple: false,
			filters: [
				{ name: formatMessage(messages.images), extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] },
			],
		})
		if (typeof source !== 'string') return
		busy.value = true
		path.value = await invoke<string>('plugin:gecl|cache_artwork', { source })
	} catch (error) {
		handleError(error)
	} finally {
		busy.value = false
	}
}
</script>
<template>
	<div class="flex items-center gap-3">
		<Avatar
			:src="path ? convertFileSrc(path) : undefined"
			:alt="formatMessage(messages.icon)"
			size="3.5rem"
			no-shadow
		/>
		<Button type="outlined" :disabled="busy" @click="choose"
			><UploadIcon />{{
				busy ? formatMessage(messages.processing) : (label ?? formatMessage(messages.choose))
			}}</Button
		>
	</div>
</template>
