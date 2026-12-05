<script setup lang="ts">
import { Channel, invoke } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { useQueryClient } from '@tanstack/vue-query'
import { nextTick, onMounted, ref } from 'vue'
import { XIcon } from '@modrinth/assets'
import { defineMessages, useVIntl } from '@modrinth/ui'
import { instanceKeys } from '@/pages/instance/query-options'

type Game = {
	source: string
	versionFile: string
	name: string
	gameVersion: string
	loader: string
	loaderVersion: string | null
	mods: string[]
	shaderpacks: string[]
	resourcepacks: string[]
	worlds: string[]
}
const emit = defineEmits<{ close: [] }>()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	modFiles: { id: 'gecl.folder-import.mod-files', defaultMessage: '模组文件' },
	shaderFiles: { id: 'gecl.folder-import.shader-files', defaultMessage: '光影文件' },
	resourcePackFiles: { id: 'gecl.folder-import.resource-pack-files', defaultMessage: '资源包文件' },
	vanilla: { id: 'gecl.folder-import.vanilla', defaultMessage: '原版' },
	chooseTitle: { id: 'gecl.folder-import.choose-title', defaultMessage: '选择已安装的游戏文件夹' },
	imported: {
		id: 'gecl.folder-import.imported',
		defaultMessage: '已导入 {name}。首次使用时请补全运行环境。',
	},
	title: { id: 'gecl.folder-import.title', defaultMessage: '从文件夹导入游戏' },
	close: { id: 'gecl.folder-import.close', defaultMessage: '关闭' },
	description: {
		id: 'gecl.folder-import.description',
		defaultMessage: '选择单个游戏版本文件夹，或包含 versions 的 .minecraft 目录。',
	},
	detecting: { id: 'gecl.folder-import.detecting', defaultMessage: '正在识别…' },
	chooseFolder: { id: 'gecl.folder-import.choose-folder', defaultMessage: '选择文件夹' },
	mods: { id: 'gecl.folder-import.mods', defaultMessage: '模组' },
	shaders: { id: 'gecl.folder-import.shaders', defaultMessage: '光影包' },
	resourcePacks: { id: 'gecl.folder-import.resource-packs', defaultMessage: '资源包' },
	worlds: { id: 'gecl.folder-import.worlds', defaultMessage: '存档' },
	help: {
		id: 'gecl.folder-import.help',
		defaultMessage:
			'导入前请退出游戏。已在 profiles 中的版本直接登记，其他目录复制到游戏数据目录；不移动源文件。缺少的运行文件会在安装时补全。',
	},
	copying: {
		id: 'gecl.folder-import.copying',
		defaultMessage: '正在复制并登记游戏… {done} / {total} MB',
	},
	cancelImport: { id: 'gecl.folder-import.cancel-import', defaultMessage: '取消导入' },
	done: { id: 'gecl.folder-import.done', defaultMessage: '完成' },
	cancel: { id: 'gecl.folder-import.cancel', defaultMessage: '取消' },
	importSelected: { id: 'gecl.folder-import.import-selected', defaultMessage: '导入所选版本' },
})
const dialog = ref<HTMLDialogElement>()
const games = ref<Game[]>([])
const selected = ref(0)
const busy = ref(false)
const importing = ref(false)
const error = ref('')
const success = ref('')
const progress = ref<[number, number]>([0, 0])
const jobId = ref('')
const queryClient = useQueryClient()
const contentGroups = [
	['mods', messages.modFiles],
	['shaderpacks', messages.shaderFiles],
	['resourcepacks', messages.resourcePackFiles],
] as const
const loaderNames: Record<string, string> = {
	vanilla: formatMessage(messages.vanilla),
	fabric: 'Fabric',
	forge: 'Forge',
	neoforge: 'NeoForge',
	quilt: 'Quilt',
}
const message = (e: unknown) => (e as { message?: string })?.message ?? String(e)

async function choose() {
	let directory: string | string[] | null
	try {
		directory = await open({
			directory: true,
			multiple: false,
			title: formatMessage(messages.chooseTitle),
		})
	} catch (e) {
		error.value = message(e)
		return
	}
	if (typeof directory !== 'string') return
	busy.value = true
	error.value = ''
	success.value = ''
	games.value = []
	try {
		games.value = await invoke<Game[]>('plugin:gecl|preview_folder', { path: directory })
		selected.value = 0
	} catch (e) {
		error.value = message(e)
	} finally {
		busy.value = false
	}
}
async function importGame() {
	const game = games.value[selected.value]
	if (!game || busy.value) return
	busy.value = true
	importing.value = true
	error.value = ''
	success.value = ''
	progress.value = [0, 0]
	jobId.value = crypto.randomUUID()
	const channel = new Channel<[number, number]>()
	channel.onmessage = (value) => {
		progress.value = value
	}
	try {
		await invoke('plugin:gecl|import_folder', {
			jobId: jobId.value,
			source: game.source,
			versionFile: game.versionFile,
			onProgress: channel,
		})
		await queryClient.invalidateQueries({ queryKey: instanceKeys.all })
		success.value = formatMessage(messages.imported, { name: game.name })
		games.value = []
	} catch (e) {
		error.value = message(e)
	} finally {
		busy.value = false
		importing.value = false
		jobId.value = ''
	}
}
async function cancel() {
	if (jobId.value) await invoke('plugin:gecl|cancel_import', { jobId: jobId.value })
}
function close() {
	if (!busy.value) {
		dialog.value?.close()
		emit('close')
	}
}
onMounted(async () => {
	await nextTick()
	dialog.value?.showModal()
})
</script>

