<template>
  <!-- The organisation screen's mail servers tab (docs/mail.md, 「Mail servers」): what the units below the chosen link
       may do with its servers, saved as it is chosen, its servers, and the form a new one is added in. -->
  <div class="flex flex-col gap-4" :data-mail-servers="props.link">
    <SettingsGroup>
      <SettingsRow :label="$t('mail.label.delegation')" :description="lockWords" data-mail-below>
        <ChoiceSelect
          :model-value="view?.delegation ?? undefined"
          :items="delegationItems"
          value-key="value"
          :loading="delegating"
          :disabled="delegating || view === null || !view.writable"
          :aria-label="$t('mail.aria.delegation')"
          data-mail-delegation
          @update:model-value="(value: unknown) => void delegate(value)"
        />
      </SettingsRow>
    </SettingsGroup>

    <MailServerList :servers="view?.servers ?? null" :failure="failure" :link="props.link" @edit="openForm($event, [$event.protocol])" @removed="read" />

    <div class="flex justify-end px-4">
      <UButton icon="i-material-symbols-add" :label="$t('mail.action.server_add')" :disabled="view === null || !view.writable" data-mail-add @click="openForm(null, SERVER_PROTOCOLS)" />
    </div>

    <MailServerForm v-model:open="formOpen" :server="editing" :protocols="formProtocols" :link="props.link" @saved="read" />
  </div>
</template>

<script setup lang="ts">
import { delegateMailLink, mailLink } from "../domain/mail-api";
import { mailFailure } from "../domain/mail-refusals";
import { SERVER_PROTOCOLS } from "../domain/mail-servers";

import type { MailLink, MailServer, ServerProtocol } from "../../shared/mail";

const props = defineProps<{
  // The link of the chain chosen: `platform` or `unit:<id>`.
  link: string;
}>();

const { t } = useI18n();

const view = ref<MailLink | null>(null);
const failure = ref("");
const delegating = ref(false);
const formOpen = ref(false);
const editing = ref<MailServer | null>(null);
const formProtocols = ref<readonly ServerProtocol[]>(SERVER_PROTOCOLS);

const delegationItems = computed(() => [
  { value: "inherit", label: props.link === "platform" ? t("mail.label.delegation_default") : t("mail.label.delegation_inherit") },
  { value: "allow", label: t("mail.label.delegation_allow") },
  { value: "lock", label: t("mail.label.delegation_lock") }
]);

// Who locks the link from above, where a lock does.
const lockWords = computed(() => {
  const lockedBy = view.value?.lockedBy ?? null;

  if (lockedBy === null) return "";
  if (lockedBy === "platform") return t("mail.label.locked_platform");

  const name = view.value?.lockerName ?? null;

  return name === null ? t("mail.label.locked_unit") : t("mail.label.locked_named", { name });
});

function openForm(server: MailServer | null, protocols: readonly ServerProtocol[]): void {
  editing.value = server;
  formProtocols.value = protocols;
  formOpen.value = true;
}

async function read(): Promise<void> {
  const link = props.link;

  failure.value = "";

  try {
    const answer = await mailLink(link);

    if (link === props.link) view.value = answer;
  } catch (error) {
    if (link !== props.link) return;

    view.value = null;
    failure.value = mailFailure(t, error, t("mail.error.org_read_failed"));
  }
}

async function delegate(value: unknown): Promise<void> {
  if (typeof value !== "string" || view.value === null || value === view.value.delegation) return;

  delegating.value = true;
  let refused = "";

  try {
    await delegateMailLink(props.link, value);
  } catch (error) {
    refused = mailFailure(t, error, t("mail.error.delegation_failed"));
  } finally {
    delegating.value = false;
  }

  await read();
  if (refused !== "") failure.value = refused;
}

onMounted(() =>
  watch(
    () => props.link,
    () => {
      view.value = null;
      void read();
    },
    { immediate: true }
  )
);
</script>
