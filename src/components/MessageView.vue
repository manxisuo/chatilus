<script setup lang="ts">
import { computed, nextTick, onUnmounted, reactive, ref, watch } from "vue";
import { ElMessage } from "element-plus";
import SourceMark from "./SourceMark.vue";
import { sourceLabel } from "../utils/dataSource";
import { User, Search, CopyDocument, ArrowUp, ArrowDown, Top, Bottom, Close, Star, StarFilled, Download, Tickets, PriceTag } from "@element-plus/icons-vue";
import { useConversationFind } from "../composables/useConversationFind";
import { useReadingPosition } from "../composables/useReadingPosition";
import { useI18n } from "vue-i18n";
import { convertFileSrc } from "@tauri-apps/api/core";
import { readImageDataUrl } from "../api";
import { interceptExternalLinkClick } from "../utils/externalLink";
import { renderMarkdown } from "../utils/markdown";
import "katex/dist/katex.min.css";
import { vMermaid } from "../utils/mermaid";
import { vSvg } from "../utils/svgPreview";
import { attachmentCacheKey } from "../utils/attachment";
import { type AppLocale, formatDateTime, intlLocale } from "../utils/locale";
import ImageLightbox from "./ImageLightbox.vue";
import type { MessageView as MessageItem } from "../types";

const props = defineProps<{
  messages: MessageItem[];
  conversationId: string | null;
  currentQuestion: string;
  visible: boolean;
  jumpVersion: number;
  title: string;
  loading: boolean;
  conversationStarred: boolean;
  conversationTags: string[];
  dataSource?: string | null;
  highlightMessageId?: string | null;
  highlightImagePath?: string | null;
  showInfoButton?: boolean;
}>();

const emit = defineEmits<{
  toggleConversationStar: [];
  exportMarkdown: [];
  toggleMessageStar: [messageId: string, starred: boolean];
  openConversationInfo: [];
  manageTags: [];
  question: [id: string];
}>();

const { t, locale } = useI18n();

const imageSrcCache = reactive<Record<string, string>>({});
const lightboxVisible = ref(false);
const lightboxIndex = ref(0);
const messagesContainerRef = ref<HTMLElement | null>(null);
const highlightPulseKey = ref(0);
const localTarget = ref<{ id: string; path?: string } | null>(null);
const targetId = computed(() => localTarget.value?.id ?? props.highlightMessageId);
const targetPath = computed(() => localTarget.value ? localTarget.value.path : props.highlightImagePath);
const { onScroll, stopRestore, holdQuestion, releaseHold } = useReadingPosition(
  props.conversationId, messagesContainerRef, () => !!targetId.value, id => emit("question", id),
);
const { input: findInput, visible: finding, query: term, count, current, step, openFind, closeFind, refresh } =
  useConversationFind(messagesContainerRef, cancelMessageJump);
watch(() => [props.highlightMessageId, props.highlightImagePath, props.jumpVersion] as const, () => {
  localTarget.value = null;
  if (props.highlightMessageId) closeFind();
});
watch(() => props.visible, visible => {
  if (!visible) {
    cancelMessageJump();
    closeFind();
  }
});
watch(locale, () => { if (finding.value) refresh(); }, { flush: "post" });
function jumpTo(id: string, path?: string) {
  closeFind();
  stopRestore();
  const questionId = questionIdFor(id);
  if (questionId) holdQuestion(questionId);
  localTarget.value = { id, path };
}

function move(direction: number) {
  const el = messagesContainerRef.value;
  if (!el) return;
  cancelMessageJump();
  const ids = questionIds.value;
  if (Math.abs(direction) === 2) {
    el.scrollTop = direction > 0 ? el.scrollHeight : 0;
    if (ids.length) holdQuestion(direction > 0 ? ids[ids.length - 1] : ids[0]);
    return;
  }
  if (!ids.length) return;
  let index = ids.indexOf(props.currentQuestion);
  if (index < 0) index = direction > 0 ? -1 : 0;
  const next = index + direction;
  if (next < 0 || next >= ids.length) return;
  jumpTo(ids[next]);
}

