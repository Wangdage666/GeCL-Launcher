<script setup lang="ts">
import { ExternalIcon, RefreshCwIcon } from '@modrinth/assets'
import { Button, defineMessages, ProgressBar, Toggle, useVIntl } from '@modrinth/ui'
import { getVersion } from '@tauri-apps/api/app'
import { openUrl } from '@tauri-apps/plugin-opener'
import { computed, onMounted, ref } from 'vue'

import {
	downloadProgressLabel,
	installingLabel,
	updateMessages,
	useAppUpdate,
} from '@/features/gecl/use-app-update'

const { formatMessage, locale } = useVIntl()
const messages = defineMessages({
	checking: { id: 'gecl.update-settings.checking', defaultMessage: '正在检查…' },
	foundSkipped: {
		id: 'gecl.update-settings.found-skipped',
		defaultMessage: '发现新版本 {version}（已跳过启动提醒）',
	},
	foundVersion: {
		id: 'gecl.update-settings.found-version',
		defaultMessage: '发现新版本 {version}',
	},
	upToDate: { id: 'gecl.update-settings.up-to-date', defaultMessage: '已是最新版本' },
	lastChecked: { id: 'gecl.update-settings.last-checked', defaultMessage: '上次检查 {time}' },
	checkForUpdates: { id: 'gecl.update-settings.check', defaultMessage: '检查更新' },
	checkFailed: { id: 'gecl.update-settings.check-failed', defaultMessage: '检查失败：{error}' },
	newVersion: { id: 'gecl.update-settings.new-version', defaultMessage: '新版本' },
	releasePage: { id: 'gecl.update-settings.release-page', defaultMessage: '发布页' },
	autoCheck: { id: 'gecl.update-settings.auto-check', defaultMessage: '启动时检查更新' },
})

const {
	info,
	phase,
	progress,
	error,
	checking,
	checkedThisSession,
	checkError,
	cancelling,
	lastChecked,
	autoCheck,
	skippedVersion,
	check,
	install,
	cancel,
	setAutoCheck,
} = useAppUpdate()

const version = ref(await getVersion())
const busy = computed(() => checking.value || phase.value !== 'idle')
const autoCheckEnabled = computed({
	get: () => autoCheck.value,
	set: setAutoCheck,
})
const lastCheckedLabel = computed(() =>
	lastChecked.value
		? new Date(lastChecked.value).toLocaleString(locale.value, {
				month: 'numeric',
				day: 'numeric',
				hour: '2-digit',
				minute: '2-digit',
			})
		: '',
)
const status = computed(() => {
	if (checking.value) return formatMessage(messages.checking)
	if (info.value)
		return formatMessage(
			info.value.version === skippedVersion.value ? messages.foundSkipped : messages.foundVersion,
			{ version: info.value.version },
		)
	if (checkedThisSession.value) return formatMessage(messages.upToDate)
	return ''
})

onMounted(() => {
	if (!checkedThisSession.value) void check()
})
</script>
<template>
	<div class="flex flex-col gap-6">
		<div class="flex items-center justify-between gap-4">
			<div class="min-w-0">
				<h3 class="m-0 text-lg font-semibold text-contrast">gecl {{ version }}</h3>
				<p class="m-0 mt-1" aria-live="polite">
					<span v-if="status">{{ status }}</span>
					<span v-if="status && lastCheckedLabel && !checking" class="text-secondary">
						· {{ formatMessage(messages.lastChecked, { time: lastCheckedLabel }) }}</span
					>
					<span v-else-if="!status && lastCheckedLabel" class="text-secondary">{{
						formatMessage(messages.lastChecked, { time: lastCheckedLabel })
					}}</span>
				</p>
			</div>
			<Button :disabled="busy" class="shrink-0" @click="check">
				<RefreshCwIcon :class="{ 'animate-spin': checking }" />
				{{ formatMessage(messages.checkForUpdates) }}
			</Button>
		</div>

		<p v-if="checkError" role="alert" class="m-0 break-words text-red">
			{{ formatMessage(messages.checkFailed, { error: checkError }) }}
		</p>

		<section
			v-if="info"
			:aria-label="formatMessage(messages.newVersion)"
			class="flex flex-col gap-3 border-0 border-t border-solid border-surface-5 pt-5"
		>
			<div class="flex items-center justify-between gap-4">
				<h3 class="m-0 text-lg font-semibold text-contrast">gecl {{ info.version }}</h3>
				<div class="flex shrink-0 items-center gap-2">
					<Button v-if="phase === 'idle'" @click="openUrl(info.pageUrl)"
						>{{ formatMessage(messages.releasePage) }} <ExternalIcon
					/></Button>
					<Button
						v-if="phase === 'downloading'"
						type="outlined"
						:disabled="cancelling"
						@click="cancel"
						>{{
							formatMessage(cancelling ? updateMessages.cancelling : updateMessages.cancel)
						}}</Button
					>
					<Button type="colored" color="brand" :disabled="phase !== 'idle'" @click="install">{{
						formatMessage(error && phase === 'idle' ? updateMessages.retry : updateMessages.update)
					}}</Button>
				</div>
			</div>
			<div
				v-if="info.notes.trim() && phase === 'idle'"
				class="max-h-48 overflow-y-auto whitespace-pre-wrap break-words text-sm"
			>
				{{ info.notes.trim() }}
			</div>
			<ProgressBar
				v-if="phase !== 'idle'"
				:progress="progress.done"
				:max="Math.max(progress.total, 1)"
				full-width
				:label="
					phase === 'installing'
						? installingLabel()
						: downloadProgressLabel(progress.done, progress.total)
				"
			/>
			<p v-if="error" role="alert" class="m-0 break-words text-red">{{ error }}</p>
		</section>

		<div
			class="flex items-center justify-between gap-4 border-0 border-t border-solid border-surface-5 pt-5"
		>
			<h3 id="gecl-auto-update-check" class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.autoCheck) }}
			</h3>
			<Toggle
				id="gecl-auto-update-check-toggle"
				v-model="autoCheckEnabled"
				aria-labelledby="gecl-auto-update-check"
			/>
		</div>
	</div>
</template>
