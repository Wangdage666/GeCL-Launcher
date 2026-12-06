<script setup lang="ts">
import { RefreshCwIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	Combobox,
	defineMessages,
	injectNotificationManager,
	Input,
	NewModal,
	useVIntl,
} from '@modrinth/ui'
import type { GameVersionTag } from '@modrinth/utils'
import { useQuery } from '@tanstack/vue-query'
import { convertFileSrc } from '@tauri-apps/api/core'
import { computed, ref, watch } from 'vue'
import { useRouter } from 'vue-router'

import { get_loader_versions } from '@/helpers/metadata'
import { get_game_versions } from '@/helpers/tags'
import type { InstanceIconConfig, InstanceLoader, Manifest } from '@/helpers/types'

import { createServer, installServer } from './store'

const props = defineProps<{
	/** Generates and caches a random instance icon, the same way new game versions get one. */
	randomizeIcon?: () => Promise<{ path: string; config: InstanceIconConfig } | null>
}>()

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const router = useRouter()
const messages = defineMessages({
	header: { id: 'gecl.server.create.header', defaultMessage: '创建服务器' },
	description: {
		id: 'gecl.server.create.description',
		defaultMessage:
			'在本机运行一个 Minecraft 服务器。创建后会自动下载服务端，之后可以像游戏版本一样安装模组。',
	},
	name: { id: 'gecl.server.create.name', defaultMessage: '名称' },
	defaultName: { id: 'gecl.server.create.default-name', defaultMessage: '我的服务器' },
	gameVersion: { id: 'gecl.server.create.game-version', defaultMessage: '游戏版本' },
	loader: { id: 'gecl.server.create.loader', defaultMessage: '服务端类型' },
	vanilla: { id: 'gecl.server.create.vanilla', defaultMessage: '原版' },
	loaderVersion: { id: 'gecl.server.create.loader-version', defaultMessage: '加载器版本' },
	latestStable: { id: 'gecl.server.create.latest-stable', defaultMessage: '最新稳定版（推荐）' },
	loading: { id: 'gecl.server.create.loading', defaultMessage: '正在读取版本列表…' },
	noVersions: {
		id: 'gecl.server.create.no-versions',
		defaultMessage: '这个服务端类型没有适用于所选游戏版本的版本。',
	},
	cancel: { id: 'gecl.server.create.cancel', defaultMessage: '取消' },
	create: { id: 'gecl.server.create.create', defaultMessage: '创建' },
	creating: { id: 'gecl.server.create.creating', defaultMessage: '正在创建…' },
	icon: { id: 'gecl.server.create.icon', defaultMessage: '图标' },
	rerollIcon: { id: 'gecl.server.create.reroll-icon', defaultMessage: '换一个' },
})

const LOADERS: InstanceLoader[] = ['vanilla', 'fabric', 'forge', 'neoforge', 'quilt']
const LOADER_NAMES: Record<InstanceLoader, string> = {
	vanilla: '',
	fabric: 'Fabric',
	forge: 'Forge',
	neoforge: 'NeoForge',
	quilt: 'Quilt',
}
// Modrinth metadata calls NeoForge "neo".
const MANIFEST_KEYS: Record<string, string> = {
	fabric: 'fabric',
	forge: 'forge',
	neoforge: 'neo',
	quilt: 'quilt',
}

const modal = ref<InstanceType<typeof NewModal>>()
const name = ref('')
const loader = ref<InstanceLoader>('vanilla')
const gameVersion = ref('')
const loaderVersion = ref('stable')
const creating = ref(false)
const icon = ref<{ path: string; config: InstanceIconConfig } | null>(null)
let iconRequest = 0

async function rollIcon() {
	if (!props.randomizeIcon) return
	const request = ++iconRequest
	const generated = await props.randomizeIcon()
	if (request === iconRequest && generated) icon.value = generated
}

const gameVersionsQuery = useQuery({
	queryKey: ['gecl-server', 'game-versions'],
	queryFn: () => get_game_versions() as Promise<GameVersionTag[]>,
})
const manifestQuery = useQuery({
	queryKey: computed(() => ['gecl-server', 'loader-versions', loader.value]),
	queryFn: () => get_loader_versions(MANIFEST_KEYS[loader.value]) as Promise<Manifest>,
	enabled: computed(() => loader.value !== 'vanilla'),
})

function loadersFor(manifest: Manifest | undefined, version: string) {
	if (!manifest) return []
	const entry = manifest.gameVersions.find((item) => item.id === version)
	if (entry?.versionGroup) {
		return manifest.versionGroups?.find((group) => group.id === entry.versionGroup)?.loaders ?? []
	}
	const placeholder = manifest.gameVersions.find((item) => item.id === '${modrinth.gameVersion}')
	if (placeholder)
		return manifest.gameVersions.some((item) => item.id === version) ? placeholder.loaders : []
	return entry?.loaders ?? []
}

