<script setup lang="ts">
import { CopyIcon, PaletteIcon, PlusIcon, SaveIcon, TrashIcon, UploadIcon } from '@modrinth/assets'
import {
	Avatar,
	Button,
	Combobox,
	defineMessages,
	injectNotificationManager,
	Input,
	type MessageDescriptor,
	Toggle,
	useVIntl,
} from '@modrinth/ui'
import { useQueryClient } from '@tanstack/vue-query'
import { open } from '@tauri-apps/plugin-dialog'
import { computed, onMounted, ref, watch } from 'vue'

import IconEditorModal from '@/components/ui/instance_settings/icon-editor-modal/index.vue'
import {
	getLanAddress,
	getServerProperties,
	localServers,
	setServerProperties,
	syncServerIcon,
} from '@/features/gecl/server/store'
import { edit_icon, getInstanceIconUrl } from '@/helpers/instance'

import { injectInstancePage } from '../instance-context'
import { instanceKeys } from '../query-options'

const { formatMessage } = useVIntl()
const { handleError, addNotification } = injectNotificationManager()
const queryClient = useQueryClient()
const instancePage = injectInstancePage()
const instanceId = instancePage.instanceId

const messages = defineMessages({
	icon: { id: 'gecl.server.settings.icon', defaultMessage: '服务器图标' },
	iconNote: {
		id: 'gecl.server.settings.icon-note',
		defaultMessage:
			'显示在 gecl 中，同时作为 server-icon.png 显示在玩家的多人游戏列表里，重启服务器后生效。',
	},
	uploadIcon: { id: 'gecl.server.settings.upload-icon', defaultMessage: '上传图片' },
	createIcon: { id: 'gecl.server.settings.create-icon', defaultMessage: '生成图标' },
	removeIcon: { id: 'gecl.server.settings.remove-icon', defaultMessage: '移除' },
	iconSaved: { id: 'gecl.server.settings.icon-saved', defaultMessage: '服务器图标已更新' },
	connection: { id: 'gecl.server.settings.connection', defaultMessage: '连接地址' },
	localAddress: { id: 'gecl.server.settings.local-address', defaultMessage: '本机' },
	lanAddress: { id: 'gecl.server.settings.lan-address', defaultMessage: '局域网' },
	connectionNote: {
		id: 'gecl.server.settings.connection-note',
		defaultMessage: '同一局域网的玩家可用局域网地址加入；跨网络联机需要端口转发或内网穿透。',
	},
	copy: { id: 'gecl.server.settings.copy', defaultMessage: '复制' },
	copied: { id: 'gecl.server.settings.copied', defaultMessage: '已复制地址' },
	runtime: { id: 'gecl.server.settings.runtime', defaultMessage: 'Java 与内存' },
	runtimeNote: {
		id: 'gecl.server.settings.runtime-note',
		defaultMessage: '服务器使用这个游戏版本的 Java、内存、JVM 参数和环境变量设置。',
	},
	openRuntime: { id: 'gecl.server.settings.open-runtime', defaultMessage: '调整 Java 与内存' },
	general: { id: 'gecl.server.settings.general', defaultMessage: '常规' },
	gameplay: { id: 'gecl.server.settings.gameplay', defaultMessage: '游戏规则' },
	world: { id: 'gecl.server.settings.world', defaultMessage: '世界' },
	performance: { id: 'gecl.server.settings.performance', defaultMessage: '性能' },
	allProperties: { id: 'gecl.server.settings.all-properties', defaultMessage: '全部属性' },
	allPropertiesNote: {
		id: 'gecl.server.settings.all-properties-note',
		defaultMessage: '直接编辑 server.properties 中的其他键值。',
	},
	addProperty: { id: 'gecl.server.settings.add-property', defaultMessage: '添加属性' },
	removeProperty: { id: 'gecl.server.settings.remove-property', defaultMessage: '删除属性' },
	key: { id: 'gecl.server.settings.key', defaultMessage: '键' },
	value: { id: 'gecl.server.settings.value', defaultMessage: '值' },
	save: { id: 'gecl.server.settings.save', defaultMessage: '保存设置' },
	saving: { id: 'gecl.server.settings.saving', defaultMessage: '正在保存…' },
	saved: { id: 'gecl.server.settings.saved', defaultMessage: '服务器设置已保存' },
	restartNote: { id: 'gecl.server.settings.restart-note', defaultMessage: '重启服务器后生效。' },
	unsaved: { id: 'gecl.server.settings.unsaved', defaultMessage: '有未保存的更改' },
	motd: { id: 'gecl.server.prop.motd', defaultMessage: '服务器描述（MOTD）' },
	serverPort: { id: 'gecl.server.prop.server-port', defaultMessage: '端口' },
	maxPlayers: { id: 'gecl.server.prop.max-players', defaultMessage: '最大玩家数' },
	onlineMode: { id: 'gecl.server.prop.online-mode', defaultMessage: '正版验证' },
	onlineModeHint: {
		id: 'gecl.server.prop.online-mode-hint',
		defaultMessage: '关闭后离线账户也能加入，但任何人都可以冒用玩家名。',
	},
	whiteList: { id: 'gecl.server.prop.white-list', defaultMessage: '启用白名单' },
	enforceWhitelist: {
		id: 'gecl.server.prop.enforce-whitelist',
		defaultMessage: '强制白名单（踢出不在名单中的玩家）',
	},
	gamemode: { id: 'gecl.server.prop.gamemode', defaultMessage: '默认游戏模式' },
	forceGamemode: { id: 'gecl.server.prop.force-gamemode', defaultMessage: '强制游戏模式' },
	difficulty: { id: 'gecl.server.prop.difficulty', defaultMessage: '难度' },
	hardcore: { id: 'gecl.server.prop.hardcore', defaultMessage: '极限模式' },
	pvp: { id: 'gecl.server.prop.pvp', defaultMessage: '允许 PVP' },
	allowFlight: { id: 'gecl.server.prop.allow-flight', defaultMessage: '允许飞行' },
	spawnProtection: { id: 'gecl.server.prop.spawn-protection', defaultMessage: '出生点保护半径' },
	commandBlock: { id: 'gecl.server.prop.enable-command-block', defaultMessage: '启用命令方块' },
	idleTimeout: {
		id: 'gecl.server.prop.player-idle-timeout',
		defaultMessage: '挂机踢出时间（分钟，0 为不踢出）',
	},
	levelName: { id: 'gecl.server.prop.level-name', defaultMessage: '世界文件夹名' },
	levelSeed: { id: 'gecl.server.prop.level-seed', defaultMessage: '世界种子' },
	levelType: { id: 'gecl.server.prop.level-type', defaultMessage: '世界类型' },
	generateStructures: { id: 'gecl.server.prop.generate-structures', defaultMessage: '生成结构' },
	allowNether: { id: 'gecl.server.prop.allow-nether', defaultMessage: '允许进入下界' },
	maxWorldSize: { id: 'gecl.server.prop.max-world-size', defaultMessage: '世界边界半径' },
	viewDistance: { id: 'gecl.server.prop.view-distance', defaultMessage: '视距（区块）' },
	simulationDistance: {
		id: 'gecl.server.prop.simulation-distance',
		defaultMessage: '模拟距离（区块）',
	},
	maxTickTime: {
		id: 'gecl.server.prop.max-tick-time',
		defaultMessage: '卡顿保护时间（毫秒，-1 为关闭）',
	},
	compression: {
		id: 'gecl.server.prop.network-compression-threshold',
		defaultMessage: '网络压缩阈值（字节）',
	},
	syncChunkWrites: { id: 'gecl.server.prop.sync-chunk-writes', defaultMessage: '同步写入区块' },
	survival: { id: 'gecl.server.value.survival', defaultMessage: '生存' },
	creative: { id: 'gecl.server.value.creative', defaultMessage: '创造' },
	adventure: { id: 'gecl.server.value.adventure', defaultMessage: '冒险' },
	spectator: { id: 'gecl.server.value.spectator', defaultMessage: '旁观' },
	peaceful: { id: 'gecl.server.value.peaceful', defaultMessage: '和平' },
	easy: { id: 'gecl.server.value.easy', defaultMessage: '简单' },
	normal: { id: 'gecl.server.value.normal', defaultMessage: '普通' },
	hard: { id: 'gecl.server.value.hard', defaultMessage: '困难' },
	levelNormal: { id: 'gecl.server.value.level-normal', defaultMessage: '默认' },
	levelFlat: { id: 'gecl.server.value.level-flat', defaultMessage: '超平坦' },
	levelLargeBiomes: { id: 'gecl.server.value.level-large-biomes', defaultMessage: '巨型生物群系' },
	levelAmplified: { id: 'gecl.server.value.level-amplified', defaultMessage: '放大化' },
})