async function copyText(text: string) {
  try {
    await navigator.clipboard.writeText(text);
    ElMessage.success({ message: t("reader.copied"), duration: 1300 });
  } catch {
    ElMessage.error(t("reader.failed"));
  }
}
function handleContentClick(event: MouseEvent) {
  const button = (event.target as HTMLElement)?.closest(".copy-code");
  if (button) {
    const code = button.closest(".code-block")?.querySelector("pre code");
    if (code) void copyText(code.textContent ?? "");
  } else interceptExternalLinkClick(event);
}

defineExpose({ openFind, jumpTo });

let scrollSession = 0;
let resizeObserver: ResizeObserver | null = null;
let resizeTimer: ReturnType<typeof setTimeout> | null = null;
let scrollWatchTimer: ReturnType<typeof setTimeout> | null = null;

function stopScrollWatch() {
  resizeObserver?.disconnect();
  resizeObserver = null;
  if (resizeTimer) {
    clearTimeout(resizeTimer);
    resizeTimer = null;
  }
  if (scrollWatchTimer) {
    clearTimeout(scrollWatchTimer);
    scrollWatchTimer = null;
  }
}

function cancelMessageJump() {
  releaseHold();
  stopRestore();
  scrollSession++;
  stopScrollWatch();
}

function questionIdFor(messageId: string) {
  const messages = renderedMessages.value;
  const index = messages.findIndex(message => message.id === messageId);
  for (let i = index; i >= 0; i--) {
    if (messages[i].role === "user") return messages[i].id;
  }
  return "";
}

onUnmounted(cancelMessageJump);

watch(
  () => props.messages,
  () => {
    lightboxVisible.value = false;
    stopScrollWatch();
  },
);

function layoutAffectingImages(
  container: HTMLElement,
  target: HTMLElement,
): HTMLImageElement[] {
  const images: HTMLImageElement[] = [];
  for (const message of container.querySelectorAll("article.message")) {
    images.push(...message.querySelectorAll<HTMLImageElement>("img"));
    if (message === target) break;
  }
  return images;
}

function waitForImages(images: HTMLImageElement[]): Promise<void> {
  const pending = images.filter((image) => !image.complete);
  if (pending.length === 0) return Promise.resolve();
  return new Promise((resolve) => {
    let remaining = pending.length;
    const done = () => {
      remaining -= 1;
      if (remaining === 0) resolve();
    };
    for (const image of pending) {
      image.addEventListener("load", done, { once: true });
      image.addEventListener("error", done, { once: true });
    }
  });
}

const HIGHLIGHT_SCROLL_TOP_GAP = 8;

function scrollElementToTop(
  container: HTMLElement,
  target: HTMLElement,
) {
  const containerRect = container.getBoundingClientRect();
  // 长回复中图片可能位于正文下方，优先让目标图片出现在视口。
  const imageRect = target.querySelector(".located-image")?.getBoundingClientRect();
  const messageRect = target.getBoundingClientRect();
  const targetRect = imageRect && imageRect.bottom - messageRect.top > container.clientHeight
    ? imageRect
    : messageRect;
  const offset = targetRect.top - containerRect.top + container.scrollTop;
  const scrollTop = offset - HIGHLIGHT_SCROLL_TOP_GAP;
  container.scrollTo({
    top: Math.max(0, scrollTop),
    // Do not leave a compositor animation running after the reader scrolls manually.
    behavior: "instant",
  });
}

function startScrollWatch(
  session: number,
  container: HTMLElement,
  target: HTMLElement,
) {
  stopScrollWatch();

  const correct = () => {
    if (session !== scrollSession || !targetId.value) return;
    const currentTarget = document.getElementById(`message-${targetId.value}`);
    if (currentTarget) scrollElementToTop(container, currentTarget);
  };

  const scheduleCorrection = () => {
    if (session !== scrollSession) return;
    if (resizeTimer) clearTimeout(resizeTimer);
    resizeTimer = setTimeout(correct, 50);
  };

  resizeObserver = new ResizeObserver(scheduleCorrection);
  resizeObserver.observe(container);
  for (const message of container.querySelectorAll("article.message")) {
    resizeObserver.observe(message);
    if (message === target) break;
  }

  scrollWatchTimer = setTimeout(() => {
    if (session === scrollSession) stopScrollWatch();
  }, 4000);
}

