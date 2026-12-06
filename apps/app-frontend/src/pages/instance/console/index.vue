<template>
	<div class="flex flex-col gap-4 h-full">
		<ConsolePageLayout />
	</div>
</template>

<script setup lang="ts">
import {
	ConsolePageLayout,
	defineMessages,
	injectNotificationManager,
	type LogLine,
	provideConsoleManager,
	useVIntl,
} from '@modrinth/ui'
import { computed, onBeforeUnmount, ref, shallowRef, triggerRef, watch } from 'vue'

import {
	clearServerConsole,
	installingServers,
	localServers,
	openServerConsole,
	sendServerCommand,
	type ServerEvent,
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
})
const stageMessages: Record<string, (typeof messages)[keyof typeof messages]> = {
	java: messages.stageJava,
	'server-jar': messages.stageServerJar,
	loader: messages.stageLoader,
	installer: messages.stageInstaller,
	done: messages.stageDone,
}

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
	const stream = await openServerConsole(id, onEvent)
	if (id !== instanceId.value) return stream.close()
	close = stream.close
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
	loading: computed(() => installingServers.value[instanceId.value] ?? false),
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
