<script setup lang="ts">
import { Button, defineMessages, IntlFormatted, NewModal, useVIntl } from '@modrinth/ui'
import { ref } from 'vue'

const { formatMessage } = useVIntl()
const messages = defineMessages({
	header: { id: 'gecl.server.eula.header', defaultMessage: 'Minecraft 最终用户许可协议' },
	body: {
		id: 'gecl.server.eula.body',
		defaultMessage:
			'运行 Minecraft 服务器前，你需要阅读并同意<link>Minecraft 最终用户许可协议（EULA）</link>。同意后 gecl 会在服务器目录写入 eula.txt。',
	},
	cancel: { id: 'gecl.server.eula.cancel', defaultMessage: '取消' },
	accept: { id: 'gecl.server.eula.accept', defaultMessage: '我同意并启动' },
})

const modal = ref<InstanceType<typeof NewModal>>()
let resolve: ((accepted: boolean) => void) | undefined

function finish(accepted: boolean) {
	resolve?.(accepted)
	resolve = undefined
	if (accepted) modal.value?.hide()
}

function ask(): Promise<boolean> {
	finish(false)
	modal.value?.show()
	return new Promise((done) => {
		resolve = done
	})
}

defineExpose({ ask })
</script>

<template>
	<NewModal
		ref="modal"
		:header="formatMessage(messages.header)"
		max-width="520px"
		:on-hide="() => finish(false)"
	>
		<p class="m-0 leading-relaxed">
			<IntlFormatted :message-id="messages.body">
				<template #link="{ children }">
					<a
						href="https://aka.ms/MinecraftEULA"
						target="_blank"
						rel="noopener noreferrer"
						class="text-blue"
						><component :is="() => children"
					/></a>
				</template>
			</IntlFormatted>
		</p>
		<template #actions>
			<div class="flex justify-end gap-2">
				<Button type="outlined" @click="modal?.hide()">{{ formatMessage(messages.cancel) }}</Button>
				<Button type="colored" color="brand" @click="finish(true)">{{
					formatMessage(messages.accept)
				}}</Button>
			</div>
		</template>
	</NewModal>
</template>