async function scrollToHighlightedMessage() {
  const session = ++scrollSession;
  stopScrollWatch();

  if (!targetId.value || !props.visible || props.loading || props.messages.length === 0) {
    return;
  }

  await nextTick();
  await new Promise<void>((resolve) => {
    requestAnimationFrame(() => requestAnimationFrame(() => resolve()));
  });
  if (session !== scrollSession) return;

  const container = messagesContainerRef.value;
  const target = document.getElementById(`message-${targetId.value}`);
  if (!container || !target) return;

  // 不让未完成加载的历史图片无限期阻塞定位。
  await Promise.race([
    waitForImages(layoutAffectingImages(container, target)),
    new Promise<void>((resolve) => setTimeout(resolve, 500)),
  ]);
  if (session !== scrollSession) return;

  await new Promise<void>((resolve) => requestAnimationFrame(() => resolve()));
  if (session !== scrollSession) return;

  const currentTarget = document.getElementById(`message-${targetId.value}`);
  if (!container || !currentTarget) return;

  scrollElementToTop(container, currentTarget);
  startScrollWatch(session, container, currentTarget);
}

watch(
  () => [localTarget.value, props.highlightMessageId, props.highlightImagePath, props.jumpVersion, props.loading, props.messages] as const,
  () => {
    if (targetId.value) {
      highlightPulseKey.value += 1;
    }
    void scrollToHighlightedMessage();
  },
  { immediate: true },
);

const galleryImages = computed(() =>
  props.messages.flatMap((message) =>
    message.attachments.map((attachment) => ({
      path: attachment.path,
      fileKey: attachment.file_key,
    })),
  ),
);

const clock = computed(() => new Intl.DateTimeFormat(intlLocale(locale.value as AppLocale), {
  hour: "2-digit", minute: "2-digit",
}));
function messageTime(timestamp: number | null, previous?: number | null) {
  if (!timestamp) return "";
  const date = new Date(timestamp * 1000);
  if (previous && date.toDateString() !== new Date(previous * 1000).toDateString()) {
    return formatTime(timestamp);
  }
  return clock.value.format(date);
}

function formatTime(timestamp: number | null) {
  if (!timestamp) return "";
  return formatDateTime(timestamp, locale.value as AppLocale);
}

function assistantLabel(source?: string | null) {
  switch (source?.toLowerCase()) {
    case "cursor":
      return "Cursor";
    case "codex":
      return "Codex";
    case "claude":
      return "Claude";
    case "gemini":
      return "Gemini";
    case "deepseek":
      return "DeepSeek";
    case "copilot":
      return "Copilot";
    case "grok":
      return "Grok";
    case "grokbot":
      return "Grok Bot";
    case "opencode":
      return "OpenCode";
    case "mimo":
      return "MiMo";
    case "minimaxcode":
      return "MiniMax Code";
    case "chatgpt":
      return "ChatGPT";
    default:
      return t("common.assistant");
  }
}

function roleLabel(role: string) {
  if (role === "user") return t("common.you");
  if (role === "assistant") return assistantLabel(props.dataSource);
  if (role === "system") {
    return props.dataSource?.toLowerCase() === "cursor"
      ? "Cursor"
      : t("common.system");
  }
  return role;
}

function sanitizeContent(content: string) {
  return content
    .split("\n")
    .filter((line) => {
      const trimmed = line.trim();
      return trimmed !== "[image_asset_pointer]" && trimmed !== "[multimodal_text]" && trimmed !== "[user_editable_context]";
    })
    .join("\n")
    .trim();
}

function imageSrc(path: string) {
  if (!imageSrcCache[path]) {
    imageSrcCache[path] = convertFileSrc(path);
  }
  return imageSrcCache[path];
}

async function onImageError(path: string) {
  if (imageSrcCache[path]?.startsWith("data:")) {
    return;
  }
  try {
    imageSrcCache[path] = await readImageDataUrl(path);
  } catch {
    imageSrcCache[path] = "";
  }
}