type Field =
	| {
			key: string
			label: MessageDescriptor
			kind: 'text' | 'number'
			fallback: string
			hint?: MessageDescriptor
	  }
	| {
			key: string
			label: MessageDescriptor
			kind: 'toggle'
			fallback: string
			hint?: MessageDescriptor
	  }
	| {
			key: string
			label: MessageDescriptor
			kind: 'select'
			fallback: string
			options: [string, MessageDescriptor][]
			hint?: MessageDescriptor
	  }

const GROUPS: { title: MessageDescriptor; fields: Field[] }[] = [
	{
		title: messages.general,
		fields: [
			{ key: 'motd', label: messages.motd, kind: 'text', fallback: 'A Minecraft Server' },
			{ key: 'server-port', label: messages.serverPort, kind: 'number', fallback: '25565' },
			{ key: 'max-players', label: messages.maxPlayers, kind: 'number', fallback: '20' },
			{
				key: 'online-mode',
				label: messages.onlineMode,
				kind: 'toggle',
				fallback: 'true',
				hint: messages.onlineModeHint,
			},
			{ key: 'white-list', label: messages.whiteList, kind: 'toggle', fallback: 'false' },
			{
				key: 'enforce-whitelist',
				label: messages.enforceWhitelist,
				kind: 'toggle',
				fallback: 'false',
			},
		],
	},
	{
		title: messages.gameplay,
		fields: [
			{
				key: 'gamemode',
				label: messages.gamemode,
				kind: 'select',
				fallback: 'survival',
				options: [
					['survival', messages.survival],
					['creative', messages.creative],
					['adventure', messages.adventure],
					['spectator', messages.spectator],
				],
			},
			{ key: 'force-gamemode', label: messages.forceGamemode, kind: 'toggle', fallback: 'false' },
			{
				key: 'difficulty',
				label: messages.difficulty,
				kind: 'select',
				fallback: 'easy',
				options: [
					['peaceful', messages.peaceful],
					['easy', messages.easy],
					['normal', messages.normal],
					['hard', messages.hard],
				],
			},
			{ key: 'hardcore', label: messages.hardcore, kind: 'toggle', fallback: 'false' },
			{ key: 'pvp', label: messages.pvp, kind: 'toggle', fallback: 'true' },
			{ key: 'allow-flight', label: messages.allowFlight, kind: 'toggle', fallback: 'false' },
			{
				key: 'enable-command-block',
				label: messages.commandBlock,
				kind: 'toggle',
				fallback: 'false',
			},
			{ key: 'spawn-protection', label: messages.spawnProtection, kind: 'number', fallback: '16' },
			{ key: 'player-idle-timeout', label: messages.idleTimeout, kind: 'number', fallback: '0' },
		],
	},
	{
		title: messages.world,
		fields: [
			{ key: 'level-name', label: messages.levelName, kind: 'text', fallback: 'world' },
			{ key: 'level-seed', label: messages.levelSeed, kind: 'text', fallback: '' },
			{
				key: 'level-type',
				label: messages.levelType,
				kind: 'select',
				fallback: 'minecraft:normal',
				options: [
					['minecraft:normal', messages.levelNormal],
					['minecraft:flat', messages.levelFlat],
					['minecraft:large_biomes', messages.levelLargeBiomes],
					['minecraft:amplified', messages.levelAmplified],
				],
			},
			{
				key: 'generate-structures',
				label: messages.generateStructures,
				kind: 'toggle',
				fallback: 'true',
			},
			{ key: 'allow-nether', label: messages.allowNether, kind: 'toggle', fallback: 'true' },
			{ key: 'max-world-size', label: messages.maxWorldSize, kind: 'number', fallback: '29999984' },
		],
	},
	{
		title: messages.performance,
		fields: [
			{ key: 'view-distance', label: messages.viewDistance, kind: 'number', fallback: '10' },
			{
				key: 'simulation-distance',
				label: messages.simulationDistance,
				kind: 'number',
				fallback: '10',
			},
			{ key: 'max-tick-time', label: messages.maxTickTime, kind: 'number', fallback: '60000' },
			{
				key: 'network-compression-threshold',
				label: messages.compression,
				kind: 'number',
				fallback: '256',
			},
			{
				key: 'sync-chunk-writes',
				label: messages.syncChunkWrites,
				kind: 'toggle',
				fallback: 'true',
			},
		],
	},
]
const KNOWN = new Set(GROUPS.flatMap((group) => group.fields.map((field) => field.key)))

