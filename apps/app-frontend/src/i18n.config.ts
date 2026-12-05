import { buildLocaleMessages, createMessageCompiler } from '@modrinth/ui'
import englishUi from '@modrinth/ui/src/locales/en-US/index.json'
import japaneseUi from '@modrinth/ui/src/locales/ja-JP/index.json'
import koreanUi from '@modrinth/ui/src/locales/ko-KR/index.json'
import chineseUi from '@modrinth/ui/src/locales/zh-CN/index.json'
import traditionalChineseUi from '@modrinth/ui/src/locales/zh-TW/index.json'
import { createI18n } from 'vue-i18n'

import englishApp from './locales/en-US/index.json'
import japaneseApp from './locales/ja-JP/index.json'
import koreanApp from './locales/ko-KR/index.json'
import chineseApp from './locales/zh-CN/index.json'
import traditionalChineseApp from './locales/zh-TW/index.json'

/** Languages GeCL ships, each named in its own language; Simplified Chinese is the default. */
export const GECL_LOCALES = [
	{ code: 'zh-CN', name: '简体中文' },
	{ code: 'zh-TW', name: '繁體中文' },
	{ code: 'en-US', name: 'English' },
	{ code: 'ja-JP', name: '日本語' },
	{ code: 'ko-KR', name: '한국어' },
] as const
export type GeclLocale = (typeof GECL_LOCALES)[number]['code']
export const DEFAULT_LOCALE: GeclLocale = 'zh-CN'

export function supportedLocale(requested: string | null | undefined): GeclLocale {
	return GECL_LOCALES.find((locale) => locale.code === requested)?.code ?? DEFAULT_LOCALE
}

const i18n = createI18n({
	legacy: false,
	locale: DEFAULT_LOCALE,
	fallbackLocale: false,
	messageCompiler: createMessageCompiler(),
	missingWarn: import.meta.env.DEV,
	messages: buildLocaleMessages({
		'./app/zh-CN/index.json': { default: chineseApp },
		'./ui/zh-CN/index.json': { default: chineseUi },
		'./app/zh-TW/index.json': { default: traditionalChineseApp },
		'./ui/zh-TW/index.json': { default: traditionalChineseUi },
		'./app/en-US/index.json': { default: englishApp },
		'./ui/en-US/index.json': { default: englishUi },
		'./app/ja-JP/index.json': { default: japaneseApp },
		'./ui/ja-JP/index.json': { default: japaneseUi },
		'./app/ko-KR/index.json': { default: koreanApp },
		'./ui/ko-KR/index.json': { default: koreanUi },
	}),
})

/** Unknown or former upstream locales fall back to Simplified Chinese. */
export async function setLocale(requestedLocale: string): Promise<void> {
	const locale = supportedLocale(requestedLocale)
	i18n.global.locale.value = locale
	document.documentElement.lang = locale
}

/** Whether MC百科's Chinese names suit the current language. */
export function chineseInterface(): boolean {
	return i18n.global.locale.value.startsWith('zh')
}

export default i18n
