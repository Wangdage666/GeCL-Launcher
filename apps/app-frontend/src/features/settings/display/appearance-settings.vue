<script setup lang="ts">
import { CheckIcon, ImageIcon, RotateCounterClockwiseIcon, XIcon } from '@modrinth/assets'
import { Button, defineMessages, Toggle, useSavable, useVIntl } from '@modrinth/ui'
import { convertFileSrc } from '@tauri-apps/api/core'
import { open } from '@tauri-apps/plugin-dialog'
import { platform } from '@tauri-apps/plugin-os'
import { computed, onBeforeUnmount, onMounted, reactive, ref, watch } from 'vue'

import { useAppSettings } from '@/composables/use-app-settings'
import { type ColorTheme, isDarkTheme, useTheme } from '@/composables/use-theme'
import {
	ACCENT_PRESETS,
	DEFAULT_VISUAL_PREFERENCES,
	validAccent,
	type VisualPreferences,
} from '@/features/gecl/appearance/palette'
import {
	type Background,
	discardBackground,
	importBackground,
	visualAppearance,
} from '@/features/gecl/appearance/state'
import { injectAppSettingsModal } from '@/features/settings/app-settings-modal/context'

const theme = useTheme()
const { formatMessage } = useVIntl()
const messages = defineMessages({
	modeLight: { id: 'gecl.appearance.mode.light', defaultMessage: '浅色' },
	modeDark: { id: 'gecl.appearance.mode.dark', defaultMessage: '深色' },
	modeOled: { id: 'gecl.appearance.mode.oled', defaultMessage: '纯黑' },
	modeSystem: { id: 'gecl.appearance.mode.system', defaultMessage: '跟随系统' },
	modeRetro: { id: 'gecl.appearance.mode.retro', defaultMessage: '复古' },
	loadFailed: { id: 'gecl.appearance.load-failed', defaultMessage: '无法读取外观设置，请重试' },
	imageFilter: { id: 'gecl.appearance.image-filter', defaultMessage: '图片' },
	importFailed: { id: 'gecl.appearance.import-failed', defaultMessage: '无法导入图片，请更换图片' },
	invalidColor: {
		id: 'gecl.appearance.invalid-color',
		defaultMessage: '请输入六位十六进制颜色，例如 #176fb0',
	},
	saveFailed: { id: 'gecl.appearance.save-failed', defaultMessage: '无法保存外观，请重试' },
	retry: { id: 'gecl.appearance.retry', defaultMessage: '重试' },
	modeHeading: { id: 'gecl.appearance.mode-heading', defaultMessage: '界面模式' },
	accentHeading: { id: 'gecl.appearance.accent-heading', defaultMessage: '主题色' },
	accentPresets: { id: 'gecl.appearance.accent-presets', defaultMessage: '预设主题色' },
	customAccent: { id: 'gecl.appearance.custom-accent', defaultMessage: '自定义' },
	accentCode: { id: 'gecl.appearance.accent-code', defaultMessage: '主题色代码' },
	backgroundHeading: { id: 'gecl.appearance.background-heading', defaultMessage: '背景图片' },
	showBackground: { id: 'gecl.appearance.show-background', defaultMessage: '显示背景图片' },
	backgroundPreview: { id: 'gecl.appearance.background-preview', defaultMessage: '背景效果预览' },
	previewInstance: { id: 'gecl.appearance.preview-instance', defaultMessage: '游戏版本' },
	previewPlay: { id: 'gecl.appearance.preview-play', defaultMessage: '开始游戏' },
	backgroundUnavailable: {
		id: 'gecl.appearance.background-unavailable',
		defaultMessage: '图片不可用，请重新选择',
	},
	noBackground: { id: 'gecl.appearance.no-background', defaultMessage: '未设置背景' },
	processing: { id: 'gecl.appearance.processing', defaultMessage: '正在处理…' },
	changeImage: { id: 'gecl.appearance.change-image', defaultMessage: '更换图片' },
	chooseImage: { id: 'gecl.appearance.choose-image', defaultMessage: '选择图片' },
	remove: { id: 'gecl.appearance.remove', defaultMessage: '移除' },
	blur: { id: 'gecl.appearance.blur', defaultMessage: '背景模糊' },
	overlay: { id: 'gecl.appearance.overlay', defaultMessage: '背景遮罩' },
	surfaceOpacity: { id: 'gecl.appearance.surface-opacity', defaultMessage: '面板不透明度' },
	position: { id: 'gecl.appearance.position', defaultMessage: '图片对齐' },
	positionCenter: { id: 'gecl.appearance.position-center', defaultMessage: '居中' },
	positionTop: { id: 'gecl.appearance.position-top', defaultMessage: '顶部' },
	positionBottom: { id: 'gecl.appearance.position-bottom', defaultMessage: '底部' },
	otherOptions: { id: 'gecl.appearance.other-options', defaultMessage: '其他外观选项' },
	shadows: { id: 'gecl.appearance.shadows', defaultMessage: '界面阴影' },
	restartRequired: { id: 'gecl.appearance.restart-required', defaultMessage: '重新启动后生效' },
	nativeDecorations: { id: 'gecl.appearance.native-decorations', defaultMessage: '系统标题栏' },
	restoreDefaults: { id: 'gecl.appearance.restore-defaults', defaultMessage: '恢复默认外观' },
})
const appSettings = useAppSettings()
const settingsModal = injectAppSettingsModal()
const error = ref('')
const importing = ref(false)
const ready = ref(false)
const images = reactive(new Map<string, Background>())
const cleanupIds = new Set<string>()
const os = platform()
let disposed = false

