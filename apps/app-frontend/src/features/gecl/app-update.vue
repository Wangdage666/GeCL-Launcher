<script setup lang="ts">
import { Button, NewModal, ProgressBar, useVIntl } from '@modrinth/ui'
import { onMounted, ref } from 'vue'

import {
	downloadProgressLabel,
	installingLabel,
	updateMessages,
	useAppUpdate,
} from './use-app-update'

const { formatMessage } = useVIntl()

const modal = ref<InstanceType<typeof NewModal>>()
const {
	info,
	phase,
	progress,
	error,
	cancelling,
	autoCheck,
	skippedVersion,
	check,
	install,
	cancel,
	skipVersion,
} = useAppUpdate()

onMounted(async () => {
	if (!autoCheck.value) return
	const update = await check()
	if (update && update.version !== skippedVersion.value) modal.value?.show()
})

function skip() {
	skipVersion()
	modal.value?.hide()
}

async function dismiss() {
	if (phase.value === 'downloading') await cancel()
	else modal.value?.hide()
}
</script>
<template>
	<NewModal
		ref="modal"
		:header="formatMessage(updateMessages.found)"
		width="32rem"
		:closable="phase === 'idle'"
		:close-on-esc="phase === 'idle'"
		:close-on-click-outside="false"
		:before-hide="() => phase === 'idle'"
	>
		<div v-if="info" class="flex flex-col gap-3">
			<p class="m-0 text-contrast">
				{{
					formatMessage(updateMessages.available, { version: info.version, current: info.current })
				}}
			</p>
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
		</div>
		<template #actions>
			<div class="flex items-center justify-end gap-2">
				<Button v-if="phase === 'idle'" type="quiet" class="mr-auto" @click="skip">{{
					formatMessage(updateMessages.skip)
				}}</Button>
				<Button type="outlined" :disabled="phase === 'installing' || cancelling" @click="dismiss">{{
					formatMessage(
						phase === 'downloading'
							? cancelling
								? updateMessages.cancelling
								: updateMessages.cancel
							: updateMessages.later,
					)
				}}</Button>
				<Button type="colored" color="brand" :disabled="phase !== 'idle'" @click="install">{{
					formatMessage(error && phase === 'idle' ? updateMessages.retry : updateMessages.update)
				}}</Button>
			</div>
		</template>
	</NewModal>
</template>