/** Values from the file; known keys missing from it show their vanilla default. */
const original = ref<Record<string, string>>({})
const values = ref<Record<string, string>>({})
const extras = ref<{ key: string; value: string }[]>([])
const originalExtras = ref('')
const lanAddress = ref<string | null>(null)
const saving = ref(false)

const server = computed(() => localServers.value[instanceId.value])
const port = computed(() => server.value?.port ?? 25565)

function fieldValue(field: Field) {
	return values.value[field.key] ?? field.fallback
}
function setField(field: Field, value: string) {
	values.value = { ...values.value, [field.key]: value }
}
function selectOptions(field: Extract<Field, { kind: 'select' }>) {
	const options = field.options.map(([value, label]) => ({ value, label: formatMessage(label) }))
	const current = fieldValue(field)
	// Older versions use other spellings (e.g. level-type=default); keep them selectable.
	if (!options.some((option) => option.value === current))
		options.unshift({ value: current, label: current })
	return options
}

async function load(id: string) {
	const properties = await getServerProperties(id)
	if (id !== instanceId.value) return
	const known: Record<string, string> = {}
	const others: { key: string; value: string }[] = []
	for (const { key, value } of properties) {
		if (KNOWN.has(key)) known[key] = value
		else others.push({ key, value })
	}
	original.value = known
	values.value = { ...known }
	extras.value = others
	originalExtras.value = JSON.stringify(others)
}

