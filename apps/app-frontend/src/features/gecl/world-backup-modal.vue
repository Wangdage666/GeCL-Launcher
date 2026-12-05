<script setup lang="ts">
import { Button, defineMessages, Input, NewModal, ProgressBar, useVIntl } from '@modrinth/ui'
import { Channel, invoke } from '@tauri-apps/api/core'
import { join } from '@tauri-apps/api/path'
import { open } from '@tauri-apps/plugin-dialog'
import { ref } from 'vue'
import type { SingleplayerWorld } from '@/helpers/worlds'

const props = defineProps<{ instanceId: string; worlds: SingleplayerWorld[] }>()
const emit = defineEmits<{ restored: [] }>()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	backupFilter: { id: 'gecl.world-backup.filter', defaultMessage: '世界备份' },
	restoreDone: { id: 'gecl.world-backup.restore-done', defaultMessage: '恢复完成' },
	backupDone: { id: 'gecl.world-backup.backup-done', defaultMessage: '备份完成：{path}' },
	restoreHeader: { id: 'gecl.world-backup.restore-header', defaultMessage: '恢复存档' },
	backupHeader: { id: 'gecl.world-backup.backup-header', defaultMessage: '备份存档' },
	world: { id: 'gecl.world-backup.world', defaultMessage: '世界' },
	chooseFile: { id: 'gecl.world-backup.choose-file', defaultMessage: '选择备份文件' },
	chooseLocation: { id: 'gecl.world-backup.choose-location', defaultMessage: '选择备份位置' },
	pickFile: { id: 'gecl.world-backup.pick-file', defaultMessage: '选择文件' },
	pickFolder: { id: 'gecl.world-backup.pick-folder', defaultMessage: '选择文件夹' },
	overwriteWarning: {
		id: 'gecl.world-backup.overwrite-warning',
		defaultMessage: '将覆盖所选世界，当前存档会先另存一份。',
	},
	restoring: { id: 'gecl.world-backup.restoring', defaultMessage: '正在恢复' },
	backingUp: { id: 'gecl.world-backup.backing-up', defaultMessage: '正在备份' },
	recovery: { id: 'gecl.world-backup.recovery', defaultMessage: '恢复前副本：{path}' },
	cancelling: { id: 'gecl.world-backup.cancelling', defaultMessage: '正在取消…' },
	cancel: { id: 'gecl.world-backup.cancel', defaultMessage: '取消' },
	close: { id: 'gecl.world-backup.close', defaultMessage: '关闭' },
	restoreAndOverwrite: {
		id: 'gecl.world-backup.restore-and-overwrite',
		defaultMessage: '恢复并覆盖',
	},
	backup: { id: 'gecl.world-backup.backup', defaultMessage: '备份' },
})
const modal = ref<InstanceType<typeof NewModal>>()
const world = ref('')
const restore = ref(false)
const directory = ref('')
const archive = ref('')
const busy = ref(false)
const cancelling = ref(false)
const error = ref('')
const completed = ref('')
const recovery = ref('')
const progress = ref({ done: 0, total: 1 })
let jobId = ''
async function show(selected?: SingleplayerWorld, restoring = false) {
	world.value = selected?.path ?? props.worlds[0]?.path ?? ''
	restore.value = restoring
	archive.value = ''
	error.value = ''
	completed.value = ''
	recovery.value = ''
	directory.value = (await invoke<string | null>('plugin:gecl|world_backup_directory')) ?? ''
	modal.value?.show()
}
async function choose() {
	const selected = await open(
		restore.value
			? {
					multiple: false,
					filters: [{ name: formatMessage(messages.backupFilter), extensions: ['zip'] }],
					defaultPath: directory.value || undefined,
				}
			: { multiple: false, directory: true, defaultPath: directory.value || undefined },
	)
	if (typeof selected !== 'string') return
	if (restore.value) archive.value = selected
	else directory.value = selected
}
async function run() {
	error.value = ''
	completed.value = ''
	recovery.value = ''
	cancelling.value = false
	if (!world.value || !(restore.value ? archive.value : directory.value)) return
	busy.value = true
	jobId = crypto.randomUUID()
	progress.value = { done: 0, total: 1 }
	try {
		const timestamp = new Date()
			.toISOString()
			.replaceAll(/[:.]/g, '-')
			.replace('T', '_')
			.replace('Z', '')
		const path = restore.value
			? archive.value
			: await join(directory.value, `${world.value}_${timestamp}.zip`)
		const onProgress = new Channel<{ done: number; total: number }>()
		onProgress.onmessage = (value) => {
			progress.value = value
		}
		const result = await invoke<{ path: string; recovery: string | null }>(
			'plugin:gecl|world_backup',
			{
				jobId,
				instanceId: props.instanceId,
				world: world.value,
				archive: path,
				restore: restore.value,
				onProgress,
			},
		)
		completed.value = restore.value
			? formatMessage(messages.restoreDone)
			: formatMessage(messages.backupDone, { path: result.path })
		recovery.value = result.recovery ?? ''
		if (restore.value) emit('restored')
	} catch (value) {
		error.value =
			value instanceof Error
				? value.message
				: String((value as { message?: string })?.message ?? value)
	} finally {
		busy.value = false
		jobId = ''
	}
}
async function cancel() {
	if (busy.value && jobId) {
		cancelling.value = true
		await invoke('plugin:gecl|cancel_world_backup', { jobId })
	} else modal.value?.hide()
}
defineExpose({ show })
</script>
<template>
	<NewModal
		ref="modal"
		:header="formatMessage(restore ? messages.restoreHeader : messages.backupHeader)"
		width="36rem"
		:closable="!busy"
		:close-on-esc="!busy"
		:close-on-click-outside="!busy"
		:before-hide="() => !busy"
	>
		<div class="flex flex-col gap-4">
			<label for="backup-world" class="font-semibold text-contrast">{{
				formatMessage(messages.world)
			}}</label>
			<select
				id="backup-world"
				style="appearance: auto; background-image: none"
				v-model="world"
				:disabled="busy"
				class="rounded-lg border border-solid border-surface-5 bg-surface-3 p-2 text-contrast"
			>
				<option v-for="item in worlds" :key="item.path" :value="item.path">{{ item.name }}</option>
			</select>
			<div class="flex min-w-0 items-center gap-2">
				<Input
					:model-value="restore ? archive : directory"
					readonly
					:placeholder="formatMessage(restore ? messages.chooseFile : messages.chooseLocation)"
					wrapper-class="min-w-0 flex-1"
				/><Button type="outlined" :disabled="busy" @click="choose">{{
					formatMessage(restore ? messages.pickFile : messages.pickFolder)
				}}</Button>
			</div>
			<p v-if="restore" class="m-0 text-orange">{{ formatMessage(messages.overwriteWarning) }}</p>
			<ProgressBar
				v-if="busy"
				:progress="progress.done"
				:max="Math.max(progress.total, 1)"
				full-width
				show-progress
				:label="formatMessage(restore ? messages.restoring : messages.backingUp)"
			/>
			<p v-if="error" role="alert" class="m-0 break-words text-red">{{ error }}</p>
			<p v-if="completed" role="status" class="m-0 break-all text-green">{{ completed }}</p>
			<p v-if="recovery" class="m-0 break-all">
				{{ formatMessage(messages.recovery, { path: recovery }) }}
			</p>
		</div>
		<template #actions>
			<div class="flex items-center justify-end gap-2">
				<Button type="outlined" :disabled="cancelling" @click="cancel">{{
					formatMessage(
						busy ? (cancelling ? messages.cancelling : messages.cancel) : messages.close,
					)
				}}</Button>
				<Button
					type="colored"
					color="brand"
					:disabled="busy || !world || !(restore ? archive : directory)"
					@click="run"
					>{{ formatMessage(restore ? messages.restoreAndOverwrite : messages.backup) }}</Button
				>
			</div>
		</template>
	</NewModal>
</template>
