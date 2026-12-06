<script setup lang="ts">
import { BoxImportIcon, PlusIcon, ServerIcon, UploadIcon } from '@modrinth/assets'
import { Button, defineMessages, useVIntl } from '@modrinth/ui'
import { inject, onMounted, onUnmounted, ref } from 'vue'
const { formatMessage } = useVIntl()
const messages = defineMessages({
	addInstance: { id: 'gecl.welcome.add-instance', defaultMessage: '添加游戏版本' },
	empty: { id: 'gecl.welcome.empty', defaultMessage: '还没有游戏版本' },
	create: { id: 'gecl.welcome.create', defaultMessage: '创建游戏版本' },
	importModpack: { id: 'gecl.welcome.import-modpack', defaultMessage: '导入整合包' },
	importFolder: { id: 'gecl.welcome.import-folder', defaultMessage: '导入已有游戏' },
	createServer: { id: 'gecl.welcome.create-server', defaultMessage: '创建服务器' },
	importLauncher: { id: 'gecl.welcome.import-launcher', defaultMessage: '从其他启动器导入' },
	offline: {
		id: 'gecl.welcome.offline',
		defaultMessage: '当前未联网，下载新版本需要连接网络。',
	},
})
const showCreationModal = inject<(mode?: 'custom') => void>('showCreationModal')
const showFolderImport = inject<() => void>('showFolderImport')
const showCreateServer = inject<() => void>('showCreateServer')
const showImportModal = inject<() => void>('showImportModal')
const showModpackImportModal = inject<() => void>('showModpackImportModal')
const offline = ref(!navigator.onLine)
function updateConnection() {
	offline.value = !navigator.onLine
}
function onKey(event: KeyboardEvent) {
	const target = event.target as HTMLElement | null
	if (
		event.key.toLowerCase() !== 'n' ||
		event.repeat ||
		event.metaKey ||
		event.ctrlKey ||
		event.altKey ||
		target?.isContentEditable ||
		['INPUT', 'TEXTAREA', 'SELECT'].includes(target?.tagName ?? '') ||
		document.querySelector('dialog[open], [role="dialog"]')
	)
		return
	if (!offline.value) {
		event.preventDefault()
		showCreationModal?.('custom')
	}
}
onMounted(() => {
	window.addEventListener('online', updateConnection)
	window.addEventListener('offline', updateConnection)
	window.addEventListener('keydown', onKey)
})
onUnmounted(() => {
	window.removeEventListener('online', updateConnection)
	window.removeEventListener('offline', updateConnection)
	window.removeEventListener('keydown', onKey)
})
</script>
<template>
	<section
		class="flex min-h-full items-center justify-center p-6 box-border"
		:aria-label="formatMessage(messages.addInstance)"
	>
		<div class="flex flex-col items-center gap-5 w-full max-w-md">
			<img src="/gecl.svg" alt="" class="size-16" />
			<h1 class="m-0 text-2xl font-semibold text-contrast">{{ formatMessage(messages.empty) }}</h1>
			<div class="flex w-full max-w-72 flex-col gap-3">
				<Button
					type="colored"
					color="brand"
					size="lg"
					:disabled="offline"
					@click="showCreationModal?.('custom')"
					><PlusIcon />{{ formatMessage(messages.create) }}</Button
				>
				<Button size="lg" @click="showModpackImportModal?.()"
					><UploadIcon />{{ formatMessage(messages.importModpack) }}</Button
				>
				<Button size="lg" @click="showFolderImport?.()"
					><BoxImportIcon />{{ formatMessage(messages.importFolder) }}</Button
				>
				<Button size="lg" :disabled="offline" @click="showCreateServer?.()"
					><ServerIcon />{{ formatMessage(messages.createServer) }}</Button
				>
			</div>
			<Button type="transparent" @click="showImportModal?.()">{{
				formatMessage(messages.importLauncher)
			}}</Button>
			<p v-if="offline" class="m-0 text-sm text-secondary">{{ formatMessage(messages.offline) }}</p>
		</div>
	</section>
</template>
