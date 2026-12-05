<script setup>
import {
	CheckIcon,
	CopyIcon,
	DropdownIcon,
	FolderOpenIcon,
	HammerIcon,
	LogInIcon,
	UpdatedIcon,
	WrenchIcon,
	XIcon,
} from '@modrinth/assets'
import {
	Button,
	ButtonLink,
	Collapsible,
	defineMessages,
	IconButton,
	injectNotificationManager,
	useVIntl,
	IntlFormatted,
} from '@modrinth/ui'
import { computed, ref } from 'vue'

import { ChatIcon } from '@/assets/icons'
import ModalWrapper from '@/components/ui/modal/ModalWrapper.vue'
import { handleSevereError } from '@/composables/use-error.js'
import { trackEvent } from '@/helpers/analytics'
import { injectMinecraftAccounts } from '@/features/minecraft-accounts/context'
import { install_existing_instance } from '@/helpers/install'
import { cancel_directory_change } from '@/helpers/settings.ts'
import { showAppDbBackupsFolder } from '@/helpers/utils.js'

const { handleError } = injectNotificationManager()
const { formatMessage } = useVIntl()

const messages = defineMessages({
	openBackupsFolder: {
		id: 'app.error.state-init.open-backups-folder',
		defaultMessage: 'Open backups folder',
	},
	titleGeneric: { id: 'gecl.error.title.generic', defaultMessage: '发生错误' },
	titleMinecraftAuth: {
		id: 'gecl.error.title.minecraft-auth',
		defaultMessage: '无法登录 Minecraft',
	},
	titleDirectoryMove: { id: 'gecl.error.title.directory-move', defaultMessage: '无法更改应用目录' },
	titleNoLoader: { id: 'gecl.error.title.no-loader', defaultMessage: '未选择加载器' },
	titleStateInit: { id: 'gecl.error.title.state-init', defaultMessage: 'gecl 初始化失败' },
	noErrorDetails: { id: 'gecl.error.no-details', defaultMessage: '未提供错误信息。' },
	networkHeading: { id: 'gecl.error.network.heading', defaultMessage: '网络连接异常' },
	networkBody: {
		id: 'gecl.error.network.body',
		defaultMessage:
			'gecl 无法连接微软服务器。请检查网络后重试；若仍然失败，可参阅<link>上游故障排查文档</link>进行排查。',
	},
	refusedBody: {
		id: 'gecl.error.refused.body',
		defaultMessage:
			'连接 Microsoft、Xbox 或 Minecraft 服务时，请求被拒绝。请检查防火墙、代理和 hosts 文件，也可参阅<link>上游故障排查文档</link>了解处理步骤。',
	},
	otherAccountHeading: {
		id: 'gecl.error.other-account.heading',
		defaultMessage: '尝试其他微软账户',
	},
	otherAccountBody: {
		id: 'gecl.error.other-account.body',
		defaultMessage: '请确认当前账户是否拥有 Minecraft；你可能使用了另一个微软账户购买游戏。',
	},
	switchAccount: { id: 'gecl.error.switch-account', defaultMessage: '更换账户' },
	gamePassHeading: {
		id: 'gecl.error.game-pass.heading',
		defaultMessage: '使用 PC Game Pass、从基岩版转来，或刚购买游戏？',
	},
	gamePassBody: {
		id: 'gecl.error.game-pass.body',
		defaultMessage: '请先登录<link>Minecraft 官方启动器</link>，完成账户设置后再回到 gecl 登录。',
	},
	signInAgain: { id: 'gecl.error.sign-in-again', defaultMessage: '重新登录' },
	permissionHeading: { id: 'gecl.error.permission.heading', defaultMessage: '检查目录权限' },
	permissionBody: {
		id: 'gecl.error.permission.body',
		defaultMessage: 'gecl 无法写入所选目录。请调整目录权限后重试，或取消更改目录。',
	},
	spaceHeading: { id: 'gecl.error.space.heading', defaultMessage: '磁盘空间不足' },
	spaceBody: {
		id: 'gecl.error.space.body',
		defaultMessage: '所选目录所在磁盘的空间不足。请释放空间后重试，或取消更改目录。',
	},
	moveFailedBody: {
		id: 'gecl.error.move-failed.body',
		defaultMessage: '无法将数据迁移到所选目录。请保留诊断信息以便排查，或取消更改目录。',
	},
	retryMove: { id: 'gecl.error.retry-move', defaultMessage: '重试迁移' },
	cancelMove: { id: 'gecl.error.cancel-move', defaultMessage: '取消迁移' },
	stateInitBody: {
		id: 'gecl.error.state-init.body',
		defaultMessage: 'gecl 加载失败，可能有文件损坏或关键文件缺失。',
	},
	stateInitSteps: { id: 'gecl.error.state-init.steps', defaultMessage: '可尝试以下方法：' },
	stateInitNetwork: {
		id: 'gecl.error.state-init.network',
		defaultMessage: '检查网络连接，然后重启应用。',
	},
	stateInitReinstall: { id: 'gecl.error.state-init.reinstall', defaultMessage: '重新下载应用。' },
	noLoaderBody: {
		id: 'gecl.error.no-loader.body',
		defaultMessage: '未找到此游戏版本的加载器版本。',
	},
	noLoaderAction: {
		id: 'gecl.error.no-loader.action',
		defaultMessage: '请点击下方按钮修复游戏版本。',
	},
	repairInstance: { id: 'gecl.error.repair-instance', defaultMessage: '修复游戏版本' },
	supportNote: {
		id: 'gecl.error.support-note',
		defaultMessage:
			'若问题仍未解决，可参考<link>上游支持页面</link>。gecl 是独立衍生版；反馈问题时请说明版本，并附上下方诊断信息。',
	},
	upstreamHelp: { id: 'gecl.error.upstream-help', defaultMessage: '查看上游帮助' },
	close: { id: 'gecl.error.close', defaultMessage: '关闭' },
	diagnostics: { id: 'gecl.error.diagnostics', defaultMessage: '诊断信息' },
	copyDiagnostics: { id: 'gecl.error.copy-diagnostics', defaultMessage: '复制诊断信息' },
})

