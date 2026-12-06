<script setup lang="ts">
import { DropdownIcon } from '@modrinth/assets'
import { Button, Checkbox, defineMessages, type MessageDescriptor, useVIntl } from '@modrinth/ui'
import { computed, ref, watch } from 'vue'

import { get_project_many } from '@/helpers/cache.js'
import { get_projects } from '@/helpers/instance'

import { type DeclaredEnvironment, getServerModEnvironments } from './store'

/** How a server mod should be treated in the client modpack built from that server. */
type ClientNeed = 'required' | 'optional' | 'client_only' | 'server_only' | 'unknown'

interface ModRow {
	path: string
	name: string
	need: ClientNeed
	source: 'modrinth' | 'declared' | null
}

const props = defineProps<{
	instanceId: string
	excludedPaths: string[]
}>()

const emit = defineEmits<{
	/** Server-only mods, reported once after detection so the export can leave them out. */
	detected: [serverOnlyPaths: string[]]
	toggle: [path: string, packed: boolean]
}>()

const { formatMessage } = useVIntl()
const messages = defineMessages({
	title: { id: 'gecl.server.client-pack.title', defaultMessage: '模组运行环境' },
	note: {
		id: 'gecl.server.client-pack.note',
		defaultMessage:
			'已按 Modrinth 数据和模组自身声明识别：仅服务端模组默认不打包，玩家需要的模组会一起打包。',
	},
	loading: { id: 'gecl.server.client-pack.loading', defaultMessage: '正在识别模组…' },
	empty: { id: 'gecl.server.client-pack.empty', defaultMessage: '服务器没有安装模组。' },
	show: { id: 'gecl.server.client-pack.show', defaultMessage: '查看明细' },
	hide: { id: 'gecl.server.client-pack.hide', defaultMessage: '收起明细' },
	pack: { id: 'gecl.server.client-pack.pack', defaultMessage: '打包 {name}' },
	fromModrinth: { id: 'gecl.server.client-pack.from-modrinth', defaultMessage: 'Modrinth 数据' },
	fromDeclared: { id: 'gecl.server.client-pack.from-declared', defaultMessage: '模组声明' },
	required: { id: 'gecl.server.client-pack.required', defaultMessage: '玩家需要' },
	optional: { id: 'gecl.server.client-pack.optional', defaultMessage: '玩家可选' },
	clientOnly: { id: 'gecl.server.client-pack.client-only', defaultMessage: '仅客户端' },
	serverOnly: { id: 'gecl.server.client-pack.server-only', defaultMessage: '仅服务端，不打包' },
	unknown: { id: 'gecl.server.client-pack.unknown', defaultMessage: '无法确定' },
})

const NEED_LABELS: Record<ClientNeed, MessageDescriptor> = {
	required: messages.required,
	optional: messages.optional,
	client_only: messages.clientOnly,
	server_only: messages.serverOnly,
	unknown: messages.unknown,
}
const NEED_ORDER: ClientNeed[] = ['required', 'client_only', 'optional', 'unknown', 'server_only']

const rows = ref<ModRow[]>([])
const loading = ref(false)
const expanded = ref(false)

function fromModrinth(client: string, server: string): ClientNeed | null {
	if (client === 'unsupported') return 'server_only'
	if (client === 'required') return server === 'unsupported' ? 'client_only' : 'required'
	if (client === 'optional') return 'optional'
	return null
}

const FROM_DECLARED: Record<DeclaredEnvironment, ClientNeed> = {
	both: 'required',
	server_only: 'server_only',
	client_only: 'client_only',
	client_optional: 'optional',
}

