import { Channel, invoke } from '@tauri-apps/api/core'
import { ref } from 'vue'

import type { InstanceIconConfig, InstanceLoader } from '@/helpers/types'

export interface LocalServer {
	instanceId: string
	installed: boolean
	eulaAccepted: boolean
	running: boolean
	port: number
}

export interface ServerLogLine {
	text: string
	error: boolean
}

export type ServerEvent =
	| ({ type: 'line' } & ServerLogLine)
	| { type: 'stage'; stage: string }
	| { type: 'state'; running: boolean; exit_code: number | null }
	| { type: 'progress'; done: number; total: number }

/** An install in progress; `total` is 0 while the current step has no known size. */
export interface ServerInstallState {
	stage: string
	done: number
	total: number
	started: number
}

export interface ServerProperty {
	key: string
	value: string
}

/** Local servers by instance id; refreshed on demand and while any server is busy. */
export const localServers = ref<Record<string, LocalServer>>({})
export const installingServers = ref<Record<string, boolean>>({})

let pollTimer: ReturnType<typeof setTimeout> | undefined
let openServerPage: ((instanceId: string) => void) | undefined

export async function refreshServers(): Promise<void> {
	const list = await invoke<LocalServer[]>('plugin:gecl|server_list')
	localServers.value = Object.fromEntries(list.map((server) => [server.instanceId, server]))
	clearTimeout(pollTimer)
	// Servers can stop on their own (crash, /stop typed in game), so keep checking while one runs.
	if (list.some((server) => server.running))
		pollTimer = setTimeout(() => void refreshServers(), 3000)
}

export function isLocalServer(instanceId: string): boolean {
	return instanceId in localServers.value
}

/** Lets non-component code (library play buttons) open a server's page instead of launching a client. */
export function setLocalServerOpener(open: (instanceId: string) => void) {
	openServerPage = open
}

export function openLocalServer(instanceId: string): boolean {
	if (!isLocalServer(instanceId) || !openServerPage) return false
	openServerPage(instanceId)
	return true
}

export async function createServer(input: {
	name: string
	gameVersion: string
	loader: InstanceLoader
	loaderVersion: string | null
	iconPath?: string | null
	iconConfig?: InstanceIconConfig | null
}): Promise<string> {
	const id = await invoke<string>('plugin:gecl|server_create', {
		name: input.name,
		gameVersion: input.gameVersion,
		loader: input.loader,
		loaderVersion: input.loaderVersion,
		iconPath: input.iconPath ?? null,
		iconConfig: input.iconConfig ?? null,
	})
	await refreshServers()
	return id
}

export async function installServer(instanceId: string): Promise<void> {
	installingServers.value = { ...installingServers.value, [instanceId]: true }
	try {
		await invoke('plugin:gecl|server_install', { instanceId })
	} finally {
		const { [instanceId]: _, ...rest } = installingServers.value
		installingServers.value = rest
		await refreshServers()
	}
}

export async function acceptServerEula(instanceId: string): Promise<void> {
	await invoke('plugin:gecl|server_accept_eula', { instanceId })
	await refreshServers()
}

export async function startServer(instanceId: string): Promise<void> {
	await invoke('plugin:gecl|server_start', { instanceId })
	await refreshServers()
}

export async function stopServer(instanceId: string): Promise<void> {
	try {
		await invoke('plugin:gecl|server_stop', { instanceId })
	} finally {
		await refreshServers()
	}
}

export async function killServer(instanceId: string): Promise<void> {
	await invoke('plugin:gecl|server_kill', { instanceId })
	await refreshServers()
}

export async function sendServerCommand(instanceId: string, command: string): Promise<void> {
	await invoke('plugin:gecl|server_send', { instanceId, command })
}

/** Streams console events; the returned function stops the stream. */
export async function openServerConsole(
	instanceId: string,
	onEvent: (event: ServerEvent) => void,
): Promise<{ backlog: ServerLogLine[]; install: ServerInstallState | null; close: () => void }> {
	const subscriptionId = crypto.randomUUID()
	const channel = new Channel<ServerEvent>()
	channel.onmessage = (event) => {
		if (event.type === 'state') void refreshServers()
		onEvent(event)
	}
	const snapshot = await invoke<{ lines: ServerLogLine[]; install: ServerInstallState | null }>(
		'plugin:gecl|server_console',
		{ subscriptionId, instanceId, onEvent: channel },
	)
	return {
		backlog: snapshot.lines,
		install: snapshot.install,
		close: () => void invoke('plugin:gecl|server_console_close', { subscriptionId }),
	}
}

export async function clearServerConsole(instanceId: string): Promise<void> {
	await invoke('plugin:gecl|server_clear_console', { instanceId })
}

export async function getServerProperties(instanceId: string): Promise<ServerProperty[]> {
	return await invoke('plugin:gecl|server_properties', { instanceId })
}

export async function setServerProperties(
	instanceId: string,
	entries: ServerProperty[],
): Promise<void> {
	await invoke('plugin:gecl|server_set_properties', { instanceId, entries })
	await refreshServers()
}

export async function getLanAddress(): Promise<string | null> {
	return await invoke('plugin:gecl|server_lan_address')
}

/** Mirrors the instance icon into the server's server-icon.png (or removes it). */
export async function syncServerIcon(instanceId: string): Promise<void> {
	await invoke('plugin:gecl|server_sync_icon', { instanceId })
}

/** What a mod jar declares about where it runs; `null` when it declares nothing. */
export type DeclaredEnvironment = 'both' | 'server_only' | 'client_only' | 'client_optional'

export interface ServerModEnvironment {
	path: string
	environment: DeclaredEnvironment | null
}

export async function getServerModEnvironments(instanceId: string): Promise<ServerModEnvironment[]> {
	return await invoke('plugin:gecl|server_mod_environments', { instanceId })
}