<template>
	<dialog
		ref="dialog"
		class="folder-import"
		aria-labelledby="folder-import-title"
		@cancel.prevent="close"
	>
		<header>
			<h1 id="folder-import-title">{{ formatMessage(messages.title) }}</h1>
			<button :disabled="busy" :aria-label="formatMessage(messages.close)" @click="close">
				<XIcon class="size-5" />
			</button>
		</header>
		<p>{{ formatMessage(messages.description) }}</p>
		<button :disabled="busy" @click="choose">
			{{ formatMessage(busy && !importing ? messages.detecting : messages.chooseFolder) }}
		</button>
		<p v-if="error" role="alert" class="error">{{ error }}</p>
		<p v-if="success" role="status">{{ success }}</p>
		<div v-if="games.length" class="results">
			<label v-for="(game, index) in games" :key="game.versionFile" class="game-row">
				<input v-model="selected" type="radio" name="import-game" :value="index" :disabled="busy" />
				<span
					><strong>{{ game.name }}</strong
					><small
						>Minecraft {{ game.gameVersion }} · {{ loaderNames[game.loader] ?? game.loader }}
						{{ game.loaderVersion ?? '' }}</small
					></span
				>
			</label>
			<dl>
				<dt>{{ formatMessage(messages.mods) }}</dt>
				<dd>{{ games[selected].mods.length }}</dd>
				<dt>{{ formatMessage(messages.shaders) }}</dt>
				<dd>{{ games[selected].shaderpacks.length }}</dd>
				<dt>{{ formatMessage(messages.resourcePacks) }}</dt>
				<dd>{{ games[selected].resourcepacks.length }}</dd>
				<dt>{{ formatMessage(messages.worlds) }}</dt>
				<dd>{{ games[selected].worlds.length }}</dd>
			</dl>
			<details v-for="[key, label] in contentGroups" :key="key">
				<summary>{{ formatMessage(label) }}</summary>
				<ul>
					<li v-for="name in games[selected][key]" :key="name">{{ name }}</li>
				</ul>
			</details>
			<p class="help">{{ formatMessage(messages.help) }}</p>
		</div>
		<div v-if="importing" role="status">
			<p>
				{{
					formatMessage(messages.copying, {
						done: Math.floor(progress[0] / 1048576),
						total: Math.floor(progress[1] / 1048576),
					})
				}}
			</p>
			<progress :value="progress[0]" :max="progress[1] || 1" />
		</div>
		<footer>
			<button v-if="importing" @click="cancel">{{ formatMessage(messages.cancelImport) }}</button
			><button v-else @click="close">
				{{ formatMessage(success ? messages.done : messages.cancel) }}</button
			><button v-if="games.length" class="primary" :disabled="busy" @click="importGame">
				{{ formatMessage(messages.importSelected) }}
			</button>
		</footer>
	</dialog>
</template>

<style scoped>
.folder-import {
	box-sizing: border-box;
	width: min(760px, calc(100vw - 48px));
	max-height: 85vh;
	padding: 26px;
	border: 0;
	border-radius: 16px;
	background: var(--color-surface-1, #fff);
	color: var(--color-contrast, #202832);
	overflow: auto;
}
.folder-import::backdrop {
	background: #11182766;
}
header {
	display: flex;
	align-items: center;
	justify-content: space-between;
}
h1 {
	font-size: 22px;
	margin: 0;
}
header button {
	border: 0;
	background: transparent;
	font-size: 26px;
}
p {
	line-height: 1.5;
}
button {
	cursor: pointer;
	font: inherit;
	background: #fff;
	color: inherit;
	border: 1px solid #cfd6dd;
	border-radius: 8px;
	padding: 8px 14px;
}
.primary {
	background: #1479ca;
	border-color: #1479ca;
	color: white;
}
button:disabled {
	opacity: 0.5;
	cursor: default;
}
button:focus-visible,
input:focus-visible,
summary:focus-visible {
	outline: 2px solid #1479ca;
	outline-offset: 3px;
}
.results {
	margin-top: 20px;
}
.game-row {
	display: flex;
	align-items: center;
	gap: 10px;
	padding: 10px 0;
	border-bottom: 1px solid #e3e7eb;
}
.game-row span {
	min-width: 0;
	overflow-wrap: anywhere;
}
small {
	display: block;
	margin-top: 5px;
	color: #596370;
}
.game-row input[type='radio'] {
	appearance: auto;
	width: 16px;
	height: 16px;
	accent-color: #1479ca;
	flex: none;
}
dl {
	display: grid;
	grid-template-columns: auto 1fr auto 1fr;
	gap: 10px;
	margin: 18px 0;
}
dd {
	margin: 0;
	font-weight: 600;
}
details {
	margin: 10px 0;
}
summary {
	cursor: pointer;
}
ul {
	font-size: 13px;
	max-height: 130px;
	overflow: auto;
	overflow-wrap: anywhere;
}
.help {
	font-size: 13px;
	color: #596370;
}
.error {
	color: #b91c1c;
}
footer {
	display: flex;
	justify-content: flex-end;
	gap: 10px;
	margin-top: 24px;
}
progress {
	width: 100%;
	accent-color: #1479ca;
}
</style>
