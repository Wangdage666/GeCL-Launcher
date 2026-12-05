<script setup lang="ts">
import { defineMessages, NewModal, useVIntl } from '@modrinth/ui'
import { ref } from 'vue'
import AccountsCard from '@/features/minecraft-accounts/accounts-card.vue'
import { injectMinecraftAccounts } from '@/features/minecraft-accounts/context'
const { formatMessage } = useVIntl()
const messages = defineMessages({
	header: { id: 'gecl.minecraft-required.header', defaultMessage: '选择游玩账户' },
	body: {
		id: 'gecl.minecraft-required.body',
		defaultMessage: '启动游戏前请选择账户，可使用微软账户或离线账户。',
	},
})
const modal = ref<InstanceType<typeof NewModal>>()
const accountVisible = ref(false)
const accounts = injectMinecraftAccounts()
function show() {
	accountVisible.value = true
	modal.value?.show()
}
async function selected() {
	await accounts.value?.refreshValues()
	modal.value?.hide()
}
defineExpose({ show })
</script>
<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		max-width="440px"
		:on-hide="() => (accountVisible = false)"
	>
		<p class="m-0 mb-3 text-secondary">{{ formatMessage(messages.body) }}</p>
		<Suspense v-if="accountVisible"><AccountsCard @change="selected" /></Suspense>
	</NewModal>
</template>
