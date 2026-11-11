import { linkedToProject, type LinkedMcmodEntry, type McmodEntry, type McmodProject } from './parser'

/** One shipped MC百科 entry: classId, name, originalName, Modrinth ids/slugs, CurseForge slugs, CurseForge ids. */
type Row = [number, string, string, string[], string[], string[]]

const rows = new Map<number, Row>()
const index = new Map<string, number[]>()
const searchNames: { classId: number; name: string }[] = []
let loading: Promise<void> | null = null

const identifier = /^[A-Za-z0-9_-]{1,128}$/
const validRow = (row: unknown): row is Row =>
	Array.isArray(row) &&
	row.length === 6 &&
	Number.isSafeInteger(row[0]) &&
	row[0] > 0 &&
	typeof row[1] === 'string' &&
	row[1].length > 0 &&
	row[1].length <= 120 &&
	typeof row[2] === 'string' &&
	[row[3], row[4], row[5]].every(
		(values) =>
			Array.isArray(values) &&
			values.every((value) => typeof value === 'string' && identifier.test(value)),
	)

const rowKeys = (row: Row) => [
	...row[3].map((id) => `mr:${id}`),
	...row[4].map((slug) => `cf:${slug.toLowerCase()}`),
	...row[5].map((id) => `cfid:${id}`),
]

const compact = (value: string) =>
	value
		.normalize('NFKC')
		.toLowerCase()
		.replace(/[\s\p{P}\p{S}]+/gu, '')
const withoutTags = (value: string) =>
	value.replace(/^(?:\[[^\]]+\]\s*)+/, '').replace(/\s*[(（][^()（）]*[)）]\s*$/u, '')

/** Loads the MC百科 table shipped with the app once; a missing or damaged file only disables it. */
export function loadBundledMcmod(): Promise<void> {
	loading ??= (async () => {
		try {
			const response = await window.fetch('/mcmod-map.json')
			if (!response.ok) throw new Error(`HTTP ${response.status}`)
			const data = (await response.json()) as { v?: number; rows?: unknown[] }
			if (data?.v !== 1 || !Array.isArray(data.rows)) throw new Error('unsupported table')
			for (const row of data.rows) {
				if (!validRow(row) || rows.has(row[0])) continue
				rows.set(row[0], row)
				searchNames.push({ classId: row[0], name: compact(row[1]) })
				for (const key of rowKeys(row)) {
					const classes = index.get(key)
					if (classes) classes.push(row[0])
					else index.set(key, [row[0]])
				}
			}
		} catch (error) {
			console.warn('Bundled MC百科 table unavailable:', error)
		}
	})()
	return loading
}

const toEntry = (row: Row): LinkedMcmodEntry => ({
	classId: row[0],
	name: row[1],
	originalName: row[2],
	identifiers: row[3],
	curseforgeSlugs: row[4],
	curseforgeIds: row[5],
})

export function bundledMcmodClass(classId: number): LinkedMcmodEntry | null {
	const row = rows.get(classId)
	return row ? toEntry(row) : null
}

/**
 * Entry whose platform links name this project. When a link is shared by several entries
 * (series versions, mod collections), only an entry whose name equals the project title is used.
 */
export function bundledMcmodEntry(project: McmodProject): McmodEntry | null {
	const keys =
		project.platform === 'curseforge'
			? [project.slug && `cf:${project.slug.toLowerCase()}`, project.id && `cfid:${project.id}`]
			: [project.id, project.project_id, project.slug].map((id) => id && `mr:${id}`)
	const classes = new Set<number>()
	for (const key of keys) for (const classId of (key && index.get(key)) || []) classes.add(classId)
	let candidates = [...classes]
		.map((classId) => toEntry(rows.get(classId)!))
		.filter((entry) => linkedToProject(entry, project))
	if (candidates.length > 1) {
		const title = compact(withoutTags(project.title))
		candidates = candidates.filter((entry) =>
			[entry.name, entry.originalName].some((name) => name && compact(withoutTags(name)) === title),
		)
	}
	if (candidates.length !== 1) return null
	const [entry] = candidates
	return { classId: entry.classId, name: entry.name, originalName: entry.originalName || project.title }
}

/** Chinese-name search over the shipped table: exact names first, then prefixes, then substrings. */
export function searchBundledMcmod(query: string, limit = 8): LinkedMcmodEntry[] {
	const target = compact(query)
	if (!target) return []
	const matches: { classId: number; score: number; length: number }[] = []
	for (const { classId, name } of searchNames) {
		const score = name === target ? 0 : name.startsWith(target) ? 1 : name.includes(target) ? 2 : -1
		if (score >= 0) matches.push({ classId, score, length: name.length })
	}
	return matches
		.sort((a, b) => a.score - b.score || a.length - b.length || a.classId - b.classId)
		.slice(0, limit)
		.map(({ classId }) => toEntry(rows.get(classId)!))
}