type AppearanceState = {
	theme: ColorTheme
	advancedRendering: boolean
	nativeDecorations: boolean
	visual: VisualPreferences
}

function original(): AppearanceState {
	return {
		theme: theme.preferred,
		advancedRendering: theme.advancedRendering,
		nativeDecorations: appSettings.nativeDecorations,
		visual: { ...visualAppearance.saved.value.preferences },
	}
}

const { saved, current, changes, saving, hasChanges, reset, save } = useSavable(
	original,
	async () => {
		const value = current.value
		await visualAppearance.persist(value.visual, {
			theme: value.theme,
			advancedRendering: value.advancedRendering,
			nativeDecorations: value.nativeDecorations,
		})
		if (isDarkTheme(value.theme)) theme.preferredDark = value.theme
		theme.preferred = value.theme
		theme.advancedRendering = value.advancedRendering
		appSettings.nativeDecorations = value.nativeDecorations
	},
)

const modes = computed(() => {
	const list: { value: ColorTheme; label: string }[] = [
		{ value: 'light', label: formatMessage(messages.modeLight) },
		{ value: 'dark', label: formatMessage(messages.modeDark) },
		{ value: 'oled', label: formatMessage(messages.modeOled) },
		{ value: 'system', label: formatMessage(messages.modeSystem) },
	]
	if (theme.preferred === 'retro')
		list.push({ value: 'retro', label: formatMessage(messages.modeRetro) })
	return list
})

const selectedBackground = computed(() => {
	const id = current.value.visual.backgroundId
	if (!id) return null
	return (
		images.get(id) ??
		(visualAppearance.saved.value.background?.id === id
			? visualAppearance.saved.value.background
			: null)
	)
})
const photoStyle = computed(() =>
	selectedBackground.value
		? {
				backgroundImage:
					'url(' + JSON.stringify(convertFileSrc(selectedBackground.value.path)) + ')',
			}
		: {},
)

watch(
	[current, selectedBackground],
	() => {
		if (!ready.value) return
		theme.preview = current.value.theme === saved.value.theme ? null : current.value.theme
		visualAppearance.preview.value = {
			preferences: { ...current.value.visual },
			background: selectedBackground.value,
		}
	},
	{ deep: true },
)

function errorMessage(value: unknown, fallback: string): string {
	return value instanceof Error ? value.message : typeof value === 'string' ? value : fallback
}

async function load(): Promise<void> {
	error.value = ''
	try {
		await visualAppearance.load()
		if (disposed) return
		reset()
		ready.value = true
	} catch {
		error.value = formatMessage(messages.loadFailed)
	}
}

