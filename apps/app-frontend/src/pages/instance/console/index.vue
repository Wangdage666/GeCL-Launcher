<template>
	<div class="flex flex-col gap-4 h-full">
		<section
			v-if="installCard"
			class="flex shrink-0 flex-col gap-2 rounded-2xl bg-surface-2 p-4"
			role="status"
			aria-live="polite"
		>
			<div class="flex flex-wrap items-baseline justify-between gap-2">
				<span class="font-semibold text-contrast">{{ installCard.title }}</span>
				<span class="text-sm tabular-nums text-secondary">{{ installCard.detail }}</span>
			</div>
			<ProgressBar
				:progress="installCard.fraction ?? 0"
				:waiting="installCard.fraction === null"
				full-width
			/>
			<span v-if="installCard.hint" class="text-xs text-secondary">{{ installCard.hint }}</span>
		</section>
		<ConsolePageLayout class="min-h-0 flex-1" />
	</div>
</template>

<script setup lang="ts">
import {
	ConsolePageLayout,
	defineMessages,
	injectNotificationManager,
	type LogLine,
	ProgressBar,
	provideConsoleManager,
	useVIntl,
} from '@modrinth/ui'
import { useNow } from '@vueuse/core'
import { computed, onBeforeUnmount, ref, shallowRef, triggerRef, watch } from 'vue'

import {
	clearServerConsole,
	installingServers,
	localServers,
	openServerConsole,
	sendServerCommand,
	type ServerEvent,
	type ServerInstallState,
	type ServerLogLine,
} from '@/features/gecl/server/store'

import { injectInstancePage } from '../instance-context'

const { formatMessage } = useVIntl()
const { handleError } = injectNotificationManager()
const instancePage = injectInstancePage()
const instanceId = instancePage.instanceId

const messages = defineMessages({
	notRunning: { id: 'gecl.server.console.not-running', defaultMessage: '启动服务器后才能输入命令' },
	started: { id: 'gecl.server.console.started', defaultMessage: '[gecl] 服务器已启动' },
	stopped: {
		id: 'gecl.server.console.stopped',
		defaultMessage: '[gecl] 服务器已停止（退出码 {code}）',
	},
	stageJava: { id: 'gecl.server.stage.java', defaultMessage: '[gecl] 正在准备 Java…' },
	stageServerJar: {
		id: 'gecl.server.stage.server-jar',
		defaultMessage: '[gecl] 正在下载官方服务端…',
	},
	stageLoader: { id: 'gecl.server.stage.loader', defaultMessage: '[gecl] 正在下载加载器…' },
	stageInstaller: {
		id: 'gecl.server.stage.installer',
		defaultMessage: '[gecl] 正在运行加载器安装程序…',
	},
	stageDone: {
		id: 'gecl.server.stage.done',
		defaultMessage: '[gecl] 服务端安装完成，可以启动服务器了',
	},
	progressPreparing: { id: 'gecl.server.progress.preparing', defaultMessage: '正在准备安装' },
	progressJava: { id: 'gecl.server.progress.java', defaultMessage: '正在准备 Java' },
	progressServerJar: {
		id: 'gecl.server.progress.server-jar',
		defaultMessage: '正在下载官方服务端',
	},
	progressLoader: { id: 'gecl.server.progress.loader', defaultMessage: '正在下载加载器' },
	progressInstaller: {
		id: 'gecl.server.progress.installer',
		defaultMessage: '正在运行加载器安装程序',
	},
	hintJava: {
		id: 'gecl.server.progress.hint-java',
		defaultMessage: '首次使用这个 Java 版本时需要先下载，可能要几分钟。',
	},
	hintInstaller: {
		id: 'gecl.server.progress.hint-installer',
		defaultMessage: '安装程序会下载大量库文件，首次安装可能要几分钟，实时输出见下方控制台。',
	},
	downloaded: {
		id: 'gecl.server.progress.downloaded',
		defaultMessage: '{done} / {total} MB · {percent}%',
	},
	downloadedUnknown: {
		id: 'gecl.server.progress.downloaded-unknown',
		defaultMessage: '已下载 {done} MB',
	},
	elapsed: { id: 'gecl.server.progress.elapsed', defaultMessage: '已用时 {time}' },
})
const stageMessages: Record<string, (typeof messages)[keyof typeof messages]> = {
	java: messages.stageJava,
	'server-jar': messages.stageServerJar,
	loader: messages.stageLoader,
	installer: messages.stageInstaller,
	done: messages.stageDone,
}