const errorModal = ref()
const error = ref()
const closable = ref(true)
const errorCollapsed = ref(false)

const title = ref(messages.titleGeneric)
const errorType = ref('unknown')
const supportLink = ref('https://support.modrinth.com')
const metadata = ref({})

defineExpose({
	async show(errorVal, context, canClose = true, source = null) {
		closable.value = canClose

		if (errorVal.code?.startsWith('minecraft_auth_')) {
			title.value = messages.titleMinecraftAuth
			errorType.value = 'minecraft_auth'
			supportLink.value =
				'https://support.modrinth.com/en/articles/9038231-minecraft-sign-in-issues'

			if (errorVal.code === 'minecraft_auth_network') {
				metadata.value.network = true
			}
			if (errorVal.code === 'minecraft_auth_connection_refused') {
				metadata.value.hostsFile = true
			}
		} else if (errorVal.code?.startsWith('directory_move_')) {
			title.value = messages.titleDirectoryMove
			errorType.value = 'directory_move'
			supportLink.value = 'https://support.modrinth.com'

			if (errorVal.code === 'directory_move_permission_denied') {
				metadata.value.readOnly = true
			}

			if (errorVal.code === 'directory_move_no_space') {
				metadata.value.notEnoughSpace = true
			}
		} else if (errorVal.code === 'no_loader_version') {
			title.value = messages.titleNoLoader
			errorType.value = 'no_loader_version'
			supportLink.value = 'https://support.modrinth.com'
			metadata.value.instanceId = context.instanceId
		} else if (source === 'state_init') {
			title.value = messages.titleStateInit
			errorType.value = 'state_init'
			supportLink.value = 'https://support.modrinth.com'
		} else {
			title.value = messages.titleGeneric
			errorType.value = 'unknown'
			supportLink.value = 'https://support.modrinth.com'
			metadata.value = {}
		}

		error.value = errorVal
		errorModal.value.show()
	},
})

const minecraftAccounts = injectMinecraftAccounts()
const loadingMinecraft = ref(false)
async function loginMinecraft() {
	try {
		loadingMinecraft.value = true
		errorModal.value.hide()
		await minecraftAccounts.value?.login()

		await trackEvent('AccountLogIn', { source: 'ErrorModal' })
		loadingMinecraft.value = false
		errorModal.value.hide()
	} catch (err) {
		loadingMinecraft.value = false
		handleSevereError(err)
	}
}