async function chooseBackground(): Promise<void> {
	error.value = ''
	importing.value = true
	try {
		const source = await open({
			multiple: false,
			directory: false,
			filters: [
				{ name: formatMessage(messages.imageFilter), extensions: ['jpg', 'jpeg', 'png', 'webp'] },
			],
		})
		if (typeof source !== 'string') return
		const background = await importBackground(source)
		cleanupIds.add(background.id)
		if (disposed) {
			void discardBackground(background.id).catch(() => {})
			return
		}
		images.set(background.id, background)
		current.value.visual.backgroundId = background.id
		current.value.visual.backgroundEnabled = true
	} catch (value) {
		error.value = errorMessage(value, formatMessage(messages.importFailed))
	} finally {
		importing.value = false
	}
}

function updateCustomColor(event: Event): void {
	const input = event.target as HTMLInputElement
	if (validAccent(input.value)) {
		current.value.visual.accentColor = input.value.toLowerCase()
		error.value = ''
	} else {
		input.value = current.value.visual.accentColor
		error.value = formatMessage(messages.invalidColor)
	}
}

function restoreDefaults(): void {
	current.value.theme = 'light'
	current.value.visual = { ...DEFAULT_VISUAL_PREFERENCES }
	error.value = ''
}

async function saveAppearance(): Promise<void> {
	error.value = ''
	const previousId = visualAppearance.saved.value.preferences.backgroundId
	try {
		await save()
		if (previousId) cleanupIds.add(previousId)
	} catch (value) {
		error.value = errorMessage(value, formatMessage(messages.saveFailed))
	}
}

onMounted(() => {
	settingsModal.registerUnsavedChangesController({
		hasChanges: () => hasChanges.value || importing.value,
		getOriginal: () => saved.value,
		getModified: () => changes.value,
		isSaving: () => saving.value || importing.value,
		reset,
		save: saveAppearance,
	})
	void load()
})

onBeforeUnmount(() => {
	disposed = true
	theme.preview = null
	visualAppearance.preview.value = null
	settingsModal.registerUnsavedChangesController(null)
	for (const id of cleanupIds) void discardBackground(id).catch(() => {})
})
</script>