const progressTitles: Record<string, (typeof messages)[keyof typeof messages]> = {
	java: messages.progressJava,
	'server-jar': messages.progressServerJar,
	loader: messages.progressLoader,
	installer: messages.progressInstaller,
}

const install = ref<ServerInstallState | null>(null)
const now = useNow({ interval: 1000 })

/** The card above the console while the server software installs. */
const installCard = computed(() => {
	const installing = installingServers.value[instanceId.value] ?? false
	const state = install.value
	if (!state && !installing) return null
	const stage = state?.stage ?? ''
	const mb = (bytes: number) => (bytes / 1048576).toFixed(1)
	const seconds = Math.max(
		0,
		Math.floor((now.value.getTime() - (state?.started ?? now.value.getTime())) / 1000),
	)
	const time = `${Math.floor(seconds / 60)}:${String(seconds % 60).padStart(2, '0')}`
	const parts: string[] = []
	let fraction: number | null = null
	if (state && state.total > 0) {
		fraction = Math.min(1, state.done / state.total)
		parts.push(
			formatMessage(messages.downloaded, {
				done: mb(state.done),
				total: mb(state.total),
				percent: Math.floor(fraction * 100),
			}),
		)
	} else if (state && state.done > 0) {
		parts.push(formatMessage(messages.downloadedUnknown, { done: mb(state.done) }))
	}
	parts.push(formatMessage(messages.elapsed, { time }))
	return {
		title: formatMessage(progressTitles[stage] ?? messages.progressPreparing),
		detail: parts.join(' · '),
		fraction,
		hint:
			stage === 'java'
				? formatMessage(messages.hintJava)
				: stage === 'installer'
					? formatMessage(messages.hintInstaller)
					: '',
	}
})

const logLines = shallowRef<LogLine[]>([])
let pending = false

function level(line: ServerLogLine): LogLine['level'] {
	const match = line.text.match(/\/(ERROR|FATAL|WARN|INFO|DEBUG)\]/)
	if (match) {
		const found = match[1].toLowerCase()
		return found === 'fatal' ? 'error' : (found as LogLine['level'])
	}
	return line.error ? 'warn' : null
}

function push(line: LogLine) {
	logLines.value.push(line)
	if (logLines.value.length > 5000) logLines.value.splice(0, logLines.value.length - 5000)
	if (pending) return
	pending = true
	requestAnimationFrame(() => {
		pending = false
		triggerRef(logLines)
	})
}

function onEvent(event: ServerEvent) {
	if (event.type === 'line') push({ text: event.text, level: level(event) })
	else if (event.type === 'stage') {
		const message = stageMessages[event.stage]
		if (message) push({ text: formatMessage(message), level: 'info' })
		install.value =
			event.stage === 'done' || event.stage === 'failed'
				? null
				: { stage: event.stage, done: 0, total: 0, started: install.value?.started ?? Date.now() }
	} else if (event.type === 'progress') {
		if (install.value) install.value = { ...install.value, done: event.done, total: event.total }
	} else
		push({
			text: event.running
				? formatMessage(messages.started)
				: formatMessage(messages.stopped, { code: event.exit_code ?? '?' }),
			level: event.running || event.exit_code === 0 ? 'info' : 'warn',
		})
}

let close: (() => void) | undefined
async function connect(id: string) {
	close?.()
	close = undefined
	logLines.value = []
	install.value = null
	const stream = await openServerConsole(id, onEvent)
	if (id !== instanceId.value) return stream.close()
	close = stream.close
	install.value = stream.install
	logLines.value = stream.backlog.map((line) => ({ text: line.text, level: level(line) }))
}
watch(instanceId, (id) => void connect(id).catch(handleError), { immediate: true })
onBeforeUnmount(() => close?.())

const running = computed(() => localServers.value[instanceId.value]?.running ?? false)

provideConsoleManager({
	logLines,
	sendCommand: (command: string) => {
		if (command.trim()) void sendServerCommand(instanceId.value, command).catch(handleError)
	},
	showCommandInput: true,
	disableCommandInput: computed(() => !running.value),
	disableCommandInputTooltip: computed(() =>
		running.value ? undefined : formatMessage(messages.notRunning),
	),
	onClear: () => {
		logLines.value = []
		void clearServerConsole(instanceId.value)
	},
	clearDisabled: computed(() => logLines.value.length === 0),
	deleteDisabled: ref(true),
	shareDisabled: instancePage.offline,
	emptyStateType: 'server',
})
</script>
