<script setup lang="ts">
import { computed, ref, watch, withDefaults } from "vue";
import { Close } from "@element-plus/icons-vue";
import { useI18n } from "vue-i18n";
import InspectorSection from "./InspectorSection.vue";
import type { ConversationSummary, MessageView } from "../types";
import { sourceLabel, sourceAccentColor } from "../utils/dataSource";
import { formatSourceContextLine, sourceContextIdHint } from "../utils/sourceContext";
import { type AppLocale, formatDateTime } from "../utils/locale";

const props = withDefaults(
  defineProps<{
    conversation: ConversationSummary;
    messages: MessageView[];
    currentQuestion: string;
    variant?: "panel" | "drawer";
  }>(),
  { variant: "panel" },
);

const { t, locale } = useI18n();
const emit = defineEmits<{ jump: [id: string, path?: string]; hide: [] }>();
const tabs = ["info", "outline", "assets"] as const;
const tab = ref<typeof tabs[number]>("info");
const questions = computed(() => props.messages.filter(m => m.role === "user" && (m.content.trim() || m.attachments.length)));
const files = computed(() => props.messages.flatMap((m, i) =>
  m.attachments.map(a => ({ id: m.id, number: i + 1, ...a }))));
const outline = ref<HTMLElement>();
watch([tab, () => props.currentQuestion], () => {
  const list = outline.value;
  const active = list?.querySelector<HTMLElement>('[aria-current="true"]');
  if (!list || !active) return;
  const bounds = list.getBoundingClientRect();
  const item = active.getBoundingClientRect();
  if (item.top < bounds.top || item.bottom > bounds.bottom) {
    list.scrollTop += item.top - bounds.top - bounds.height / 3;
  }
}, { flush: "post" });

function formatTime(timestamp: number | null) {
  return formatDateTime(timestamp, locale.value as AppLocale);
}

const imageCount = computed(() =>
  props.messages.reduce((sum, message) => sum + message.attachments.length, 0),
);

const codeMessageCount = computed(() =>
  props.messages.filter((message) => message.content.includes("```")).length,
);

const timeSpan = computed(() => {
  const times = props.messages
    .map((message) => message.create_time)
    .filter((value): value is number => value != null);
  if (times.length === 0) {
    return {
      start: props.conversation.create_time,
      end: props.conversation.update_time,
    };
  }
  return {
    start: Math.min(...times),
    end: Math.max(...times),
  };
});
</script>

