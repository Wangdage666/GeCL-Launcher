import { defineMessages, type MessageDescriptor } from '@modrinth/ui'

/** One step; `<link>…</link>` in the message is rendered as a link to `link`. */
export interface MinecraftAuthStep {
	message: MessageDescriptor
	link?: string
}

export interface MinecraftAuthError {
	whatHappened: MessageDescriptor
	stepsToFix: MinecraftAuthStep[]
}

const m = defineMessages({
	networkWhat: {
		id: 'gecl.auth-error.network.what',
		defaultMessage:
			'无法连接登录所需的 Microsoft、Xbox 或 Minecraft 服务。请检查网络、DNS、代理、防火墙、hosts 文件及安全软件。',
	},
	networkStep1: {
		id: 'gecl.auth-error.network.step-1',
		defaultMessage: '检查互联网连接后重新登录',
	},
	networkStep2: {
		id: 'gecl.auth-error.network.step-2',
		defaultMessage: '检查防火墙、安全软件、代理、VPN 和 hosts 规则是否阻止了相关服务',
	},
	networkStep3: {
		id: 'gecl.auth-error.network.step-3',
		defaultMessage: '尝试其他网络，或临时关闭正在使用的代理、VPN 后重试',
	},
	tokenExpiredWhat: {
		id: 'gecl.auth-error.token-expired.what',
		defaultMessage: '保存的微软登录凭据已过期或被撤销，无法刷新 Minecraft 会话。',
	},
	tokenExpiredStep1: {
		id: 'gecl.auth-error.token-expired.step-1',
		defaultMessage: '移除受影响的微软账户',
	},
	tokenExpiredStep2: {
		id: 'gecl.auth-error.token-expired.step-2',
		defaultMessage: '重新添加并登录该账户',
	},
	tokenExpiredStep3: {
		id: 'gecl.auth-error.token-expired.step-3',
		defaultMessage: '登录完成后重新启动游戏',
	},
	clockWhat: {
		id: 'gecl.auth-error.clock.what',
		defaultMessage: 'Xbox 拒绝了登录响应，系统时间或时区不准确可能导致此问题。',
	},
	clockStep1: { id: 'gecl.auth-error.clock.step-1', defaultMessage: '打开系统日期与时间设置' },
	clockStep2: {
		id: 'gecl.auth-error.clock.step-2',
		defaultMessage: '启用自动设置时间和时区，并立即同步时间',
	},
	clockStep3: { id: 'gecl.auth-error.clock.step-3', defaultMessage: '重启 gecl 后重新登录' },
	rateLimitedWhat: {
		id: 'gecl.auth-error.rate-limited.what',
		defaultMessage: '近期登录请求过多，Microsoft 或 Minecraft 暂时限制了请求。',
	},
	rateLimitedStep1: {
		id: 'gecl.auth-error.rate-limited.step-1',
		defaultMessage: '暂停重复尝试，稍后再登录',
	},
	rateLimitedStep2: {
		id: 'gecl.auth-error.rate-limited.step-2',
		defaultMessage: '如果仍被限制，请延长等待时间',
	},
	unavailableWhat: {
		id: 'gecl.auth-error.unavailable.what',
		defaultMessage: 'Minecraft 认证服务返回服务器错误，暂时无法完成登录。',
	},
	unavailableStep1: {
		id: 'gecl.auth-error.unavailable.step-1',
		defaultMessage: '稍等几分钟后重试',
	},
	unavailableStep2: {
		id: 'gecl.auth-error.unavailable.step-2',
		defaultMessage: '查看<link>Xbox 服务状态</link>',
	},
	unavailableStep3: {
		id: 'gecl.auth-error.unavailable.step-3',
		defaultMessage: '尝试使用 Minecraft 官方启动器登录，以判断服务是否普遍异常',
	},
	noProfileWhat: {
		id: 'gecl.auth-error.no-profile.what',
		defaultMessage:
			'未能取得此账户的 Java 版玩家资料。可能刚购买游戏、尚未创建玩家资料，或登录了其他账户。',
	},
	noProfileStep1: {
		id: 'gecl.auth-error.no-profile.step-1',
		defaultMessage: '登录<link>Minecraft 官方启动器</link>，运行一次 Java 版',
	},
	noProfileStep2: {
		id: 'gecl.auth-error.no-profile.step-2',
		defaultMessage: '若刚购买游戏或创建资料，请等待资料同步',
	},
	noProfileStep3: {
		id: 'gecl.auth-error.no-profile.step-3',
		defaultMessage: '确认使用的是拥有游戏的微软账户，再回到 gecl 登录',
	},
	ageWhat: {
		id: 'gecl.auth-error.age.what',
		defaultMessage: '账户需要完成适用地区要求的年龄验证。',
	},
	ageStep1: {
		id: 'gecl.auth-error.age.step-1',
		defaultMessage: '前往<link>Minecraft 登录页</link>登录',
	},
	ageStep2: { id: 'gecl.auth-error.age.step-2', defaultMessage: '按页面提示完成年龄验证后重试' },
	noXboxWhat: {
		id: 'gecl.auth-error.no-xbox.what',
		defaultMessage: '此账户尚未设置 Xbox 个人资料，或没有 Minecraft 拥有权。',
	},
	noXboxStep1: {
		id: 'gecl.auth-error.no-xbox.step-1',
		defaultMessage: '确认此账户已购买 Minecraft',
	},
	noXboxStep2: {
		id: 'gecl.auth-error.no-xbox.step-2',
		defaultMessage: '登录 Minecraft 网站，按提示完成 Xbox 个人资料设置',
	},
	noXboxStep3: { id: 'gecl.auth-error.no-xbox.step-3', defaultMessage: '完成后重新登录' },
	regionWhat: {
		id: 'gecl.auth-error.region.what',
		defaultMessage: 'Xbox Live 在账户所在地区不可用，登录被阻止。',
	},
	regionStep1: {
		id: 'gecl.auth-error.region.step-1',
		defaultMessage: '在<link>Xbox 服务地区列表</link>中核实支持范围',
	},
	adultWhat: {
		id: 'gecl.auth-error.adult.what',
		defaultMessage: '此账户需要完成韩国地区要求的成人身份验证。',
	},
	adultStep1: { id: 'gecl.auth-error.adult.step-1', defaultMessage: '登录<link>Xbox 网站</link>' },
	adultStep2: { id: 'gecl.auth-error.adult.step-2', defaultMessage: '完成身份验证后重新登录' },
	underageWhat: {
		id: 'gecl.auth-error.underage.what',
		defaultMessage: '此账户未成年，且尚未加入微软家庭组。',
	},
	underageStep1: {
		id: 'gecl.auth-error.underage.step-1',
		defaultMessage: '请监护人参阅<link>家庭设置指南</link>',
	},
	underageStep2: {
		id: 'gecl.auth-error.underage.step-2',
		defaultMessage: '按要求加入或创建家庭组，完成后重试',
	},
	bannedWhat: {
		id: 'gecl.auth-error.banned.what',
		defaultMessage: '此账户因违反 Xbox 社区准则而被停用。',
	},
	bannedStep1: {
		id: 'gecl.auth-error.banned.step-1',
		defaultMessage: '前往<link>Xbox 支持</link>查看处罚详情',
	},
	bannedStep2: {
		id: 'gecl.auth-error.banned.step-2',
		defaultMessage: '若提供申诉入口，可按说明提交申诉',
	},
	restrictedWhat: {
		id: 'gecl.auth-error.restricted.what',
		defaultMessage: '此账户受到限制，没有在线游玩的权限。',
	},
	restrictedStep1: {
		id: 'gecl.auth-error.restricted.step-1',
		defaultMessage: '请监护人登录<link>微软家庭</link>',
	},
	restrictedStep2: {
		id: 'gecl.auth-error.restricted.step-2',
		defaultMessage: '检查在线游玩权限，调整后重新登录',
	},
	termsWhat: { id: 'gecl.auth-error.terms.what', defaultMessage: '此账户尚未接受 Xbox 服务条款。' },
	termsStep1: { id: 'gecl.auth-error.terms.step-1', defaultMessage: '登录<link>Xbox 网站</link>' },
	termsStep2: { id: 'gecl.auth-error.terms.step-2', defaultMessage: '按提示接受条款后重试' },
	xstsWhat: {
		id: 'gecl.auth-error.xsts.what',
		defaultMessage: 'Xbox 拒绝了 Minecraft 服务授权请求，但没有返回可识别的具体账户限制。',
	},
	xstsStep1: {
		id: 'gecl.auth-error.xsts.step-1',
		defaultMessage: '使用 Minecraft 官方启动器登录，并完成 Microsoft、Xbox 或 Minecraft 的提示步骤',
	},
	xstsStep2: { id: 'gecl.auth-error.xsts.step-2', defaultMessage: '回到 gecl 重新登录' },
	xstsStep3: {
		id: 'gecl.auth-error.xsts.step-3',
		defaultMessage: '若官方启动器也失败，请按其错误提示处理，或联系 Xbox 支持',
	},
})