function openLightbox(path: string) {
  const index = galleryImages.value.findIndex((item) => item.path === path);
  if (index < 0) return;
  lightboxIndex.value = index;
  lightboxVisible.value = true;
}

// Keep Markdown parsing independent of star, tag and attachment updates.
const markdownCache = new WeakMap<object, { source: string; label: string; html: string }>();
function messageHtml(message: { content: string }) {
  const label = t("reader.code");
  const cached = markdownCache.get(message);
  if (cached && cached.source === message.content && cached.label === label) return cached.html;
  const html = renderMarkdown(sanitizeContent(message.content), label);
  markdownCache.set(message, { source: message.content, label, html });
  return html;
}

const renderedMessages = computed(() =>
  props.messages
    .map((message) => ({
      ...message,
      html: messageHtml(message),
    }))
    .filter((message) => message.html.trim() || message.attachments.length > 0),
);

const questionIds = computed(() => renderedMessages.value
  .filter(message => message.role === "user").map(message => message.id));
const questionNumber = computed(() => Math.max(1, questionIds.value.indexOf(props.currentQuestion) + 1));
const titleScrolled = ref(false);
function trackScroll(event: Event) {
  titleScrolled.value = (event.currentTarget as HTMLElement).scrollTop > 60;
  onScroll();
}

const eagerImageMessageIds = computed(() => {
  if (!targetId.value) return null;
  const ids = new Set<string>();
  for (const message of renderedMessages.value) {
    ids.add(message.id);
    if (message.id === targetId.value) break;
  }
  return ids;
});

function shouldEagerLoadImages(messageId: string) {
  return eagerImageMessageIds.value?.has(messageId) ?? false;
}
</script>

