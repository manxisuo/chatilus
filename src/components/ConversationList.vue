<script setup lang="ts">
import { computed } from "vue";
import { useI18n } from "vue-i18n";
import type { ConversationSummary } from "../types";
import SourceMark from "./SourceMark.vue";
import { sourceLabel } from "../utils/dataSource";
import { formatSourceContextSummary } from "../utils/sourceContext";
import { type AppLocale, formatDateTime, intlLocale } from "../utils/locale";

const props = defineProps<{
  conversations: ConversationSummary[];
  activeId: string | null;
  loading: boolean;
  loadingMore: boolean;
  hasMore: boolean;
  loadedCount: number;
  totalCount: number | null;
}>();

const emit = defineEmits<{
  select: [id: string];
  toggleStar: [id: string, starred: boolean];
  loadMore: [];
}>();

const { t, locale } = useI18n();

function formatTime(timestamp: number | null) {
  if (!timestamp) return "";
  return formatDateTime(timestamp, locale.value as AppLocale);
}

const clock = computed(() => new Intl.DateTimeFormat(intlLocale(locale.value as AppLocale), {
  hour: "2-digit", minute: "2-digit",
}));
function shortTime(item: ConversationSummary, group: string) {
  const stamp = item.update_time ?? item.create_time;
  if (!stamp) return "";
  if (group === "reader.older" || group === "reader.week") {
    return new Date(stamp * 1000).toLocaleDateString(intlLocale(locale.value as AppLocale));
  }
  return clock.value.format(stamp * 1000);
}

const items = computed(() => props.conversations);

function dayGroup(item: ConversationSummary) {
  const stamp = item.update_time ?? item.create_time;
  if (!stamp) return "reader.older";
  const day = new Date(stamp * 1000);
  const delta = Math.round((new Date().setHours(0, 0, 0, 0) - day.setHours(0, 0, 0, 0)) / 86400000);
  if (delta === 0) return "gallery.timeGroup.today";
  if (delta === 1) return "gallery.timeGroup.yesterday";
  return delta > 1 && delta < 7 ? "reader.week" : "reader.older";
}

const groups = computed(() => items.value.map(dayGroup));

function onToggleStar(event: Event, id: string, starred: boolean) {
  event.stopPropagation();
  emit("toggleStar", id, !starred);
}

function onScroll(event: Event) {
  if (!props.hasMore || props.loading || props.loadingMore) {
    return;
  }

  const el = event.target as HTMLElement;
  if (el.scrollTop + el.clientHeight >= el.scrollHeight - 120) {
    emit("loadMore");
  }
}

const footerText = computed(() => {
  if (props.loadingMore) {
    return t("conversation.listFooter.loading");
  }
  if (props.hasMore) {
    if (props.totalCount != null) {
      return t("conversation.listFooter.loadMoreWithTotal", {
        loaded: props.loadedCount,
        total: props.totalCount,
      });
    }
    return t("conversation.listFooter.loadMore", { loaded: props.loadedCount });
  }
  if (props.totalCount != null) {
    return t("conversation.listFooter.totalConversations", { total: props.totalCount });
  }
  return t("conversation.listFooter.loadedConversations", { loaded: props.loadedCount });
});
</script>

<template>
  <div class="conversation-list">
    <el-skeleton v-if="loading" animated :rows="8" />
    <el-empty v-else-if="items.length === 0" :description="t('conversation.emptyList')" />
    <div v-else class="list-scroll" @scroll.passive="onScroll">
      <template v-for="(item, i) in items" :key="item.id">
      <div v-if="groups[i] !== groups[i - 1]" class="day-group">{{ t(groups[i]) }}</div>
      <button
        class="conversation-item"
        :class="{
          'cl-nav-item-active': item.id === activeId,
          starred: item.is_starred,
        }"
        @click="emit('select', item.id)"
      >
        <div class="row-top">
          <div class="title-wrap">
            <div class="title-line">
              <SourceMark :source="item.source" />
              <div class="title" :title="item.title">{{ item.title }}</div>
            </div>
          </div>
          <span
            class="star"
            :class="{ active: item.is_starred }"
            @click="onToggleStar($event, item.id, item.is_starred)"
          >
            {{ item.is_starred ? "★" : "☆" }}
          </span>
        </div>
        <div v-if="formatSourceContextSummary(item.source_contexts)" class="context-line" :title="formatSourceContextSummary(item.source_contexts) ?? undefined">
          {{ formatSourceContextSummary(item.source_contexts) }}
        </div>
        <div v-if="item.tags.length" class="tags">
          <span v-for="tag in item.tags" :key="tag" class="tag">{{ tag }}</span>
        </div>
        <div class="meta">
          <span class="meta-source">{{ sourceLabel(item.source) }}</span>
          <span :title="formatTime(item.update_time ?? item.create_time)">{{ shortTime(item, groups[i]) }}</span>
          <span>{{ t("common.messages", { count: item.message_count }) }}</span>
        </div>
      </button>
      </template>
      <div class="list-footer">{{ footerText }}</div>
    </div>
  </div>