<template>
	<div class="gecl-appearance-settings">
		<div v-if="error" role="alert" class="appearance-error">
			<span>{{ error }}</span
			><button v-if="!ready" class="retry-button" @click="load">
				{{ formatMessage(messages.retry) }}
			</button>
		</div>
		<fieldset :disabled="!ready || saving || importing" :aria-busy="!ready || saving || importing">
			<section aria-labelledby="appearance-mode-heading">
				<h2 id="appearance-mode-heading">{{ formatMessage(messages.modeHeading) }}</h2>
				<div class="mode-options" role="group" :aria-label="formatMessage(messages.modeHeading)">
					<button
						v-for="mode in modes"
						:key="mode.value"
						:aria-pressed="current.theme === mode.value"
						@click="current.theme = mode.value"
					>
						<span class="mode-dot" :data-theme="mode.value" aria-hidden="true"></span
						>{{ mode.label }}
					</button>
				</div>
			</section>
			<section aria-labelledby="appearance-accent-heading">
				<h2 id="appearance-accent-heading">{{ formatMessage(messages.accentHeading) }}</h2>
				<div class="accent-controls">
					<div
						class="accent-swatches"
						role="group"
						:aria-label="formatMessage(messages.accentPresets)"
					>
						<button
							v-for="preset in ACCENT_PRESETS"
							:key="preset.color"
							:aria-label="formatMessage(preset.name)"
							:title="formatMessage(preset.name)"
							:aria-pressed="current.visual.accentColor === preset.color"
							class="accent-swatch"
							:style="{ '--swatch': preset.color }"
							@click="current.visual.accentColor = preset.color"
						>
							<CheckIcon v-if="current.visual.accentColor === preset.color" aria-hidden="true" />
						</button>
					</div>
					<div class="custom-accent">
						<label for="appearance-color">{{ formatMessage(messages.customAccent) }}</label>
						<input id="appearance-color" v-model="current.visual.accentColor" type="color" />
						<input
							class="color-hex"
							:value="current.visual.accentColor"
							:aria-label="formatMessage(messages.accentCode)"
							maxlength="7"
							spellcheck="false"
							@change="updateCustomColor"
						/>
					</div>
				</div>
			</section>
			<section
				aria-labelledby="appearance-background-heading"
				:class="{ 'has-background': selectedBackground }"
			>
				<div class="section-title-row">
					<h2 id="appearance-background-heading">
						{{ formatMessage(messages.backgroundHeading) }}
					</h2>
					<Toggle
						v-if="selectedBackground"
						v-model="current.visual.backgroundEnabled"
						:aria-label="formatMessage(messages.showBackground)"
					/>
				</div>
				<div
					v-if="selectedBackground"
					class="background-preview"
					:class="{ 'background-disabled': !current.visual.backgroundEnabled }"
					:aria-label="formatMessage(messages.backgroundPreview)"
				>
					<div class="preview-photo" :style="photoStyle"></div>
					<div class="preview-overlay"></div>
					<div class="preview-window">
						<div class="preview-nav" aria-hidden="true">
							<span></span><span class="preview-nav-active"></span><span></span>
						</div>
						<div class="preview-content">
							<strong>{{ formatMessage(messages.previewInstance) }}</strong
							><span class="preview-detail">Minecraft · Forge</span
							><span class="preview-action">{{ formatMessage(messages.previewPlay) }}</span>
						</div>
					</div>
				</div>
				<div class="background-actions">
					<span v-if="!selectedBackground" class="background-status">{{
						formatMessage(
							current.visual.backgroundId ? messages.backgroundUnavailable : messages.noBackground,
						)
					}}</span>
					<Button :loading="importing" @click="chooseBackground">
						<ImageIcon />{{
							formatMessage(
								importing
									? messages.processing
									: selectedBackground
										? messages.changeImage
										: messages.chooseImage,
							)
						}}
					</Button>
					<Button
						v-if="current.visual.backgroundId"
						type="quiet"
						@click="current.visual.backgroundId = null"
					>
						<XIcon />{{ formatMessage(messages.remove) }}
					</Button>
				</div>
				<div v-if="selectedBackground" class="background-controls">
					<label class="range-control"
						><span
							>{{ formatMessage(messages.blur) }}
							<output>{{ current.visual.blur }} px</output></span
						><input
							v-model.number="current.visual.blur"
							type="range"
							min="0"
							max="24"
							:aria-label="formatMessage(messages.blur)"
					/></label>
					<label class="range-control"
						><span
							>{{ formatMessage(messages.overlay) }}
							<output>{{ current.visual.overlay }}%</output></span
						><input
							v-model.number="current.visual.overlay"
							type="range"
							min="0"
							max="60"
							:aria-label="formatMessage(messages.overlay)"
					/></label>
					<label class="range-control"
						><span
							>{{ formatMessage(messages.surfaceOpacity) }}
							<output>{{ current.visual.surfaceOpacity }}%</output></span
						><input
							v-model.number="current.visual.surfaceOpacity"
							type="range"
							min="80"
							max="100"
							:aria-label="formatMessage(messages.surfaceOpacity)"
					/></label>
					<div class="position-control">
						<label for="appearance-position">{{ formatMessage(messages.position) }}</label
						><select id="appearance-position" v-model="current.visual.position">
							<option value="center">{{ formatMessage(messages.positionCenter) }}</option>
							<option value="top">{{ formatMessage(messages.positionTop) }}</option>
							<option value="bottom">{{ formatMessage(messages.positionBottom) }}</option>
						</select>
					</div>
				</div>
			</section>
			<section class="appearance-advanced" :aria-label="formatMessage(messages.otherOptions)">
				<div class="toggle-row">
					<label for="appearance-shadows">{{ formatMessage(messages.shadows) }}</label
					><Toggle id="appearance-shadows" v-model="current.advancedRendering" />
				</div>
				<div v-if="os !== 'macos'" class="toggle-row">
					<label for="appearance-native" :title="formatMessage(messages.restartRequired)">{{
						formatMessage(messages.nativeDecorations)
					}}</label
					><Toggle id="appearance-native" v-model="current.nativeDecorations" />
				</div>
				<Button type="quiet" @click="restoreDefaults">
					<RotateCounterClockwiseIcon />{{ formatMessage(messages.restoreDefaults) }}
				</Button>
			</section>
		</fieldset>
	</div>