<template>
  <div class="message-view">
    <div v-if="loading" class="loading-wrap">
      <el-skeleton animated :rows="10" />
    </div>
    <el-empty v-else-if="messages.length === 0" :description="t('conversation.selectPrompt')" />
    <template v-else>
      <header class="header">
        <div class="breadcrumb" :title="title">
          {{ t('nav.chats') }}　/　{{ titleScrolled ? title : sourceLabel(dataSource) }}
        </div>
        <div class="header-actions">
          <button class="tool" :title="t('reader.find') + ' · Ctrl+F'" :aria-label="t('reader.find')" @click="openFind"><el-icon><Search /></el-icon></button>
          <button class="tool" :title="t('tags.manage')" :aria-label="t('tags.manage')" @click="emit('manageTags')"><el-icon><PriceTag /></el-icon></button>
          <button class="tool" :title="t('conversation.star')" :aria-label="t('conversation.star')" :aria-pressed="conversationStarred" @click="emit('toggleConversationStar')">
            <el-icon><StarFilled v-if="conversationStarred" style="color:var(--el-color-warning)" /><Star v-else /></el-icon>
          </button>
          <button class="tool" :title="t('conversation.exportMarkdown')" :aria-label="t('conversation.exportMarkdown')" @click="emit('exportMarkdown')"><el-icon><Download /></el-icon></button>
          <button v-if="showInfoButton" class="tool" :title="t('reader.details')" :aria-label="t('reader.details')" @click="emit('openConversationInfo')"><el-icon><Tickets /></el-icon></button>
        </div>
      </header>
      <div v-if="finding" class="find-bar" role="search" @keydown.esc.stop="closeFind">
        <el-icon><Search /></el-icon>
        <input ref="findInput" v-model="term" :placeholder="t('reader.find')" :aria-label="t('reader.find')"
          @keydown.enter.prevent="!$event.isComposing && step($event.shiftKey ? -1 : 1)" />
        <span aria-live="polite">{{ term ? (count ? (current + 1) + ' / ' + count : t('reader.empty')) : '' }}</span>
        <button class="tool" :disabled="!count" :title="t('common.previous')" @click="step(-1)"><el-icon><ArrowUp /></el-icon></button>
        <button class="tool" :disabled="!count" :title="t('common.next')" @click="step(1)"><el-icon><ArrowDown /></el-icon></button>
        <button class="tool" :title="t('common.close')" @click="closeFind"><el-icon><Close /></el-icon></button>
      </div>
      <div
        ref="messagesContainerRef"
        class="messages"
        @wheel.passive="cancelMessageJump"
        @touchstart.passive="cancelMessageJump"
        @scroll.passive="trackScroll"
        @pointerdown="cancelMessageJump"
        @click="handleContentClick"
      >
        <div class="header-main">
          <h2 :title="title">{{ title }}</h2>
          <div class="header-meta">
            <span v-if="renderedMessages[0]?.create_time" class="count">{{ formatTime(renderedMessages[0].create_time) }} ·</span>
            <span class="count">{{ t("common.messages", { count: renderedMessages.length }) }}</span>
            <span v-for="tag in conversationTags" :key="tag" class="reader-tag">{{ tag }}</span>
          </div>
        </div>
        <article
          v-for="(message, index) in renderedMessages"
          :key="message.id"
          :id="`message-${message.id}`"
          class="message"
          tabindex="0"
          :data-role="message.role"
          :class="{
            user: message.role === 'user',
            assistant: message.role === 'assistant',
            system: message.role === 'system',
            starred: message.is_starred,
            highlighted: message.id === targetId,
          }"
          :data-pulse="
            message.id === targetId ? highlightPulseKey : undefined
          "
        >
          <div class="message-head">
            <div class="head-left">
              <el-icon v-if="message.role === 'user'" class="avatar"><User /></el-icon>
              <SourceMark v-else-if="message.role === 'assistant'" :source="dataSource" />
              <span class="role">{{ roleLabel(message.role) }}</span>
              <span class="time" :title="formatTime(message.create_time)">
                {{ messageTime(message.create_time, renderedMessages[index - 1]?.create_time) }}
              </span>
              <span
                v-if="message.id === targetId && (targetPath || !localTarget)"
                class="search-match-badge"
              >
                {{ t(targetPath ? "gallery.located" : "search.matched") }}
              </span>
              <el-button
                class="star-btn"
                text
                size="small"
                :type="message.is_starred ? 'warning' : 'default'"
                @click="
                  emit('toggleMessageStar', message.id, !message.is_starred)
                "
              >
                {{ message.is_starred ? "★" : "☆" }}
              </el-button>
            </div>
            <div class="message-tools">
              <button v-if="message.content.trim()" type="button" class="tool copy-message" :title="t('reader.copy')" :aria-label="t('reader.copy')" @click="copyText(message.content)"><el-icon><CopyDocument /></el-icon></button>
            </div>
          </div>
          <div
            v-if="message.html.trim()"
            class="content message-markdown selectable-text"
            v-mermaid="t('reader.diagramError')"
            v-svg="t('reader.svgError')"
            v-html="message.html"
          />
          <div v-if="message.attachments.length" class="attachments"
            :class="{ multiple: message.attachments.length > 1 }">
            <figure
              v-for="attachment in message.attachments"
              :key="attachmentCacheKey(attachment)"
              class="attachment"
              :class="{ 'located-image': message.id === targetId && attachment.path === targetPath }"
            >
              <img
                v-if="imageSrcCache[attachment.path] !== ''"
                :src="imageSrc(attachment.path)"
                :alt="attachment.file_key"
                class="thumb"
                :loading="shouldEagerLoadImages(message.id) ? 'eager' : 'lazy'"
                @error="onImageError(attachment.path)"
                @click="openLightbox(attachment.path)"
              />
              <div v-else class="image-missing">
                {{ t("conversation.imageLoadFailed", { key: attachment.file_key }) }}
              </div>
            </figure>
          </div>
        </article>
      </div>
      <div class="reader-nav">
        <button class="tool" :title="t('reader.start')" @click="move(-2)"><el-icon><Top /></el-icon></button>
        <button class="tool" @click="move(-1)"><el-icon><ArrowUp /></el-icon>{{ t("reader.previous") }}</button>
        <span v-if="questionIds.length" class="position">{{ questionNumber }} / {{ questionIds.length }}</span>
        <button class="tool" @click="move(1)">{{ t("reader.next") }}<el-icon><ArrowDown /></el-icon></button>
        <button class="tool" :title="t('reader.end')" @click="move(2)"><el-icon><Bottom /></el-icon></button>
      </div>
    </template>

    <ImageLightbox
      v-model:visible="lightboxVisible"
      :images="galleryImages"
      :initial-index="lightboxIndex"
      :resolve-src="imageSrc"
      :on-image-error="onImageError"
    />
  </div>