async function detect(instanceId: string) {
	loading.value = true
	rows.value = []
	try {
		const [declared, files] = await Promise.all([
			getServerModEnvironments(instanceId),
			get_projects(instanceId).catch(() => ({}) as Awaited<ReturnType<typeof get_projects>>),
		])
		const projectIds = [
			...new Set(declared.map((mod) => files[mod.path]?.metadata?.project_id).filter(Boolean)),
		] as string[]
		const projects: { id: string; title: string; client_side: string; server_side: string }[] =
			projectIds.length > 0
				? await get_project_many(projectIds, 'stale_while_revalidate_skip_offline').catch(() => [])
				: []
		const byId = new Map(projects.map((project) => [project.id, project]))
		if (instanceId !== props.instanceId) return
		rows.value = declared
			.map((mod): ModRow => {
				const project = byId.get(files[mod.path]?.metadata?.project_id ?? '')
				const modrinthNeed = project ? fromModrinth(project.client_side, project.server_side) : null
				const fileName = mod.path.slice(mod.path.lastIndexOf('/') + 1)
				if (modrinthNeed)
					return { path: mod.path, name: project!.title, need: modrinthNeed, source: 'modrinth' }
				if (mod.environment)
					return {
						path: mod.path,
						name: project?.title ?? fileName,
						need: FROM_DECLARED[mod.environment],
						source: 'declared',
					}
				return { path: mod.path, name: project?.title ?? fileName, need: 'unknown', source: null }
			})
			.sort(
				(a, b) =>
					NEED_ORDER.indexOf(a.need) - NEED_ORDER.indexOf(b.need) ||
					a.name.localeCompare(b.name),
			)
		emit(
			'detected',
			rows.value.filter((row) => row.need === 'server_only').map((row) => row.path),
		)
	} finally {
		loading.value = false
	}
}

watch(
	() => props.instanceId,
	(id) => void detect(id),
	{ immediate: true },
)

const counts = computed(() =>
	NEED_ORDER.map((need) => ({ need, count: rows.value.filter((row) => row.need === need).length }))
		.filter((entry) => entry.count > 0),
)
const excluded = computed(() => new Set(props.excludedPaths))
</script>

<template>
	<section class="flex flex-col gap-2 rounded-2xl bg-surface-2 p-4">
		<div class="flex flex-wrap items-center justify-between gap-2">
			<p class="m-0 font-semibold text-contrast">{{ formatMessage(messages.title) }}</p>
			<Button v-if="rows.length > 0" type="quiet" @click="expanded = !expanded"
				><DropdownIcon :class="{ 'rotate-180': expanded }" />{{
					formatMessage(expanded ? messages.hide : messages.show)
				}}</Button
			>
		</div>
		<p v-if="loading" class="m-0 text-sm text-secondary" role="status">
			{{ formatMessage(messages.loading) }}
		</p>
		<p v-else-if="rows.length === 0" class="m-0 text-sm text-secondary">
			{{ formatMessage(messages.empty) }}
		</p>
		<template v-else>
			<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.note) }}</p>
			<div class="flex flex-wrap gap-2 text-sm">
				<span
					v-for="entry in counts"
					:key="entry.need"
					class="rounded-full bg-surface-4 px-2 py-0.5"
					:class="entry.need === 'server_only' ? 'text-secondary' : 'text-contrast'"
					>{{ formatMessage(NEED_LABELS[entry.need]) }} {{ entry.count }}</span
				>
			</div>
			<ul v-if="expanded" class="m-0 flex max-h-64 list-none flex-col gap-1 overflow-y-auto p-0">
				<li v-for="row in rows" :key="row.path" class="flex items-center gap-3 py-1">
					<Checkbox
						:model-value="!excluded.has(row.path)"
						:description="formatMessage(messages.pack, { name: row.name })"
						@update:model-value="(packed: boolean) => emit('toggle', row.path, packed)"
					/>
					<span class="min-w-0 flex-1 truncate text-contrast" :title="row.path">{{
						row.name
					}}</span>
					<span class="shrink-0 text-xs text-secondary">{{
						formatMessage(NEED_LABELS[row.need])
					}}</span>
					<span v-if="row.source" class="w-20 shrink-0 text-right text-xs text-secondary">{{
						formatMessage(row.source === 'modrinth' ? messages.fromModrinth : messages.fromDeclared)
					}}</span>
				</li>
			</ul>
		</template>
	</section>
</template>