const networkError: MinecraftAuthError = {
	whatHappened: m.networkWhat,
	stepsToFix: [
		{ message: m.networkStep1 },
		{ message: m.networkStep2 },
		{ message: m.networkStep3 },
	],
}

export const minecraftAuthErrors: Record<string, MinecraftAuthError> = {
	minecraft_auth_token_expired: {
		whatHappened: m.tokenExpiredWhat,
		stepsToFix: [
			{ message: m.tokenExpiredStep1 },
			{ message: m.tokenExpiredStep2 },
			{ message: m.tokenExpiredStep3 },
		],
	},
	minecraft_auth_clock_out_of_sync: {
		whatHappened: m.clockWhat,
		stepsToFix: [{ message: m.clockStep1 }, { message: m.clockStep2 }, { message: m.clockStep3 }],
	},
	minecraft_auth_rate_limited: {
		whatHappened: m.rateLimitedWhat,
		stepsToFix: [{ message: m.rateLimitedStep1 }, { message: m.rateLimitedStep2 }],
	},
	minecraft_auth_service_unavailable: {
		whatHappened: m.unavailableWhat,
		stepsToFix: [
			{ message: m.unavailableStep1 },
			{ message: m.unavailableStep2, link: 'https://support.xbox.com/xbox-live-status' },
			{ message: m.unavailableStep3 },
		],
	},
	minecraft_auth_no_profile: {
		whatHappened: m.noProfileWhat,
		stepsToFix: [
			{ message: m.noProfileStep1, link: 'https://www.minecraft.net/en-us/download' },
			{ message: m.noProfileStep2 },
			{ message: m.noProfileStep3 },
		],
	},
	minecraft_auth_network: networkError,
	minecraft_auth_connection_refused: networkError,
	minecraft_auth_age_verification: {
		whatHappened: m.ageWhat,
		stepsToFix: [
			{ message: m.ageStep1, link: 'https://www.minecraft.net/en-us/login' },
			{ message: m.ageStep2 },
		],
	},
	minecraft_auth_no_xbox_profile: {
		whatHappened: m.noXboxWhat,
		stepsToFix: [
			{ message: m.noXboxStep1 },
			{ message: m.noXboxStep2 },
			{ message: m.noXboxStep3 },
		],
	},
	minecraft_auth_region_unavailable: {
		whatHappened: m.regionWhat,
		stepsToFix: [{ message: m.regionStep1, link: 'https://www.xbox.com/en-US/regions' }],
	},
	minecraft_auth_adult_verification: {
		whatHappened: m.adultWhat,
		stepsToFix: [
			{ message: m.adultStep1, link: 'https://www.xbox.com' },
			{ message: m.adultStep2 },
		],
	},
	minecraft_auth_underage: {
		whatHappened: m.underageWhat,
		stepsToFix: [
			{
				message: m.underageStep1,
				link: 'https://help.minecraft.net/hc/en-us/articles/4408968616077',
			},
			{ message: m.underageStep2 },
		],
	},
	minecraft_auth_banned: {
		whatHappened: m.bannedWhat,
		stepsToFix: [
			{ message: m.bannedStep1, link: 'https://support.xbox.com' },
			{ message: m.bannedStep2 },
		],
	},
	minecraft_auth_restricted: {
		whatHappened: m.restrictedWhat,
		stepsToFix: [
			{ message: m.restrictedStep1, link: 'https://account.microsoft.com/family/' },
			{ message: m.restrictedStep2 },
		],
	},
	minecraft_auth_terms_not_accepted: {
		whatHappened: m.termsWhat,
		stepsToFix: [
			{ message: m.termsStep1, link: 'https://www.xbox.com' },
			{ message: m.termsStep2 },
		],
	},
	minecraft_auth_xsts_rejected: {
		whatHappened: m.xstsWhat,
		stepsToFix: [{ message: m.xstsStep1 }, { message: m.xstsStep2 }, { message: m.xstsStep3 }],
	},
}
