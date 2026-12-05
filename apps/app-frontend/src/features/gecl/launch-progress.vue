<script setup lang="ts">
import { BoxIcon, XIcon } from '@modrinth/assets'
import {
	Button,
	defineMessages,
	IconButton,
	type MessageDescriptor,
	ProgressBar,
	useVIntl,
} from '@modrinth/ui'
import { invoke } from '@tauri-apps/api/core'
import { computed, onMounted, onUnmounted, ref } from 'vue'
import { RouterLink } from 'vue-router'

type Stage =
	| 'preparing'
	| 'checking_java'
	| 'checking_files'
	| 'starting_java'
	| 'loading_mods'
	| 'loading_resources'
	| 'window_ready'
type Launch = {
	id: string
	instance_id: string
	name: string
	stage: Stage
	percent: number
	started_at: number
	finished_at: number | null
	failed: boolean
}
const { formatMessage } = useVIntl()
const messages = defineMessages({
	preparing: { id: 'gecl.launch.stage.preparing', defaultMessage: '准备启动' },
	checkingJava: { id: 'gecl.launch.stage.checking-java', defaultMessage: '检查 Java' },
	checkingFiles: { id: 'gecl.launch.stage.checking-files', defaultMessage: '检查游戏文件' },
	startingJava: { id: 'gecl.launch.stage.starting-java', defaultMessage: '启动 Java' },
	loadingMods: { id: 'gecl.launch.stage.loading-mods', defaultMessage: '加载模组' },
	loadingResources: { id: 'gecl.launch.stage.loading-resources', defaultMessage: '加载游戏资源' },
	windowReady: { id: 'gecl.launch.stage.window-ready', defaultMessage: '游戏窗口已出现' },
	seconds: { id: 'gecl.launch.seconds', defaultMessage: '{seconds} 秒' },
	minutes: { id: 'gecl.launch.minutes', defaultMessage: '{minutes} 分 {seconds} 秒' },
	region: { id: 'gecl.launch.region', defaultMessage: '游戏启动进度' },
	dismiss: { id: 'gecl.launch.dismiss', defaultMessage: '关闭启动提示' },
	failed: { id: 'gecl.launch.failed', defaultMessage: '启动未完成，请查看日志' },
	stageProgress: { id: 'gecl.launch.stage-progress', defaultMessage: '启动阶段：{percent}%' },
	took: { id: 'gecl.launch.took', defaultMessage: '用时 {time}' },
	waited: { id: 'gecl.launch.waited', defaultMessage: '已等待 {time}' },
	viewLogs: { id: 'gecl.launch.view-logs', defaultMessage: '查看日志' },
	readFailed: { id: 'gecl.launch.read-failed', defaultMessage: '无法读取启动进度' },
	dismissNotice: { id: 'gecl.launch.dismiss-notice', defaultMessage: '关闭提示' },
})
const stages: Record<Stage, MessageDescriptor> = {
	preparing: messages.preparing,
	checking_java: messages.checkingJava,
	checking_files: messages.checkingFiles,
	starting_java: messages.startingJava,
	loading_mods: messages.loadingMods,
	loading_resources: messages.loadingResources,
	window_ready: messages.windowReady,
}
const launches = ref<Launch[]>([])
const now = ref(Date.now())
const error = ref(false)
const errorHidden = ref(false)
let stopped = false
let timer: ReturnType<typeof setTimeout> | undefined
const visible = computed(() => launches.value.length > 0 || (error.value && !errorHidden.value))
async function refresh() {
	try {
		const data = await invoke<Launch[]>('plugin:gecl|launch_progress')
		if (!stopped) {
			launches.value = data
			error.value = false
			errorHidden.value = false
		}
	} catch {
		if (!stopped) error.value = true
	}
	if (!stopped) {
		now.value = Date.now()
		timer = setTimeout(refresh, 700)
	}
}
function elapsed(launch: Launch) {
	const seconds = Math.max(
		0,
		Math.floor(((launch.finished_at ?? now.value) - launch.started_at) / 1000),
	)
	return seconds < 60
		? formatMessage(messages.seconds, { seconds })
		: formatMessage(messages.minutes, { minutes: Math.floor(seconds / 60), seconds: seconds % 60 })
}
async function dismiss(launch: Launch) {
	try {
		await invoke('plugin:gecl|dismiss_launch', { id: launch.id })
		launches.value = launches.value.filter((item) => item.id !== launch.id)
	} catch {
		error.value = true
		errorHidden.value = false
	}
}
onMounted(refresh)
onUnmounted(() => {
	stopped = true
	clearTimeout(timer)
})
</script>

<template>
	<Transition name="launch-panel" appear>
		<aside
			v-if="visible"
			:aria-label="formatMessage(messages.region)"
			class="launch-progress fixed bottom-4 right-4 z-40 flex w-[420px] max-w-[calc(100vw-2rem)] flex-col rounded-xl bg-bg-raised p-4 shadow-lg"
		>
			<div
				v-for="launch in launches"
				:key="launch.id"
				class="flex flex-col gap-2 py-1"
				:aria-busy="!launch.finished_at"
			>
				<div class="flex items-center gap-2">
					<BoxIcon class="size-6 shrink-0 text-blue" aria-hidden="true" />
					<strong class="min-w-0 flex-1 truncate text-sm text-contrast" :title="launch.name">{{
						launch.name
					}}</strong>
					<IconButton
						v-if="launch.finished_at"
						:label="formatMessage(messages.dismiss)"
						size="sm"
						type="quiet"
						@click="dismiss(launch)"
						><XIcon
					/></IconButton>
				</div>
				<div
					class="flex items-center justify-between gap-2 text-sm"
					role="status"
					aria-live="polite"
				>
					<span :class="launch.failed ? 'text-red' : 'text-primary'">{{
						formatMessage(launch.failed ? messages.failed : stages[launch.stage])
					}}</span>
					<span class="shrink-0 text-xs text-secondary tabular-nums">{{ launch.percent }}%</span>
				</div>
				<ProgressBar
					:progress="launch.percent"
					:max="100"
					:color="launch.failed ? 'red' : 'blue'"
					:label="formatMessage(messages.stageProgress, { percent: launch.percent })"
					label-class="sr-only"
					full-width
				/>
				<div class="flex items-center justify-between gap-2">
					<span class="text-xs text-secondary tabular-nums">{{
						formatMessage(launch.finished_at ? messages.took : messages.waited, {
							time: elapsed(launch),
						})
					}}</span>
					<RouterLink
						:to="`/instance/${encodeURIComponent(launch.instance_id)}/logs`"
						class="text-xs text-link no-underline hover:underline"
						>{{ formatMessage(messages.viewLogs) }}</RouterLink
					>
				</div>
			</div>
			<div
				v-if="error && !errorHidden"
				class="flex items-center justify-between gap-2"
				role="status"
			>
				<span class="text-sm text-red">{{ formatMessage(messages.readFailed) }}</span>
				<Button size="sm" @click="errorHidden = true">{{
					formatMessage(messages.dismissNotice)
				}}</Button>
			</div>
		</aside>
	</Transition>
</template>

<style scoped>
.launch-panel-enter-active {
	transition: opacity 180ms ease-out;
}
.launch-panel-leave-active {
	transition: opacity 120ms ease-in;
}
.launch-panel-enter-from,
.launch-panel-leave-to {
	opacity: 0;
}
@media (prefers-reduced-motion: reduce) {
	.launch-panel-enter-active,
	.launch-panel-leave-active {
		transition: none;
	}
}
</style>