</template>

<style scoped>
.message-view {
  height: 100%;
  display: flex;
  flex-direction: column;
  background: var(--cl-panel-elevated);
  min-height: 0;
}

.loading-wrap {
  padding: 24px;
}

.header {
  display: flex;
  justify-content: space-between;
  gap: 16px;
  align-items: center;
  padding: 11px 20px;
  border-bottom: 1px solid var(--cl-border-subtle);
  background: var(--cl-panel-elevated);
  flex-shrink: 0;
}

.breadcrumb {
  color: var(--cl-text-muted);
  font-size: 13px;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}
.header-main {
  max-width: var(--cl-content-max-width);
  margin: 0 auto 22px;
}
.header-main h2 {
  font-size: clamp(20px, 1.65vw, 25px);
  line-height: 1.4;
  margin: 0;
  overflow-wrap: anywhere;
  display: -webkit-box;
  -webkit-line-clamp: 3;
  -webkit-box-orient: vertical;
  overflow: hidden;
}
.reader-tag {
  padding: 2px 8px;
  font-size: 12px;
  border-radius: 5px;
  background: var(--cl-accent-soft);
  color: var(--cl-search-spotlight-bar);
  overflow-wrap: anywhere;
}

.header-meta {
  display: flex;
  flex-wrap: wrap;
  align-items: center;
  gap: 8px;
  margin-top: 8px;
}

.count {
  font-size: 12px;
  color: var(--cl-text-muted);
}

button.tool {
  cursor: pointer; display: inline-flex; align-items: center; justify-content: center;
  border: 0; background: transparent; color: var(--cl-text-muted);
  border-radius: 6px; height: 30px; min-width: 30px; font-size: 12px; gap: 6px;
}
.tool .el-icon { font-size: 16px; }
.tool:hover, .tool:focus-visible { color: var(--cl-text); background: var(--cl-hover); }
.tool:disabled { opacity: .4; cursor: default; }
.reader-nav, .find-bar, .message-tools { display: flex; align-items: center; gap: 6px; }
.message-tools { margin-block: -5px; }
.copy-message { opacity: 0; }
.message:hover .copy-message, .message:focus-within .copy-message { opacity: 1; }
.reader-nav, .find-bar {
  background: var(--cl-panel-elevated); font-size: 12px; color: var(--cl-text-muted);
  padding: 5px 16px; flex-shrink: 0;
}
.reader-nav {
  justify-content: center;
  align-self: center;
  border: 1px solid var(--cl-border-subtle);
  border-radius: 24px;
  box-shadow: 0 3px 12px #1739490c;
  padding: 3px 7px;
  margin: 8px 0 12px;
}
.position { color: var(--cl-search-spotlight-bar); font-variant-numeric: tabular-nums; }
@media (max-width: 1100px) {
  .reader-nav { gap: 2px; }
  .header { gap: 4px; padding-inline: 12px; }
}
.find-bar { border-bottom: 1px solid var(--cl-border); }
.find-bar input { flex: 1; min-width: 40px; color: var(--cl-text); border: none; outline: none; background: transparent; font-size: 14px; }
.content :deep(.code-block) { position: relative; margin-block: 12px; border: 1px solid var(--cl-border); border-radius: 8px; overflow: hidden; }
.content :deep(.code-actions) { font-size: 12px; color: var(--cl-text-muted); cursor: pointer; background: var(--cl-panel); padding: 7px 12px; line-height: 18px; }
.content :deep(summary.code-actions) { padding-right: 105px; overflow-wrap: anywhere; }
.content :deep(.copy-code) { border: none; position: absolute; right: 0; top: 0; }
.content :deep(.copy-code:hover) { color: var(--cl-text); text-decoration: underline; }
.content :deep(.code-block pre) { margin: 0; border-radius: 0; }
.content :deep(.katex-display) { overflow-x: auto; padding-block: 0.25em; margin: 0.6em 0; }
.content :deep(.math-source) { white-space: pre-wrap; overflow-wrap: anywhere; }
.content :deep(.mermaid-preview),
.content :deep(.svg-preview) { padding: 14px; overflow: auto; max-height: 70vh; color: var(--cl-text-muted); font-size: 13px; }
.content :deep(.mermaid-preview img),
.content :deep(.svg-preview img) { display: block; margin: auto; max-width: 100%; height: auto; }
.header-actions {
  display: flex;
  align-items: flex-start;
  gap: 4px;
  flex-shrink: 0;
}