<template>
  <aside
    class="conv-info"
    :class="{ drawer: variant === 'drawer' }"
    :aria-label="t('conversation.infoAria')"
  >
    <div class="panel-tabs">
      <button v-for="name in tabs" :key="name" type="button" :aria-pressed="tab === name"
        @click="tab = name">{{ t('reader.' + name) }}</button>
      <button v-if="variant !== 'drawer'" type="button" :aria-label="t('reader.hide')" @click="emit('hide')">
        <el-icon><Close /></el-icon>
      </button>
    </div>
    <div v-if="tab === 'outline'" ref="outline" class="panel-body">
      <p v-if="!questions.length">{{ t("reader.noOutline") }}</p>
      <button v-for="(q, i) in questions" :key="q.id" class="outline-row" type="button"
        :aria-current="q.id === currentQuestion" :title="q.content.slice(0, 300)"
        @click="emit('jump', q.id)">
        <small>{{ i + 1 }}</small>
        <span>{{ q.content.trim().slice(0, 150) || t("reader.imageQuestion") }}</span>
      </button>
    </div>
    <div v-else-if="tab === 'assets'" class="panel-body">
      <p v-if="!files.length">{{ t("reader.noAssets") }}</p>
      <button v-for="(file, i) in files" :key="file.id + file.path" class="outline-row"
        type="button" :title="file.file_key" @click="emit('jump', file.id, file.path)">
        <small>{{ i + 1 }}</small>
        <span>{{ t("reader.msg", { n: file.number }) }} · {{ t("gallery.source." + (file.source === "unknown" ? "image" : file.source)) }}
          <small>{{ file.file_key }}</small>
        </span>
      </button>
    </div>
    <div v-else class="panel-body">
    <InspectorSection :title="t('conversation.sectionBasic')">
      <dl class="cl-inspector-props">
        <div class="cl-inspector-row">
          <dt>{{ t("conversation.source") }}</dt>
          <dd class="source-value">
            <span
              class="source-dot"
              :style="{ background: sourceAccentColor(conversation.source) }"
            />
            {{ sourceLabel(conversation.source ?? "chatgpt") }}
          </dd>
        </div>
        <div v-if="conversation.model" class="cl-inspector-row">
          <dt>{{ t("conversation.model") }}</dt>
          <dd>{{ conversation.model }}</dd>
        </div>
        <div class="cl-inspector-row">
          <dt>{{ t("conversation.messageCount") }}</dt>
          <dd>{{ t("common.messages", { count: conversation.message_count }) }}</dd>
        </div>
        <div class="cl-inspector-row">
          <dt>{{ t("conversation.imageCount") }}</dt>
          <dd>{{ t("common.images", { count: imageCount }) }}</dd>
        </div>
        <div v-if="codeMessageCount > 0" class="cl-inspector-row">
          <dt>{{ t("conversation.withCode") }}</dt>
          <dd>{{ t("conversation.codeMessages", { count: codeMessageCount }) }}</dd>
        </div>
        <div class="cl-inspector-row">
          <dt>{{ t("conversation.started") }}</dt>
          <dd>{{ formatTime(timeSpan.start) }}</dd>
        </div>
        <div class="cl-inspector-row">
          <dt>{{ t("conversation.updated") }}</dt>
          <dd>{{ formatTime(timeSpan.end) }}</dd>
        </div>
      </dl>
    </InspectorSection>

    <InspectorSection
      v-if="conversation.source_contexts?.length || conversation.tags.length"
      :title="t('conversation.sectionContext')"
    >
      <dl class="cl-inspector-props">
        <div v-if="conversation.source_contexts?.length" class="cl-inspector-row">
          <dt>{{ t("conversation.sourceContext") }}</dt>
          <dd class="context-list">
            <span
              v-for="context in conversation.source_contexts"
              :key="context.id"
              class="context-line"
            >
              <span>{{ formatSourceContextLine(context) }}</span>
              <span v-if="sourceContextIdHint(context)" class="context-id">
                {{ sourceContextIdHint(context) }}
              </span>
            </span>
          </dd>
        </div>
        <div v-if="conversation.tags.length > 0" class="cl-inspector-row">
          <dt>{{ t("conversation.tags") }}</dt>
          <dd class="tag-list">
            <span v-for="tag in conversation.tags" :key="tag" class="tag-pill">{{ tag }}</span>
          </dd>
        </div>
      </dl>
    </InspectorSection>
    </div>
  </aside>
</template>

<style scoped>
.conv-info {
  width: var(--cl-insight-width);
  flex-shrink: 0;
  border-left: 1px solid var(--cl-border-subtle);
  background: var(--cl-panel);
  padding: 12px;
  display: flex;
  flex-direction: column;
  min-height: 0;
  height: 100%;
}

.panel-tabs { display: flex; gap: 4px; padding-bottom: 10px; }
.panel-tabs button, .outline-row {
  color: var(--cl-text-muted); background: transparent; border: none; cursor: pointer;
  border-radius: 6px; padding: 7px; font-size: 13px;
}
.panel-tabs button[aria-pressed] { flex: 1; }
.panel-tabs button:hover, .outline-row:hover { background: var(--cl-hover); }
.panel-tabs button[aria-pressed=true], .outline-row[aria-current=true] {
  color: var(--cl-text); background: var(--cl-nav-item-active-bg); font-weight: 600;
}
.panel-body { overflow: auto; color: var(--cl-text-muted); font-size: 13px; }
.outline-row { display: flex; gap: 10px; width: 100%; text-align: left; line-height: 1.6; margin: 3px 0; }
.outline-row small { display: block; min-width: 18px; font-variant-numeric: tabular-nums; }
.outline-row span { display: -webkit-box; -webkit-line-clamp: 2; -webkit-box-orient: vertical; overflow: hidden; overflow-wrap: anywhere; }

.source-value {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.source-dot {
  width: 7px;
  height: 7px;
  border-radius: 50%;
  flex-shrink: 0;
}

.tag-list {
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
}

.tag-pill {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--cl-selected);
  color: var(--cl-text-muted);
}

.context-list {
  display: flex;
  flex-direction: column;
  gap: 4px;
}

.context-line {
  color: var(--cl-text-muted);
  font-size: 11px;
  line-height: 1.4;
  display: flex;
  flex-direction: column;
  gap: 2px;
}

.context-id {
  font-family: ui-monospace, monospace;
  font-size: 10px;
  word-break: break-all;
  opacity: 0.85;
}

.conv-info.drawer {
  width: 100%;
  border-left: none;
  padding: 0;
  background: transparent;
}
</style>