watch(instanceId, (id) => void load(id).catch(handleError), { immediate: true })
onMounted(async () => {
	lanAddress.value = await getLanAddress().catch(() => null)
})

const dirty = computed(
	() =>
		JSON.stringify(values.value) !== JSON.stringify(original.value) ||
		JSON.stringify(extras.value) !== originalExtras.value,
)

async function save() {
	saving.value = true
	try {
		const entries = [
			// Only keys that exist in the file or that the user changed, so unset keys keep the server's own default.
			...Object.entries(values.value).map(([key, value]) => ({ key, value })),
			...extras.value.filter((entry) => entry.key.trim() && !KNOWN.has(entry.key.trim())),
		]
		await setServerProperties(instanceId.value, entries)
		await load(instanceId.value)
		addNotification({
			type: 'success',
			title: formatMessage(messages.saved),
			text: server.value?.running ? formatMessage(messages.restartNote) : undefined,
		})
	} catch (error) {
		handleError(error as Error)
	} finally {
		saving.value = false
	}
}

async function copy(text: string) {
	await navigator.clipboard.writeText(text)
	addNotification({ type: 'success', title: formatMessage(messages.copied), text })
}

const iconEditorModal = ref<InstanceType<typeof IconEditorModal> | null>(null)
const iconBusy = ref(false)
const iconPath = computed(() => instancePage.instance.value.icon_path ?? null)
const iconConfig = computed(() => instancePage.instance.value.icon_config ?? null)