.messages {
  flex: 1;
  overflow: auto;
  padding: 24px clamp(20px, 2.6vw, 44px) 24px;
  background: var(--cl-panel-elevated);
}

.message {
  position: relative;
  max-width: var(--cl-content-max-width);
  margin: 0 auto;
  padding: var(--cl-row-padding, 12px) 0;
  border-radius: 0;
  border: none;
  background: transparent;
  overflow-wrap: anywhere;
  outline: none;
}

.message:focus-visible {
  outline: 1px solid var(--cl-accent);
  outline-offset: 2px;
}

.avatar {
  width: 24px;
  height: 24px;
  background: var(--cl-accent-soft);
  color: var(--cl-search-spotlight-bar);
  border-radius: 50%;
  font-size: 15px;
}
.message:not(:hover, :focus-within, .starred) .star-btn { opacity: 0; }

.attachment.located-image {
  outline: 3px solid var(--cl-search-spotlight-bar);
  outline-offset: 2px;
}

.message.highlighted {
  margin-top: 12px;
  margin-bottom: 12px;
  padding: 14px 16px 14px 16px;
  border-bottom-color: transparent;
  border-left: 4px solid var(--cl-search-spotlight-bar);
  background: var(--cl-search-spotlight-bg);
  border-radius: 10px;
  box-shadow: var(--cl-search-spotlight-shadow);
  scroll-margin-top: 8px;
}

.message.highlighted[data-pulse] {
  animation: search-hit-enter 1.2s cubic-bezier(0.22, 1, 0.36, 1);
}

@keyframes search-hit-enter {
  0% {
    background: color-mix(in srgb, var(--cl-search-spotlight-bar) 28%, var(--cl-panel-elevated));
    box-shadow:
      0 0 0 2px var(--cl-search-spotlight-ring),
      0 10px 28px rgba(91, 107, 130, 0.22);
  }
  100% {
    background: var(--cl-search-spotlight-bg);
    box-shadow: var(--cl-search-spotlight-shadow);
  }
}

.message.user {
  margin-top: 4px;
  margin-bottom: 4px;
  padding: calc(var(--cl-row-padding, 12px) + 3px) 18px;
  border-radius: 10px;
  background: var(--cl-message-user-bg);
}

.message.assistant,
.message.system {
  padding: calc(var(--cl-row-padding, 12px) + 2px) 0;
}

.message.user.highlighted {
  margin-top: 12px;
  margin-bottom: 12px;
  background: var(--cl-search-spotlight-bg);
  border: 1px solid var(--cl-search-spotlight-ring);
  border-left: 4px solid var(--cl-search-spotlight-bar);
  border-radius: 10px;
  padding: 12px 14px;
  box-shadow: var(--cl-search-spotlight-shadow);
}

.message.assistant.highlighted,
.message.system.highlighted {
  padding: 14px 16px;
  border-top: 1px solid var(--cl-search-spotlight-ring);
  border-right: 1px solid var(--cl-search-spotlight-ring);
  border-bottom: 1px solid var(--cl-search-spotlight-ring);
}

.message-head {
  display: flex;
  justify-content: space-between;
  gap: 12px;
  margin-bottom: 8px;
  font-size: 11px;
  color: var(--cl-text-faint);
}

.message.user .message-head {
  margin-bottom: 6px;
}

.head-left {
  display: flex;
  align-items: center;
  gap: 9px;
  flex-wrap: wrap;
}

.search-match-badge {
  display: inline-flex;
  align-items: center;
  padding: 1px 7px;
  border-radius: 999px;
  font-size: 10px;
  font-weight: 600;
  letter-spacing: 0.02em;
  color: var(--cl-search-spotlight-bar);
  background: var(--cl-accent-soft);
  border: 1px solid var(--cl-search-spotlight-ring);
}