</template>

<style scoped>
.conversation-list {
  height: 100%;
  display: flex;
  flex-direction: column;
  min-height: 0;
}

.list-scroll {
  overflow: auto;
  padding-inline: 8px;
  flex: 1;
  min-height: 0;
}

.day-group {
  position: sticky;
  top: 0;
  z-index: 1;
  padding: 8px 16px;
  font-size: 12px;
  font-weight: 600;
  color: var(--cl-text-muted);
  background: var(--cl-panel);
}

.conversation-item {
  width: 100%;
  border: none;
  background: transparent;
  text-align: left;
  padding: var(--cl-row-padding, 12px) 10px;
  margin-bottom: 4px;
  border-radius: 9px;
  cursor: pointer;
  container-type: inline-size;
}

.conversation-item:hover:not(.cl-nav-item-active) { background: var(--cl-hover); }
.conversation-item.cl-nav-item-active {
  background: var(--cl-panel-elevated);
  box-shadow: inset 0 0 0 1px var(--cl-accent-soft), 0 2px 6px #122a360c;
}
.cl-nav-item-active .title { color: var(--cl-search-spotlight-bar); font-weight: 600; }
.conversation-item:not(.cl-nav-item-active) :deep(.source-mark) {
  color: color-mix(in srgb, var(--source-color) 78%, var(--cl-text));
  background: color-mix(in srgb, var(--source-color) 12%, transparent);
}
.conversation-item:not(:hover, :focus-within) .star:not(.active) { opacity: 0; }
@container (max-width: 192px) {
  .meta-source { display: none; }
}

.row-top {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}

.title-wrap {
  flex: 1;
  min-width: 0;
}

.title-line {
  display: flex;
  align-items: flex-start;
  gap: 8px;
}

.title {
  flex: 1;
  min-width: 0;
  font-size: 14px;
  overflow-wrap: anywhere;
  font-weight: 500;
  color: var(--cl-text);
  line-height: 1.4;
  display: -webkit-box;
  -webkit-line-clamp: 2;
  -webkit-box-orient: vertical;
  overflow: hidden;
}

.star {
  flex-shrink: 0;
  font-size: 14px;
  color: var(--cl-text-muted);
  padding: 0 2px;
}

.star.active {
  color: #e6a23c;
}

.tags {
  margin-left: 32px;
  display: flex;
  flex-wrap: wrap;
  gap: 4px;
  margin-top: 6px;
}

.tag {
  font-size: 11px;
  padding: 1px 6px;
  border-radius: 4px;
  background: var(--cl-selected);
  color: var(--cl-text-muted);
}

.context-line {
  margin: 4px 0 0 32px;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
  font-size: 11px;
  line-height: 1.4;
  color: var(--cl-text-muted);
}

.meta {
  margin: 5px 0 0 32px;
  flex-wrap: wrap;
  display: flex;
  justify-content: space-between;
  gap: 2px 6px;
  font-size: 12px;
  color: var(--cl-text-muted);
}
.meta-source { min-width: 0; max-width: 40%; white-space: nowrap; overflow: hidden; text-overflow: ellipsis; }

.list-footer {
  padding: 12px 16px 16px;
  text-align: center;
  font-size: 12px;
  color: var(--cl-text-muted);
}
</style>
