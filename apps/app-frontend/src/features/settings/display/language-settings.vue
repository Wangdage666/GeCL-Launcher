<script setup lang="ts">
import { defineMessages, injectNotificationManager, useVIntl } from '@modrinth/ui'
import { ref } from 'vue'

import { get as getSettings, set as setSettings } from '@/helpers/settings.ts'
import { GECL_LOCALES, setLocale, supportedLocale } from '@/i18n.config'

const { formatMessage, locale } = useVIntl()
const { handleError } = injectNotificationManager()

const messages = defineMessages({
	heading: { id: 'gecl.settings.language.heading', defaultMessage: '界面语言' },
	saveFailed: {
		id: 'gecl.settings.language.save-failed',
		defaultMessage: '语言已切换，但未能保存。',
	},
})

const saving = ref(false)
const current = ref(supportedLocale(locale.value))

/** Switches immediately and saves to the launcher settings so the choice survives a restart. */
async function choose(code: string) {
	if (saving.value || code === current.value) return
	saving.value = true
	try {
		await setLocale(code)
		current.value = supportedLocale(code)
		const settings = await getSettings()
		settings.locale = current.value
		await setSettings(settings)
	} catch (error) {
		handleError(error instanceof Error ? error : new Error(formatMessage(messages.saveFailed)))
	} finally {
		saving.value = false
	}
}
</script>
<template>
	<section aria-labelledby="gecl-language-heading" class="language-settings">
		<h2 id="gecl-language-heading">{{ formatMessage(messages.heading) }}</h2>
		<div class="language-options" role="radiogroup" :aria-labelledby="'gecl-language-heading'">
			<button
				v-for="option in GECL_LOCALES"
				:key="option.code"
				role="radio"
				:lang="option.code"
				:aria-checked="current === option.code"
				:disabled="saving"
				@click="choose(option.code)"
			>
				{{ option.name }}
			</button>
		</div>
	</section>
</template>
<style scoped>
h2 {
	margin: 0 0 14px;
	font-size: 18px;
	font-weight: 650;
	color: var(--color-contrast);
}
.language-options {
	display: flex;
	flex-wrap: wrap;
	gap: 8px;
}
.language-options button {
	display: flex;
	align-items: center;
	min-height: 40px;
	padding: 7px 16px;
	border: 1px solid var(--color-divider);
	border-radius: 9px;
	color: var(--color-base);
	background: var(--surface-4);
	font: inherit;
	cursor: pointer;
}
.language-options button[aria-checked='true'] {
	background: var(--color-brand-highlight);
	color: var(--color-brand);
	border-color: var(--color-brand);
	font-weight: 600;
}
.language-options button:hover:not(:disabled) {
	border-color: var(--color-brand);
}
.language-options button:focus-visible {
	outline: 2px solid var(--color-brand);
	outline-offset: 2px;
}
.language-options button:disabled {
	cursor: default;
}
</style>