.role { color: var(--cl-text); font-weight: 600; font-size: 14px; }
.time { font-size: 12px; }

.star-btn {
  min-height: auto;
  padding: 0 4px;
}

.content {
  font-size: var(--cl-reading-size, 14.5px);
  line-height: 1.8;
  color: var(--cl-text);
}

.content :deep(p) {
  margin: 0.45em 0;
}

.content :deep(p:last-child) {
  margin-bottom: 0;
}

.content :deep(h1) {
  font-size: 1.25em;
  line-height: 1.35;
  font-weight: 700;
  margin: 1.1em 0 0.55em;
}

.content :deep(h2) {
  font-size: 1.16em;
  line-height: 1.4;
  font-weight: 700;
  margin: 1em 0 0.5em;
  border-bottom: none;
}

.content :deep(h3) {
  font-size: 1.1em;
  line-height: 1.4;
  font-weight: 600;
  margin: 0.9em 0 0.45em;
}

.content :deep(h4),
.content :deep(h5),
.content :deep(h6) {
  font-size: 1.05em;
  line-height: 1.4;
  font-weight: 600;
  margin: 0.85em 0 0.4em;
}

.content :deep(ul),
.content :deep(ol) {
  margin: 0.45em 0 0.65em;
  padding-left: 1.35em;
}

.content :deep(li) {
  margin: 0.25em 0;
}

.content :deep(hr) {
  margin: 14px 0;
  border: 0;
  border-top: 1px solid var(--cl-border-subtle);
}

.content :deep(blockquote) {
  margin: 0.65em 0;
  padding: 8px 14px;
  background: var(--cl-selected);
  border-radius: 0 6px 6px 0;
  border-left: 3px solid var(--cl-accent);
  color: var(--cl-text-muted);
}

.content :deep(pre) {
  overflow: auto;
  padding: 10px 12px;
  border-radius: 8px;
  margin: 0.65em 0;
  font-size: 13px;
  line-height: 1.55;
  background: var(--cl-code-bg);
  color: var(--cl-code-text);
}

.content :deep(code) {
  font-family: Consolas, "Courier New", monospace;
  font-size: 13px;
}

.content :deep(p code) {
  padding: 2px 6px;
  border-radius: 4px;
  background: rgba(127, 127, 127, 0.15);
}

.content :deep(a) { color: var(--cl-search-spotlight-bar); }
.content :deep(.table-scroll) {
  overflow-x: auto;
  margin: 16px 0;
}
.content :deep(table) {
  width: 100%;
  border-collapse: collapse;
  font-size: .94em;
  line-height: 1.65;
}
.content :deep(th), .content :deep(td) {
  padding: 10px 14px;
  border-bottom: 1px solid var(--cl-border-subtle);
  min-width: 6em;
  overflow-wrap: anywhere;
}
.content :deep(th) {
  background: var(--cl-accent-soft);
  color: var(--cl-search-spotlight-bar);
  text-align: left;
}
.content :deep(tr:hover td) { background: var(--cl-hover); }
.content :deep(img) { max-width: 100%; }

.attachments {
  display: grid;
  grid-template-columns: minmax(0, min(480px, 100%));
  gap: 12px;
  margin-top: 12px;
  align-items: start;
}

.attachments.multiple {
  grid-template-columns: repeat(auto-fit, minmax(min(100%, max(165px, (100% - 24px) / 3)), 1fr));
}
.multiple img { width: 100%; }

.attachment {
  min-width: 0;
  overflow-wrap: anywhere;
  margin: 0;
}

.attachment img {
  display: block;
  height: auto;
  max-width: 100%;
  border-radius: 8px;
  border: 1px solid var(--cl-border);
}

.thumb {
  cursor: zoom-in;
}

.image-missing {
  font-size: 12px;
  color: var(--cl-text-muted);
  padding: 8px 12px;
  border: 1px dashed var(--cl-border);
  border-radius: 8px;
}
</style>

<style>
::highlight(chat-match) { background: #ffe399; color: #352701; }
::highlight(chat-current) { background: #f29541; color: #261600; }
</style>
