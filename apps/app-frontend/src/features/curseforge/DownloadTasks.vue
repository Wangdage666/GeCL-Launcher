<script setup lang="ts">
import { Button, defineMessages, ProgressBar, useVIntl } from '@modrinth/ui'
import { downloadTasks, dismissDownload, startDownload, stopDownload } from './tasks'
const { formatMessage } = useVIntl()
const messages = defineMessages({
	canceling: { id: 'gecl.curseforge.task.canceling', defaultMessage: '正在取消并还原…' },
	canceled: { id: 'gecl.curseforge.task.canceled', defaultMessage: '已取消' },
	failed: { id: 'gecl.curseforge.task.failed', defaultMessage: '安装失败' },
	cancel: { id: 'gecl.curseforge.task.cancel', defaultMessage: '取消' },
	retry: { id: 'gecl.curseforge.task.retry', defaultMessage: '重试' },
	close: { id: 'gecl.curseforge.task.close', defaultMessage: '关闭' },
})
// The backend reports these phases as fixed Chinese labels.
const phaseMessages = defineMessages({
	解析依赖: { id: 'gecl.curseforge.task.phase.resolving', defaultMessage: '解析依赖' },
	下载模组: { id: 'gecl.curseforge.task.phase.downloading', defaultMessage: '下载模组' },
	安装模组: { id: 'gecl.curseforge.task.phase.installing', defaultMessage: '安装模组' },
	安装完成: { id: 'gecl.curseforge.task.phase.finished', defaultMessage: '安装完成' },
})
function phaseLabel(phase: string) {
	const descriptor = phaseMessages[phase as keyof typeof phaseMessages]
	return descriptor ? formatMessage(descriptor) : phase
}
function retry(task: (typeof downloadTasks.value)[number]) {
	dismissDownload(task)
	startDownload(task)
}
</script>
<template>
	<div
		v-for="task in downloadTasks"
		:key="task.id"
		class="flex flex-col gap-2 p-2 mb-2 rounded-lg bg-surface-2"
		role="status"
	>
		<div class="flex items-center gap-2">
			<img v-if="task.icon" :src="task.icon" alt="" class="size-9 rounded-lg" /><RouterLink
				:to="`/curseforge/${task.projectId}?i=${encodeURIComponent(task.instanceId)}`"
				class="min-w-0 truncate font-semibold text-contrast"
				>{{ task.title }}</RouterLink
			><span class="text-xs text-secondary">CurseForge</span>
		</div>
		<div class="text-sm">
			{{
				task.status === 'canceling'
					? formatMessage(messages.canceling)
					: task.status === 'canceled'
						? formatMessage(messages.canceled)
						: task.status === 'failed'
							? formatMessage(messages.failed)
							: phaseLabel(task.progress.phase)
			}}
		</div>
		<template v-if="task.status === 'running' || task.status === 'canceling'">
			<ProgressBar
				:progress="task.progress.total ? task.progress.completed / task.progress.total : 0"
				:waiting="!task.progress.total"
			/>
			<span class="truncate text-xs text-secondary" :title="task.progress.name">{{
				task.progress.name
			}}</span>
			<Button size="sm" :disabled="task.status === 'canceling'" @click="stopDownload(task)">{{
				formatMessage(messages.cancel)
			}}</Button>
		</template>
		<p v-if="task.error" class="m-0 break-words text-xs text-red">{{ task.error }}</p>
		<div v-if="!['running', 'canceling'].includes(task.status)" class="flex gap-2">
			<Button v-if="task.status === 'failed'" size="sm" @click="retry(task)">{{
				formatMessage(messages.retry)
			}}</Button
			><Button size="sm" @click="dismissDownload(task)">{{ formatMessage(messages.close) }}</Button>
		</div>
	</div>
</template>