async function cancelDirectoryChange() {
	try {
		await cancel_directory_change()
		window.location.reload()
	} catch (err) {
		handleError(err)
	}
}

function retryDirectoryChange() {
	window.location.reload()
}

async function openDbBackupsFolder() {
	await showAppDbBackupsFolder().catch(handleError)
}

const loadingRepair = ref(false)
async function repairInstance() {
	loadingRepair.value = true
	try {
		await install_existing_instance(metadata.value.instanceId, false)
		errorModal.value.hide()
	} catch (err) {
		handleSevereError(err)
	}
	loadingRepair.value = false
}

const hasDebugInfo = computed(
	() =>
		errorType.value === 'directory_move' ||
		errorType.value === 'minecraft_auth' ||
		errorType.value === 'state_init' ||
		errorType.value === 'no_loader_version',
)

const debugInfo = computed(
	() => error.value.message ?? error.value ?? formatMessage(messages.noErrorDetails),
)

const copied = ref(false)

async function copyToClipboard(text) {
	await navigator.clipboard.writeText(text)
	copied.value = true
	setTimeout(() => {
		copied.value = false
	}, 3000)
}
</script>

<template>
	<ModalWrapper ref="errorModal" :header="formatMessage(title)" :closable="closable">
		<div class="modal-body max-w-[550px]">
			<div class="markdown-body">
				<template v-if="errorType === 'minecraft_auth'">
					<template v-if="metadata.network">
						<h3>{{ formatMessage(messages.networkHeading) }}</h3>
						<p>
							<IntlFormatted :message-id="messages.networkBody">
								<template #link="{ children }">
									<a
										href="https://support.modrinth.com/en/articles/9038231-minecraft-sign-in-issues#h_e71a5f805f"
										><component :is="() => children"
									/></a>
								</template>
							</IntlFormatted>
						</p>
					</template>
					<template v-else-if="metadata.hostsFile">
						<h3>{{ formatMessage(messages.networkHeading) }}</h3>
						<p>
							<IntlFormatted :message-id="messages.refusedBody">
								<template #link="{ children }">
									<a
										href="https://support.modrinth.com/en/articles/9038231-minecraft-sign-in-issues#h_d694a29256"
										><component :is="() => children"
									/></a>
								</template>
							</IntlFormatted>
						</p>
					</template>
					<template v-else>
						<h3>{{ formatMessage(messages.otherAccountHeading) }}</h3>
						<p>{{ formatMessage(messages.otherAccountBody) }}</p>
						<div class="cta-button">
							<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
								<LogInIcon /> {{ formatMessage(messages.switchAccount) }}
							</button>
						</div>
						<h3>{{ formatMessage(messages.gamePassHeading) }}</h3>
						<p>
							<IntlFormatted :message-id="messages.gamePassBody">
								<template #link="{ children }">
									<a href="https://www.minecraft.net/en-us/download"
										><component :is="() => children"
									/></a>
								</template>
							</IntlFormatted>
						</p>
					</template>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingMinecraft" @click="loginMinecraft">
							<LogInIcon /> {{ formatMessage(messages.signInAgain) }}
						</button>
					</div>
				</template>
				<template v-if="errorType === 'directory_move'">
					<template v-if="metadata.readOnly">
						<h3>{{ formatMessage(messages.permissionHeading) }}</h3>
						<p>{{ formatMessage(messages.permissionBody) }}</p>
					</template>
					<template v-else-if="metadata.notEnoughSpace">
						<h3>{{ formatMessage(messages.spaceHeading) }}</h3>
						<p>{{ formatMessage(messages.spaceBody) }}</p>
					</template>
					<template v-else>
						<p>{{ formatMessage(messages.moveFailedBody) }}</p>
					</template>

					<div class="cta-button">
						<button class="btn" @click="retryDirectoryChange">
							<UpdatedIcon /> {{ formatMessage(messages.retryMove) }}
						</button>
						<button class="btn btn-danger" @click="cancelDirectoryChange">
							<XIcon /> {{ formatMessage(messages.cancelMove) }}
						</button>
					</div>
				</template>
				<template v-else-if="errorType === 'state_init'">
					<p>{{ formatMessage(messages.stateInitBody) }}</p>
					<p>{{ formatMessage(messages.stateInitSteps) }}</p>
					<ul>
						<li>{{ formatMessage(messages.stateInitNetwork) }}</li>
						<li>{{ formatMessage(messages.stateInitReinstall) }}</li>
					</ul>
				</template>
				<template v-else-if="errorType === 'no_loader_version'">
					<p>{{ formatMessage(messages.noLoaderBody) }}</p>
					<p>{{ formatMessage(messages.noLoaderAction) }}</p>
					<div class="cta-button">
						<button class="btn btn-primary" :disabled="loadingRepair" @click="repairInstance">
							<HammerIcon /> {{ formatMessage(messages.repairInstance) }}
						</button>
					</div>
				</template>
				<template v-else>
					{{ debugInfo }}
				</template>
				<template v-if="hasDebugInfo">
					<div class="w-full h-[1px] bg-surface-5 mb-3"></div>
					<p>
						<IntlFormatted :message-id="messages.supportNote">
							<template #link="{ children }">
								<a :href="supportLink"><component :is="() => children" /></a>
							</template>
						</IntlFormatted>
					</p>
				</template>
			</div>
			<div class="flex items-center gap-2">
				<ButtonLink :href="supportLink" @click="errorModal.hide()"
					><ChatIcon /> {{ formatMessage(messages.upstreamHelp) }}</ButtonLink
				>
				<Button v-if="closable" @click="errorModal.hide()"
					><XIcon /> {{ formatMessage(messages.close) }}</Button
				>
			</div>
			<template v-if="hasDebugInfo">
				<div class="flex flex-col gap-2">
					<div class="w-full h-[1px] bg-surface-5"></div>

					<div class="overflow-clip">
						<button
							class="flex items-center justify-between w-full bg-transparent border-0 py-4 cursor-pointer"
							@click="errorCollapsed = !errorCollapsed"
						>
							<span class="flex items-center gap-2 text-contrast font-extrabold m-0">
								<WrenchIcon class="h-4 w-4" /> {{ formatMessage(messages.diagnostics) }}
							</span>
							<DropdownIcon
								class="h-5 w-5 text-secondary transition-transform"
								:class="{ 'rotate-180': !errorCollapsed }"
							/>
						</button>
						<Collapsible :collapsed="errorCollapsed">
							<div
								class="p-3 bg-surface-2 rounded-2xl text-xs grid grid-cols-[1fr_auto] max-w-full items-start"
							>
								<div
									class="m-0 p-0 rounded-none bg-transparent text-sm font-mono break-words overflow-auto"
								>
									{{ debugInfo }}
									<button class="btn" @click="openDbBackupsFolder">
										<FolderOpenIcon aria-hidden="true" />
										{{ formatMessage(messages.openBackupsFolder) }}
									</button>
								</div>
								<IconButton
									v-tooltip="formatMessage(messages.copyDiagnostics)"
									:label="formatMessage(messages.copyDiagnostics)"
									:disabled="copied"
									@click="copyToClipboard(debugInfo)"
								>
									<template v-if="copied"> <CheckIcon class="text-green" /> </template>
									<template v-else> <CopyIcon /> </template>
								</IconButton>
							</div>
						</Collapsible>
					</div>
				</div>
			</template>
		</div>
	</ModalWrapper>
</template>

<style>
.light-mode {
	--color-orange-bg: rgba(255, 163, 71, 0.2);
}

.dark-mode,
.oled-mode {
	--color-orange-bg: rgba(224, 131, 37, 0.2);
}
</style>

<style scoped lang="scss">
.cta-button {
	display: flex;
	align-items: center;
	justify-content: center;
	padding: 0.5rem;
	gap: 0.5rem;
}

.warning-banner {
	display: flex;
	flex-direction: column;
	gap: 0.5rem;
	padding: var(--gap-lg);
	background-color: var(--color-orange-bg);
	border: 2px solid var(--color-orange);
	border-radius: var(--radius-md);
	margin-bottom: 1rem;
}

.warning-banner__title {
	display: flex;
	align-items: center;
	gap: 0.5rem;
	font-weight: 700;

	svg {
		color: var(--color-orange);
		height: 1.5rem;
		width: 1.5rem;
	}
}

.modal-body {
	display: flex;
	flex-direction: column;
	gap: var(--gap-md);
}

.markdown-body {
	overflow: auto;
}
</style>