/** Applies an icon change, then mirrors it into the server's server-icon.png. */
async function changeIcon(apply: () => Promise<unknown>) {
	iconBusy.value = true
	try {
		await apply()
		await syncServerIcon(instanceId.value)
		await instancePage.refreshInstance()
		// The navigation bar lists instances from a cached query.
		void queryClient.invalidateQueries({ queryKey: instanceKeys.list() })
		addNotification({
			type: 'success',
			title: formatMessage(messages.iconSaved),
			text: server.value?.running ? formatMessage(messages.restartNote) : undefined,
		})
	} catch (error) {
		handleError(error as Error)
		await instancePage.refreshInstance().catch(() => {})
	} finally {
		iconBusy.value = false
	}
}

async function uploadIcon() {
	const path = await open({
		multiple: false,
		filters: [{ name: 'Image', extensions: ['png', 'jpg', 'jpeg', 'webp', 'gif'] }],
	})
	if (typeof path !== 'string') return
	await changeIcon(() => edit_icon(instanceId.value, path))
}

function removeIcon() {
	void changeIcon(() => edit_icon(instanceId.value, null))
}

function onGeneratedIconSaved() {
	void changeIcon(async () => {})
}

const addresses = computed(() => {
	const list = [{ label: messages.localAddress, address: `localhost:${port.value}` }]
	if (lanAddress.value)
		list.push({ label: messages.lanAddress, address: `${lanAddress.value}:${port.value}` })
	return list
})
</script>

