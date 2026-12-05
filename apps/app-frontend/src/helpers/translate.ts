import type { MessageDescriptor } from '@modrinth/ui'
import IntlMessageFormat from 'intl-messageformat'

import i18n from '@/i18n.config'

/** Formats a message outside components (stores, helpers, thrown errors) in the current language. */
export function translate(descriptor: MessageDescriptor, values?: Record<string, unknown>): string {
	const locale = i18n.global.locale.value
	const key = descriptor.id
	// te() only resolves nested paths, so it misses our flat dotted ids; t() also tries the flat key.
	const translated = i18n.global.t(key, values ?? {}) as string
	if (translated && translated !== key) return translated
	const source = descriptor.defaultMessage ?? key
	try {
		return new IntlMessageFormat(source, locale).format(values ?? {}) as string
	} catch {
		return source
	}
}