</template>

<style scoped>
.gecl-appearance-settings {
	max-width: 900px;
}
fieldset {
	padding: 0;
	margin: 0;
	border: 0;
	min-width: 0;
}
section + section {
	margin-top: 24px;
	padding-top: 22px;
	border-top: 1px solid var(--color-divider);
}
h2 {
	margin: 0 0 14px;
	font-size: 18px;
	font-weight: 650;
	color: var(--color-contrast);
}
button,
select,
input {
	font: inherit;
}
button {
	cursor: pointer;
}
button:disabled,
fieldset:disabled button {
	cursor: default;
	opacity: 0.55;
}
button:focus-visible,
select:focus-visible,
input:focus-visible {
	outline: 2px solid var(--color-brand);
	outline-offset: 3px;
}
.mode-options {
	display: flex;
	flex-wrap: wrap;
	gap: 8px;
}
.mode-options button {
	display: flex;
	align-items: center;
	justify-content: center;
	gap: 9px;
	min-height: 40px;
	padding: 7px 16px;
	border: 1px solid var(--color-divider);
	border-radius: 9px;
	color: var(--color-base);
	background: var(--surface-4);
}
.mode-options button[aria-pressed='true'] {
	background: var(--color-brand-highlight);
	color: var(--color-brand);
	border-color: var(--color-brand);
	font-weight: 600;
}
.mode-options button:hover {
	border-color: var(--color-brand);
}
.mode-dot {
	width: 15px;
	height: 15px;
	border: 1px solid #89919c;
	border-radius: 50%;
	background: #fff;
}
.mode-dot[data-theme='dark'] {
	background: #34363c;
}
.mode-dot[data-theme='oled'] {
	background: #000;
}
.mode-dot[data-theme='system'] {
	background: linear-gradient(90deg, #fff 50%, #34363c 50%);
}
.mode-dot[data-theme='retro'] {
	background: #1f604c;
}
.accent-controls,
.accent-swatches,
.custom-accent {
	display: flex;
	align-items: center;
	gap: 10px;
	flex-wrap: wrap;
}
.accent-controls {
	gap: 18px 24px;
}
.accent-swatch {
	display: grid;
	place-items: center;
	flex-shrink: 0;
	width: 32px;
	height: 32px;
	background: var(--swatch);
	color: #fff;
	border: 2px solid transparent;
	border-radius: 50%;
}
.accent-swatch[aria-pressed='true'] {
	outline: 2px solid var(--color-brand);
	outline-offset: 3px;
}
.accent-swatch svg {
	width: 19px;
	height: 19px;
}
.custom-accent {
	gap: 8px;
}
.custom-accent input[type='color'] {
	appearance: auto !important;
	width: 36px;
	min-height: 34px;
	height: 34px;
	padding: 2px;
	border: 1px solid var(--color-divider);
	border-radius: 6px;
	box-shadow: none;
	cursor: pointer;
}
.color-hex {
	width: 102px;
	min-height: 36px;
	padding: 6px 10px;
	border: 1px solid var(--color-divider);
	box-shadow: none;
	font-variant-numeric: tabular-nums;
}
.section-title-row {
	display: flex;
	align-items: center;
	justify-content: space-between;
	margin-bottom: 14px;
}
.section-title-row h2 {
	margin: 0;
}
.has-background {
	display: grid;
	grid-template-columns: minmax(0, 1.1fr) minmax(0, 1fr);
	column-gap: 24px;
}
.has-background .section-title-row {
	grid-column: 1 / -1;
}
.has-background .background-preview {
	grid-column: 1;
	grid-row: 2;
	height: 184px;
}
.has-background .background-controls {
	grid-column: 2;
	grid-row: 2;
	grid-template-columns: minmax(0, 1fr);
	gap: 6px;
	margin-top: 0;
}
.has-background .background-actions {
	grid-column: 1 / -1;
	grid-row: 3;
}
.has-background .preview-window {
	width: 86%;
}
.background-actions {
	display: flex;
	align-items: center;
	gap: 8px;
	flex-wrap: wrap;
	margin-top: 12px;
}
.background-status {
	margin-right: auto;
	color: var(--color-secondary);
	font-size: 14px;
}
.background-preview {
	isolation: isolate;
	position: relative;
	height: 168px;
	overflow: hidden;
	border-radius: 12px;
	background: var(--surface-2);
	display: grid;
	place-items: center;
}
.preview-photo {
	position: absolute;
	inset: -12px;
	background-size: cover;
	background-position: var(--gecl-background-position);
	filter: blur(var(--gecl-background-blur));
	z-index: -2;
}
.preview-overlay {
	position: absolute;
	inset: 0;
	background: var(--gecl-background-overlay);
	z-index: -1;
}
.background-disabled .preview-photo {
	visibility: hidden;
}
.preview-window {
	display: flex;
	width: 66%;
	max-width: 360px;
	border: 1px solid var(--color-divider);
	border-radius: 9px;
	overflow: hidden;
}
.preview-nav {
	display: flex;
	flex-direction: column;
	gap: 13px;
	align-items: center;
	padding: 16px 12px;
	background: var(--gecl-shell-surface);
}
.preview-nav span {
	width: 12px;
	height: 12px;
	background: var(--color-secondary);
	border-radius: 3px;
}
.preview-nav .preview-nav-active {
	background: var(--color-brand);
}
.preview-content {
	display: flex;
	flex-wrap: wrap;
	gap: 6px;
	padding: 16px;
	flex: 1;
	background: var(--gecl-content-surface);
}
.preview-content strong {
	color: var(--color-contrast);
	width: 100%;
	font-size: 15px;
}
.preview-detail {
	color: var(--color-secondary);
	font-size: 12px;
}
.preview-action {
	margin-left: auto;
	align-self: end;
	padding: 5px 9px;
	font-size: 12px;
	font-weight: 600;
	background: var(--color-brand);
	color: var(--color-accent-contrast);
	border-radius: 6px;
}
.background-controls {
	display: grid;
	grid-template-columns: 1fr 1fr;
	gap: 16px 32px;
	margin-top: 20px;
}
.range-control > span {
	display: flex;
	justify-content: space-between;
	gap: 12px;
	font-size: 14px;
}
output {
	color: var(--color-secondary);
	font-variant-numeric: tabular-nums;
}
input[type='range'] {
	width: 100%;
	min-height: 30px;
	margin: 4px 0 0;
	padding: 0;
	box-shadow: none;
	background: transparent;
	cursor: pointer;
}
input[type='range']::-webkit-slider-runnable-track {
	height: 4px;
	border-radius: 4px;
	background: var(--surface-5);
}
input[type='range']::-webkit-slider-thumb {
	appearance: none;
	width: 16px;
	height: 16px;
	margin-top: -6px;
	background: var(--color-brand);
	border-radius: 50%;
}
.position-control {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 12px;
	font-size: 14px;
}
select {
	padding: 7px 28px 7px 10px;
	min-height: 36px;
	color: var(--color-base);
	background: var(--surface-4);
	border: 1px solid var(--color-divider);
	border-radius: 8px;
}
.appearance-advanced {
	display: flex;
	flex-direction: column;
	gap: 18px;
}
.appearance-advanced > :last-child {
	align-self: flex-start;
}
.toggle-row {
	display: flex;
	align-items: center;
	justify-content: space-between;
	gap: 16px;
}
.appearance-error {
	display: flex;
	align-items: center;
	gap: 12px;
	margin-bottom: 16px;
	color: var(--color-red);
}
.retry-button {
	border: 0;
	background: transparent;
	color: var(--color-brand);
	text-decoration: underline;
}
@media (max-width: 1120px) {
	.background-controls {
		gap: 14px 22px;
	}
	.accent-controls {
		gap: 16px;
	}
}
</style>