<template>
	<div class="flex flex-col gap-4">
		<IconEditorModal
			ref="iconEditorModal"
			:instance-id="instanceId"
			:config="iconConfig"
			@saved="onGeneratedIconSaved"
		/>
		<section class="flex flex-wrap items-center gap-4 rounded-2xl bg-surface-2 p-5">
			<Avatar
				:src="getInstanceIconUrl(iconPath)"
				:alt="formatMessage(messages.icon)"
				size="72px"
				:tint-by="instanceId"
				no-shadow
			/>
			<div class="flex min-w-0 flex-1 flex-col gap-1">
				<h2 class="m-0 text-lg font-semibold text-contrast">{{ formatMessage(messages.icon) }}</h2>
				<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.iconNote) }}</p>
			</div>
			<div class="flex flex-wrap gap-2">
				<Button :disabled="iconBusy" @click="uploadIcon"
					><UploadIcon />{{ formatMessage(messages.uploadIcon) }}</Button
				>
				<Button :disabled="iconBusy" @click="iconEditorModal?.show()"
					><PaletteIcon />{{ formatMessage(messages.createIcon) }}</Button
				>
				<Button v-if="iconPath" type="quiet" :disabled="iconBusy" @click="removeIcon"
					><TrashIcon />{{ formatMessage(messages.removeIcon) }}</Button
				>
			</div>
		</section>

		<section class="flex flex-col gap-3 rounded-2xl bg-surface-2 p-5">
			<h2 class="m-0 text-lg font-semibold text-contrast">
				{{ formatMessage(messages.connection) }}
			</h2>
			<div v-for="item in addresses" :key="item.address" class="flex items-center gap-3">
				<span class="w-20 shrink-0 text-secondary">{{ formatMessage(item.label) }}</span>
				<code class="rounded-lg bg-surface-4 px-2 py-1 text-contrast">{{ item.address }}</code>
				<Button
					type="transparent"
					:aria-label="formatMessage(messages.copy)"
					@click="copy(item.address)"
					><CopyIcon />{{ formatMessage(messages.copy) }}</Button
				>
			</div>
			<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.connectionNote) }}</p>
		</section>

		<section class="flex flex-wrap items-center justify-between gap-3 rounded-2xl bg-surface-2 p-5">
			<div class="flex flex-col gap-1">
				<h2 class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.runtime) }}
				</h2>
				<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.runtimeNote) }}</p>
			</div>
			<Button @click="instancePage.openSettings(1)">{{
				formatMessage(messages.openRuntime)
			}}</Button>
		</section>

		<section
			v-for="group in GROUPS"
			:key="group.title.id"
			class="flex flex-col gap-4 rounded-2xl bg-surface-2 p-5"
		>
			<h2 class="m-0 text-lg font-semibold text-contrast">{{ formatMessage(group.title) }}</h2>
			<div
				v-for="field in group.fields"
				:key="field.key"
				class="flex flex-wrap items-center justify-between gap-3"
			>
				<div class="flex min-w-0 flex-col gap-0.5">
					<label :for="`server-prop-${field.key}`" class="font-medium text-contrast">{{
						formatMessage(field.label)
					}}</label>
					<span class="text-xs text-secondary"
						>{{ field.key
						}}<template v-if="field.hint"> · {{ formatMessage(field.hint) }}</template></span
					>
				</div>
				<Toggle
					v-if="field.kind === 'toggle'"
					:id="`server-prop-${field.key}`"
					:model-value="fieldValue(field) === 'true'"
					@update:model-value="(on: boolean) => setField(field, on ? 'true' : 'false')"
				/>
				<Combobox
					v-else-if="field.kind === 'select'"
					:model-value="fieldValue(field)"
					class="w-56"
					:options="selectOptions(field)"
					@update:model-value="(value: string) => setField(field, value)"
				/>
				<Input
					v-else
					:id="`server-prop-${field.key}`"
					:model-value="fieldValue(field)"
					:type="field.kind === 'number' ? 'number' : 'text'"
					wrapper-class="w-56"
					@update:model-value="(value: string | number) => setField(field, String(value))"
				/>
			</div>
		</section>

		<section class="flex flex-col gap-3 rounded-2xl bg-surface-2 p-5">
			<div class="flex flex-col gap-1">
				<h2 class="m-0 text-lg font-semibold text-contrast">
					{{ formatMessage(messages.allProperties) }}
				</h2>
				<p class="m-0 text-sm text-secondary">{{ formatMessage(messages.allPropertiesNote) }}</p>
			</div>
			<div v-for="(entry, index) in extras" :key="index" class="flex items-center gap-2">
				<Input
					v-model="entry.key"
					:placeholder="formatMessage(messages.key)"
					wrapper-class="w-72"
				/>
				<Input
					v-model="entry.value"
					:placeholder="formatMessage(messages.value)"
					wrapper-class="flex-1"
				/>
				<Button
					type="transparent"
					:aria-label="formatMessage(messages.removeProperty)"
					@click="extras.splice(index, 1)"
					><TrashIcon
				/></Button>
			</div>
			<div>
				<Button @click="extras.push({ key: '', value: '' })"
					><PlusIcon />{{ formatMessage(messages.addProperty) }}</Button
				>
			</div>
		</section>

		<div
			v-if="dirty || saving"
			class="sticky bottom-4 flex items-center justify-end gap-3 rounded-2xl bg-bg-raised p-3 shadow-lg"
		>
			<span class="text-sm text-orange">{{ formatMessage(messages.unsaved) }}</span>
			<Button type="colored" color="brand" :disabled="!dirty || saving" @click="save"
				><SaveIcon />{{ formatMessage(saving ? messages.saving : messages.save) }}</Button
			>
		</div>
	</div>
</template>