const gameVersionOptions = computed(() => {
	const releases = (gameVersionsQuery.data.value ?? []).filter(
		(item) => item.version_type === 'release',
	)
	const supported =
		loader.value === 'vanilla'
			? releases
			: releases.filter((item) => loadersFor(manifestQuery.data.value, item.version).length > 0)
	return supported.map((item) => ({ value: item.version, label: item.version }))
})

const loaderVersionOptions = computed(() => [
	{ value: 'stable', label: formatMessage(messages.latestStable) },
	...loadersFor(manifestQuery.data.value, gameVersion.value).map((item) => ({
		value: item.id,
		label: item.id,
	})),
])

const loadingVersions = computed(
	() =>
		gameVersionsQuery.isLoading.value ||
		(loader.value !== 'vanilla' && manifestQuery.isLoading.value),
)
const unsupported = computed(
	() =>
		!loadingVersions.value && loader.value !== 'vanilla' && gameVersionOptions.value.length === 0,
)

watch(gameVersionOptions, (options) => {
	if (!options.some((option) => option.value === gameVersion.value))
		gameVersion.value = options[0]?.value ?? ''
})
watch([loader, gameVersion], () => {
	loaderVersion.value = 'stable'
})

const canCreate = computed(
	() => !!name.value.trim() && !!gameVersion.value && !creating.value && !unsupported.value,
)

function loaderLabel(value: InstanceLoader) {
	return value === 'vanilla' ? formatMessage(messages.vanilla) : LOADER_NAMES[value]
}

async function create() {
	if (!canCreate.value) return
	creating.value = true
	try {
		const id = await createServer({
			name: name.value.trim(),
			gameVersion: gameVersion.value,
			loader: loader.value,
			loaderVersion: loader.value === 'vanilla' ? null : loaderVersion.value,
			iconPath: icon.value?.path ?? null,
			iconConfig: icon.value?.config ?? null,
		})
		modal.value?.hide()
		await router.push(`/instance/${encodeURIComponent(id)}/console`)
		// Install output streams to the console page opened above.
		installServer(id).catch(handleError)
	} catch (error) {
		handleError(error as Error)
	} finally {
		creating.value = false
	}
}

function show() {
	name.value = formatMessage(messages.defaultName)
	loader.value = 'vanilla'
	loaderVersion.value = 'stable'
	icon.value = null
	void rollIcon()
	modal.value?.show()
}

defineExpose({ show })
</script>

<template>
	<NewModal ref="modal" :header="formatMessage(messages.header)" max-width="560px">
		<div class="flex flex-col gap-4">
			<p class="m-0 text-secondary">{{ formatMessage(messages.description) }}</p>
			<div class="flex items-center gap-4">
				<div v-if="randomizeIcon" class="flex shrink-0 flex-col items-center gap-1">
					<Avatar
						:src="icon ? convertFileSrc(icon.path) : undefined"
						:alt="formatMessage(messages.icon)"
						size="64px"
					/>
					<Button
						type="quiet"
						:disabled="creating"
						@click="rollIcon"
						><RefreshCwIcon />{{ formatMessage(messages.rerollIcon) }}</Button
					>
				</div>
				<label class="flex min-w-0 flex-1 flex-col gap-2">
					<span class="font-semibold text-contrast">{{ formatMessage(messages.name) }}</span>
					<Input v-model="name" :maxlength="64" />
				</label>
			</div>
			<div class="flex flex-col gap-2">
				<span class="font-semibold text-contrast">{{ formatMessage(messages.loader) }}</span>
				<div
					class="flex flex-wrap gap-2"
					role="radiogroup"
					:aria-label="formatMessage(messages.loader)"
				>
					<Button
						v-for="value in LOADERS"
						:key="value"
						role="radio"
						:aria-checked="loader === value"
						:type="loader === value ? 'colored' : 'outlined'"
						:color="loader === value ? 'brand' : undefined"
						@click="loader = value"
						>{{ loaderLabel(value) }}</Button
					>
				</div>
			</div>
			<p v-if="loadingVersions" class="m-0 text-secondary" role="status">
				{{ formatMessage(messages.loading) }}
			</p>
			<template v-else>
				<label class="flex flex-col gap-2">
					<span class="font-semibold text-contrast">{{ formatMessage(messages.gameVersion) }}</span>
					<Combobox v-model="gameVersion" :options="gameVersionOptions" searchable />
				</label>
				<label v-if="loader !== 'vanilla'" class="flex flex-col gap-2">
					<span class="font-semibold text-contrast">{{
						formatMessage(messages.loaderVersion)
					}}</span>
					<Combobox v-model="loaderVersion" :options="loaderVersionOptions" searchable />
				</label>
				<p v-if="unsupported" class="m-0 text-red" role="alert">
					{{ formatMessage(messages.noVersions) }}
				</p>
			</template>
		</div>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="modal?.hide()">{{ formatMessage(messages.cancel) }}</Button>
				<Button type="colored" color="brand" :disabled="!canCreate" @click="create">{{
					formatMessage(creating ? messages.creating : messages.create)
				}}</Button>
			</div>
		</template>
	</NewModal>
</template>
