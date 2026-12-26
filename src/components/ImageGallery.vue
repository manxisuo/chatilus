<script setup lang="ts">
import { computed, nextTick, onMounted, reactive, ref, watch } from "vue";
import { useI18n } from "vue-i18n";
import { ElMessage } from "element-plus";
import { convertFileSrc } from "@tauri-apps/api/core";
import { readImageDataUrl, listImages, countImages, type ImageKindFilter } from "../api";
import ImageLightbox from "./ImageLightbox.vue";
import GalleryThumb from "./GalleryThumb.vue";
import SourcePicker from "./SourcePicker.vue";
import InspectorSection from "./InspectorSection.vue";
import type { ImageGalleryItem, SourceCount } from "../types";
import {
  KNOWN_DATA_SOURCES,
  conversationSourceFromId,
  sourceLabel as conversationSourceLabel,
  sourceAccentColor,
} from "../utils/dataSource";
import { galleryItemCacheKey } from "../utils/attachment";
import { type AppLocale, formatDateTime, formatMonthKey } from "../utils/locale";
import { promptAndSaveImage } from "../utils/saveImage";

const props = defineProps<{
  totalCount: number | null;
  generatedCount: number | null;
  uploadCount: number | null;
  filterSource: string | null;
  filterMonth: string | null;
  filterConversationId: string | null;
  imageCountsBySource: SourceCount[];
}>();

const emit = defineEmits<{
  clearScope: [];
  openConversation: [conversationId: string, messageId: string, path: string];
  "update:filterSource": [source: string | null];
}>();

const { t, locale } = useI18n();

const PAGE_SIZE = 60;
const LOAD_MORE_THRESHOLD = 160;
const AT_BOTTOM_THRESHOLD = 4;
const WHEEL_BOTTOM_COOLDOWN_MS = 400;
const images = ref<ImageGalleryItem[]>([]);
const scopedTotal = ref<number | null>(null);
const loading = ref(false);
const requestFailed = ref(false);
const thumbSize = ref(Number(localStorage.getItem("chatilus-thumbnail")) || 160);
if (![120, 160, 200, 240].includes(thumbSize.value)) thumbSize.value = 160;
watch(thumbSize, size => localStorage.setItem("chatilus-thumbnail", String(size)));
const loadingMore = ref(false);
const hasMore = ref(true);
const imageKind = ref<ImageKindFilter>("all");
const lightboxVisible = ref(false);
const lightboxIndex = ref(0);
const selectedIndex = ref<number | null>(null);
const imageSrcCache = reactive<Record<string, string>>({});
const IMAGE_LOAD_FAILED = "__load_failed__";
const IMAGE_FALLBACK_CONCURRENCY = 4;
const scrollContainerRef = ref<HTMLElement | null>(null);
const nextOffset = ref(0);
let prefetchUntilScrollable = false;
let prefetchPages = 0;
let wasNearBottom = false;
let wheelBottomCooldownUntil = 0;

type ScrollAnchor = {
  scrollTop: number;
};

function maxScrollTop(el: HTMLElement): number {
  return Math.max(0, el.scrollHeight - el.clientHeight);
}

function distanceFromBottom(el: HTMLElement): number {
  return maxScrollTop(el) - el.scrollTop;
}

function isNearBottom(el: HTMLElement): boolean {
  const maxScroll = maxScrollTop(el);
  if (maxScroll <= 0) return false;
  return distanceFromBottom(el) <= LOAD_MORE_THRESHOLD;
}

function isAtBottom(el: HTMLElement): boolean {
  const maxScroll = maxScrollTop(el);
  if (maxScroll <= 0) return false;
  return distanceFromBottom(el) <= AT_BOTTOM_THRESHOLD;
}

function canLoadMore(): boolean {
  return hasMore.value && !loading.value && !loadingMore.value;
}

function tryLoadMore() {
  if (!canLoadMore()) return;
  void loadImages(false);
}

function needsFillViewport(el: HTMLElement): boolean {
  return maxScrollTop(el) <= 0;
}

function restoreScrollAfterAppend(anchor: ScrollAnchor | null) {
  if (!anchor) return;
  const el = scrollContainerRef.value;
  if (!el) return;
  // 新图片追加在列表下方，保持 scrollTop 不变即可维持视口内容。
  el.scrollTop = anchor.scrollTop;
}

function scheduleScrollRestore(anchor: ScrollAnchor | null) {
  requestAnimationFrame(() => {
    restoreScrollAfterAppend(anchor);
    // 缩略图懒加载后高度可能变化，再校正一次。
    requestAnimationFrame(() => {
      restoreScrollAfterAppend(anchor);
    });
  });
}

const selectedImage = computed(() =>
  selectedIndex.value != null ? images.value[selectedIndex.value] ?? null : null,
);

const visibleTotal = computed(() => {
  if (props.filterMonth || props.filterConversationId) {
    return scopedTotal.value;
  }
  if (props.filterSource) {
    const entry = props.imageCountsBySource.find(
      (item) => item.source === props.filterSource,
    );
    return entry?.count ?? null;
  }
  if (imageKind.value === "all") {
    return props.totalCount;
  }
  if (imageKind.value === "upload") {
    return props.uploadCount;
  }
  if (props.generatedCount != null) {
    const unknown = Math.max(
      0,
      (props.totalCount ?? 0) - props.generatedCount - (props.uploadCount ?? 0),
    );
    return props.generatedCount + unknown;
  }
  return props.totalCount;
});

const sourceNavItems = computed(() => {
  const counts = new Map(
    props.imageCountsBySource.map((item) => [item.source, item.count]),
  );
  const items: Array<{ id: string | null; label: string; count: number }> = [
    {
      id: null,
      label: t("filter.allImages"),
      count: props.totalCount ?? 0,
    },
  ];

  const seen = new Set<string>();
  for (const source of KNOWN_DATA_SOURCES) {
    seen.add(source);
    items.push({
      id: source,
      label: conversationSourceLabel(source),
      count: counts.get(source) ?? 0,
    });
  }

  for (const entry of props.imageCountsBySource) {
    if (seen.has(entry.source)) {
      continue;
    }
    items.push({
      id: entry.source,
      label: conversationSourceLabel(entry.source),
      count: entry.count,
    });
  }

  return items;
});

const visibleSourceNavItems = computed(() =>
  sourceNavItems.value.filter(
    (item) => item.id === null || item.count > 0 || item.id === props.filterSource,
  ),
);

const imageKindOptions = computed(() => [
  { value: "all" as const, label: t("gallery.imageKind.all") },
  { value: "generated" as const, label: t("gallery.imageKind.generated") },
  { value: "upload" as const, label: t("gallery.imageKind.upload") },
]);

function resetFilters() {
  imageKind.value = "all";
  emit("update:filterSource", null);
  emit("clearScope");
}

const emptyDescription = computed(() => {
  if (props.filterSource) {
    return t("gallery.emptyFromSource", {
      source: conversationSourceLabel(props.filterSource),
    });
  }
  if (imageKind.value === "upload") {
    return t("gallery.emptyUploadOnly");
  }
  if (imageKind.value === "generated") {
    return t("gallery.emptyGeneratedOnly");
  }
  return t("gallery.emptyNoData");
});

const statsText = computed(() => {
  const generated = props.generatedCount;
  const upload = props.uploadCount;
  if (generated == null || upload == null) return "";
  const unknown = Math.max(0, (props.totalCount ?? 0) - generated - upload);
  if (unknown > 0) {
    return t("gallery.stats.breakdown", { generated, upload, other: unknown });
  }
  return t("gallery.stats.pair", { generated, upload });
});

const footerText = computed(() => {
  if (loadingMore.value) return t("gallery.listFooter.loading");
  if (hasMore.value) {
    const total = visibleTotal.value;
    if (total != null) {
      return t("gallery.listFooter.loadMoreWithTotal", {
        loaded: images.value.length,
        total,
      });
    }
    return t("gallery.listFooter.loadMore", { loaded: images.value.length });
  }
  const total = images.value.length;
  return t("gallery.listFooter.total", { total });
});

function imageTypeLabel(source: ImageGalleryItem["source"]) {
  if (source === "generated") return t("gallery.source.generated");
  if (source === "upload") return t("gallery.source.upload");
  return t("gallery.source.other");
}

function selectImage(index: number) {
  selectedIndex.value = index;
}

function formatTime(timestamp: number | null) {
  if (!timestamp) return "";
  return formatDateTime(timestamp, locale.value as AppLocale);
}

function timeGroupKey(timestamp: number | null): string {
  if (!timestamp) return "unknown";

  const date = new Date(timestamp * 1000);
  const now = new Date();
  const startOfToday = new Date(now.getFullYear(), now.getMonth(), now.getDate());
  const startOfYesterday = new Date(startOfToday);
  startOfYesterday.setDate(startOfYesterday.getDate() - 1);
  const itemDay = new Date(date.getFullYear(), date.getMonth(), date.getDate());

  if (itemDay.getTime() === startOfToday.getTime()) return "today";
  if (itemDay.getTime() === startOfYesterday.getTime()) return "yesterday";

  const dayOfWeek = now.getDay();
  const mondayOffset = dayOfWeek === 0 ? 6 : dayOfWeek - 1;
  const startOfWeek = new Date(startOfToday);
  startOfWeek.setDate(startOfWeek.getDate() - mondayOffset);

  if (itemDay >= startOfWeek && itemDay < startOfYesterday) return "this-week";

  const month = String(date.getMonth() + 1).padStart(2, "0");
  return `month:${date.getFullYear()}-${month}`;
}

function timeGroupLabel(key: string): string {
  switch (key) {
    case "today":
      return t("gallery.timeGroup.today");
    case "yesterday":
      return t("gallery.timeGroup.yesterday");
    case "this-week":
      return t("gallery.timeGroup.thisWeek");
    case "unknown":
      return t("gallery.timeGroup.unknown");
    default:
      if (key.startsWith("month:")) {
        return formatMonthKey(key.slice(6), locale.value as AppLocale);
      }
      return key;
  }
}

function timeGroupSort(key: string): number {
  switch (key) {
    case "today":
      return 0;
    case "yesterday":
      return 1;
    case "this-week":
      return 2;
    case "unknown":
      return 9999;
    default:
      if (key.startsWith("month:")) {
        // After this-week; larger YYYYMM → smaller rank so newer months appear first.
        return 1_000_000 - Number(key.slice(6).replace("-", ""));
      }
      return 5000;
  }
}

const imageGroups = computed(() => {
  const grouped = new Map<
    string,
    Array<{ item: ImageGalleryItem; index: number }>
  >();

  images.value.forEach((item, index) => {
    const key = timeGroupKey(item.create_time);
    const bucket = grouped.get(key) ?? [];
    bucket.push({ item, index });
    grouped.set(key, bucket);
  });

  return [...grouped.entries()]
    .sort(([a], [b]) => timeGroupSort(a) - timeGroupSort(b))
    .map(([key, items]) => ({
      key,
      label: timeGroupLabel(key),
      items,
    }));
});

const displayOrderedItems = computed(() =>
  imageGroups.value.flatMap((group) => group.items),
);

function arrayIndexToDisplayIndex(arrayIndex: number): number {
  const displayIndex = displayOrderedItems.value.findIndex(
    (entry) => entry.index === arrayIndex,
  );
  return displayIndex >= 0 ? displayIndex : arrayIndex;
}

const lightboxImages = computed(() =>
  displayOrderedItems.value.map(({ item }) => ({
    path: item.path,
    fileKey: item.file_key,
    origin: { conversationId: item.conversation_id, messageId: item.message_id },
  })),
);

const lightboxCaptions = computed(() =>
  displayOrderedItems.value.map(({ item }) => {
    const source =
      item.source === "generated"
        ? t("gallery.source.generated")
        : item.source === "upload"
          ? t("gallery.source.upload")
          : t("gallery.source.image");
    const prompt = item.prompt?.trim();
    if (prompt) {
      return `${source} · ${item.conversation_title}\n${prompt}`;
    }
    return `${source} · ${item.conversation_title}`;
  }),
);

let imageFallbackActive = 0;
const imageFallbackQueue: Array<() => void> = [];
const imageFallbackPending = new Set<string>();

function clearImageSrcCache() {
  for (const key of Object.keys(imageSrcCache)) {
    delete imageSrcCache[key];
  }
  imageFallbackPending.clear();
}

function enqueueImageFallback(task: () => Promise<void>) {
  const run = () => {
    imageFallbackActive += 1;
    void task().finally(() => {
      imageFallbackActive -= 1;
      const next = imageFallbackQueue.shift();
      if (next) next();
    });
  };

  if (imageFallbackActive < IMAGE_FALLBACK_CONCURRENCY) {
    run();
  } else {
    imageFallbackQueue.push(run);
  }
}

function imageLoadFailed(path: string): boolean {
  return !path || imageSrcCache[path] === IMAGE_LOAD_FAILED;
}

function imageSrc(path: string) {
  if (!path) return "";
  const cached = imageSrcCache[path];
  if (cached === IMAGE_LOAD_FAILED) return "";
  if (cached) {
    return cached;
  }
  const src = convertFileSrc(path);
  imageSrcCache[path] = src;
  return src;
}

function onImageError(path: string) {
  if (!path) return;
  const cached = imageSrcCache[path];
  if (typeof cached === "string" && cached.startsWith("data:")) {
    imageSrcCache[path] = IMAGE_LOAD_FAILED;
    return;
  }
  if (cached === IMAGE_LOAD_FAILED || imageFallbackPending.has(path)) return;

  imageFallbackPending.add(path);
  enqueueImageFallback(async () => {
    try {
      imageSrcCache[path] = await readImageDataUrl(path);
    } catch {
      imageSrcCache[path] = IMAGE_LOAD_FAILED;
    } finally {
      imageFallbackPending.delete(path);
    }
  });
}

let imageRequest = 0;

async function refreshScopedTotal(request: number) {
  if (!props.filterMonth && !props.filterConversationId) {
    scopedTotal.value = null;
    return;
  }
  const total = await countImages(
    imageKind.value,
    props.filterSource,
    props.filterMonth,
    props.filterConversationId,
  );
  if (request === imageRequest) scopedTotal.value = total;
}

async function maybePrefetchUntilScrollable() {
  if (!prefetchUntilScrollable || !hasMore.value || loading.value || loadingMore.value) {
    return;
  }

  await nextTick();
  const el = scrollContainerRef.value;
  if (!el || !needsFillViewport(el)) {
    prefetchUntilScrollable = false;
    return;
  }

  if (prefetchPages >= 3) {
    prefetchUntilScrollable = false;
    return;
  }

  prefetchPages += 1;
  await loadImages(false);
  void maybePrefetchUntilScrollable();
}

async function loadImages(reset = true) {
  if (reset) {
    selectedIndex.value = null;
    loadingMore.value = false;
    loading.value = true;
    hasMore.value = true;
    clearImageSrcCache();
    nextOffset.value = 0;
    wasNearBottom = false;
    wheelBottomCooldownUntil = 0;
    prefetchUntilScrollable = true;
    prefetchPages = 0;
  } else {
    if (loading.value || loadingMore.value || !hasMore.value) return;
    loadingMore.value = true;
  }

  requestFailed.value = false;
  const request = ++imageRequest;
  const scrollAnchor: ScrollAnchor | null =
    !reset && scrollContainerRef.value
      ? { scrollTop: scrollContainerRef.value.scrollTop }
      : null;

  try {
    if (reset) {
      await refreshScopedTotal(request);
      if (request !== imageRequest) return;
    }
    const offset = nextOffset.value;
    const batch = await listImages(
      PAGE_SIZE,
      offset,
      imageKind.value,
      props.filterSource,
      props.filterMonth,
      props.filterConversationId,
    );
    if (request !== imageRequest) return;
    nextOffset.value = offset + batch.length;

    if (reset) {
      images.value = batch;
    } else {
      const existing = new Set(images.value.map((item) => galleryItemCacheKey(item)));
      images.value = [
        ...images.value,
        ...batch.filter((item) => !existing.has(galleryItemCacheKey(item))),
      ];
    }

    if (scopedTotal.value != null) {
      hasMore.value = nextOffset.value < scopedTotal.value;
    } else {
      const listTotal = visibleTotal.value;
      hasMore.value =
        listTotal != null
          ? nextOffset.value < listTotal
          : batch.length === PAGE_SIZE;
    }
  } catch (error) {
    if (request === imageRequest) {
      requestFailed.value = true;
      if (reset) images.value = [];
      hasMore.value = false;
      ElMessage.error(String(error));
    }
  } finally {
    if (request === imageRequest) {
      loading.value = false;
      loadingMore.value = false;
    }
  }
  await nextTick();
  if (request !== imageRequest) return;
  if (reset) void maybePrefetchUntilScrollable();
  else scheduleScrollRestore(scrollAnchor);
}

function onScroll() {
  prefetchUntilScrollable = false;

  const el = scrollContainerRef.value;
  if (!el) return;

  const nearBottom = isNearBottom(el);
  if (nearBottom && !wasNearBottom) {
    tryLoadMore();
  }
  wasNearBottom = nearBottom;
}

function onWheel(event: WheelEvent) {
  if (event.deltaY <= 0) return;

  const el = scrollContainerRef.value;
  if (!el || !isAtBottom(el) || !wasNearBottom) return;
  if (!canLoadMore()) return;
  if (Date.now() < wheelBottomCooldownUntil) return;

  wheelBottomCooldownUntil = Date.now() + WHEEL_BOTTOM_COOLDOWN_MS;
  tryLoadMore();
}

async function onLightboxLoadMore() {
  if (!lightboxVisible.value || !canLoadMore()) return;

  const prevLength = displayOrderedItems.value.length;
  await loadImages(false);
  await nextTick();

  if (!lightboxVisible.value) return;
  if (displayOrderedItems.value.length > prevLength) {
    lightboxIndex.value = prevLength;
  }
}

const savingImage = ref(false);

async function saveSelectedImage() {
  if (!selectedImage.value || savingImage.value) return;
  savingImage.value = true;
  try {
    const saved = await promptAndSaveImage(selectedImage.value.path, {
      fileKey: selectedImage.value.file_key,
      dialogTitle: t("gallery.saveDialogTitle"),
    });
    if (saved) {
      ElMessage.success(t("gallery.saveSuccess"));
    }
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    savingImage.value = false;
  }
}

function openLightbox(arrayIndex: number) {
  selectedIndex.value = arrayIndex;
  lightboxIndex.value = arrayIndexToDisplayIndex(arrayIndex);
  lightboxVisible.value = true;
}

function openConversation(conversationId: string, messageId: string, path: string) {
  emit("openConversation", conversationId, messageId, path);
}

watch(
  () => [imageKind.value, props.filterSource, props.filterMonth, props.filterConversationId] as const,
  () => void loadImages(true),
);

onMounted(() => {
  loadImages(true);
});
</script>

<template>
  <div class="image-gallery" :style="{ '--cl-thumb-height': thumbSize + 'px' }">
    <aside v-if="!filterConversationId" class="gallery-sidebar">
      <SourcePicker
        :items="visibleSourceNavItems"
        :active-id="filterSource"
        @select="emit('update:filterSource', $event)"
      />
      <div class="image-kind-filters">
        <button
          v-for="option in imageKindOptions"
          :key="option.value"
          type="button"
          class="kind-chip"
          :class="{ active: imageKind === option.value }"
          @click="imageKind = option.value"
        >
          {{ option.label }}
        </button>
      </div>
      <label class="thumb-size">{{ t("display.thumbs") }}
        <input v-model.number="thumbSize" type="range" min="120" max="240" step="40" />
      </label>
      <p v-if="statsText && !filterSource" class="sidebar-stats">{{ statsText }}</p>
    </aside>

    <div class="gallery-main">
      <header
        v-if="filterConversationId || filterMonth"
        class="gallery-context-bar"
      >
        <template v-if="filterConversationId">{{ t("gallery.conversationImages") }}</template>
        <template v-else-if="filterMonth">{{ t("gallery.monthImages", { month: filterMonth }) }}</template>
        <el-button link @click="emit('clearScope')">{{ t("reader.allPictures") }}</el-button>
      </header>

      <div v-if="requestFailed" role="alert" class="retry">
        {{ t("display.failure") }}
        <el-button link type="primary" @click="hasMore = true; loadImages(!images.length)">{{ t("display.retry") }}</el-button>
      </div>
      <el-skeleton v-if="loading" animated :rows="8" class="loading" />

      <el-empty
        v-else-if="!requestFailed && images.length === 0"
        class="gallery-empty"
        :description="emptyDescription"
      >
        <el-button v-if="filterSource || filterMonth || filterConversationId || imageKind !== 'all'"
          @click="resetFilters">{{ t("reader.allPictures") }}</el-button>
      </el-empty>

      <div
        v-else
        ref="scrollContainerRef"
        class="grid-scroll"
        @scroll.passive="onScroll"
        @wheel.passive="onWheel"
      >
        <section
          v-for="group in imageGroups"
          :key="group.key"
          class="time-group"
        >
          <h3 class="group-title">{{ group.label }}</h3>
          <div class="grid">
            <article
              v-for="{ item, index } in group.items"
              :key="galleryItemCacheKey(item)"
              class="card"
              :class="{ selected: selectedIndex === index, 'card-upload': item.source === 'upload' }"
              @click="selectImage(index)"
            >
              <button
                class="thumb-btn"
                type="button"
                @click.stop="openLightbox(index)"
              >
                <GalleryThumb
                  :path="item.path"
                  :alt="item.file_key"
                  :scroll-root="scrollContainerRef"
                  :load-failed="imageLoadFailed"
                  :resolve-src="imageSrc"
                  :on-image-error="onImageError"
                  :missing-label="t('gallery.loadFailed')"
                />
              </button>
              <div class="card-meta">
                <div class="card-title">{{ item.conversation_title }}</div>
                <div class="card-sub">
                  <span
                    class="source-dot"
                    :style="{ background: sourceAccentColor(conversationSourceFromId(item.conversation_id)) }"
                  />
                  {{ conversationSourceLabel(conversationSourceFromId(item.conversation_id)) }}
                  · {{ formatTime(item.create_time) }}
                </div>
              </div>
            </article>
          </div>
        </section>
        <div class="footer">{{ footerText }}</div>
      </div>
    </div>

    <aside class="gallery-inspector">
      <template v-if="selectedImage">
        <h3 class="inspector-title">{{ t("gallery.inspector.title") }}</h3>
        <div class="inspector-preview">
          <img
            v-if="!imageLoadFailed(selectedImage.path)"
            :src="imageSrc(selectedImage.path)"
            :alt="selectedImage.file_key"
            decoding="async"
            @error="onImageError(selectedImage.path)"
          />
        </div>
        <InspectorSection :title="t('gallery.inspector.sectionBasic')">
          <dl class="cl-inspector-props">
            <div class="cl-inspector-row">
              <dt>{{ t("gallery.inspector.conversation") }}</dt>
              <dd>{{ selectedImage.conversation_title }}</dd>
            </div>
            <div class="cl-inspector-row">
              <dt>{{ t("gallery.inspector.source") }}</dt>
              <dd class="source-value">
                <span
                  class="source-dot"
                  :style="{ background: sourceAccentColor(conversationSourceFromId(selectedImage.conversation_id)) }"
                />
                {{ conversationSourceLabel(conversationSourceFromId(selectedImage.conversation_id)) }}
              </dd>
            </div>
            <div class="cl-inspector-row">
              <dt>{{ t("gallery.inspector.type") }}</dt>
              <dd>{{ imageTypeLabel(selectedImage.source) }}</dd>
            </div>
            <div class="cl-inspector-row">
              <dt>{{ t("gallery.inspector.time") }}</dt>
              <dd>{{ formatTime(selectedImage.create_time) }}</dd>
            </div>
          </dl>
        </InspectorSection>
        <InspectorSection :title="t('gallery.inspector.sectionActions')">
          <div class="cl-inspector-actions">
            <button type="button" class="cl-inspector-action" @click="openLightbox(selectedIndex!)">
              {{ t("gallery.viewFullSize") }}
            </button>
            <button
              type="button"
              class="cl-inspector-action"
              :disabled="savingImage"
              @click="saveSelectedImage"
            >
              {{ savingImage ? t("gallery.saving") : t("gallery.saveToDisk") }}
            </button>
            <button
              type="button"
              class="cl-inspector-action"
              @click="openConversation(selectedImage.conversation_id, selectedImage.message_id, selectedImage.path)"
            >
              {{ t("gallery.openConversation") }}
            </button>
          </div>
        </InspectorSection>
      </template>
      <p v-else class="inspector-empty">{{ t("gallery.inspector.empty") }}</p>
    </aside>

    <ImageLightbox
      v-model:visible="lightboxVisible"
      :images="lightboxImages"
      :initial-index="lightboxIndex"
      :resolve-src="imageSrc"
      :on-image-error="onImageError"
      :captions="lightboxCaptions"
      :can-load-more="hasMore"
      :loading-more="loadingMore"
      @open-conversation="openConversation"
      @load-more="onLightboxLoadMore"
    />
  </div>
</template>

<style scoped>
.thumb-size, .retry { display: flex; align-items: center; gap: 10px; padding: 12px; font-size: 12px; color: var(--cl-text-muted); }
.thumb-size input { accent-color: var(--cl-accent); min-width: 0; flex: 1; }
.image-gallery {
  height: 100%;
  display: flex;
  min-height: 0;
  background: var(--cl-panel);
}

.gallery-sidebar {
  width: var(--cl-sidebar-width);
  flex-shrink: 0;
  border-right: 1px solid var(--cl-border-subtle);
  display: flex;
  flex-direction: column;
  gap: 8px;
  padding: 8px 8px 12px;
  background: var(--cl-panel);
  min-height: 0;
}

.image-kind-filters {
  display: flex;
  flex-direction: column;
  gap: 4px;
  padding: 0 8px;
}

.kind-chip {
  border: 1px solid var(--cl-border-subtle);
  background: transparent;
  color: var(--cl-text-muted);
  border-radius: 6px;
  padding: 6px 10px;
  font-size: 12px;
  text-align: left;
  cursor: pointer;
}

.kind-chip:hover {
  color: var(--cl-text);
  background: var(--cl-hover);
}

.kind-chip.active {
  color: var(--cl-text);
  background: var(--cl-nav-item-active-bg);
  border-color: var(--cl-search-spotlight-ring);
  font-weight: 500;
}

.sidebar-stats {
  margin: 0;
  padding: 0 12px;
  font-size: 11px;
  color: var(--cl-text-faint);
  line-height: 1.4;
}

.gallery-main {
  flex: 1;
  min-width: 0;
  min-height: 0;
  display: flex;
  flex-direction: column;
  overflow: hidden;
  background: var(--cl-panel-elevated);
}

.gallery-context-bar {
  padding: 10px 20px;
  font-size: 12px;
  color: var(--cl-text-muted);
  border-bottom: 1px solid var(--cl-border-subtle);
}

.gallery-inspector {
  width: var(--cl-insight-width);
  flex-shrink: 0;
  border-left: 1px solid var(--cl-border-subtle);
  padding: 16px;
  overflow: auto;
  background: var(--cl-panel);
}

.inspector-title {
  margin: 0 0 12px;
  font-size: 12px;
  font-weight: 600;
  text-transform: uppercase;
  letter-spacing: 0.04em;
  color: var(--cl-text-faint);
}

.inspector-preview {
  margin-bottom: 12px;
  border-radius: 6px;
  overflow: hidden;
  border: 1px solid var(--cl-border-subtle);
  background: var(--cl-bg);
}

.inspector-preview img {
  display: block;
  width: 100%;
  height: auto;
}

.source-value {
  display: inline-flex;
  align-items: center;
  gap: 6px;
}

.inspector-empty {
  margin: 0;
  font-size: 12px;
  color: var(--cl-text-faint);
  line-height: 1.5;
}

.loading,
.gallery-empty {
  padding: 24px;
  flex: 1;
}

.grid-scroll {
  flex: 1;
  min-height: 0;
  overflow-y: auto;
  overflow-x: hidden;
}

.time-group {
  padding-top: 4px;
}

.group-title {
  margin: 0;
  padding: 10px 20px 6px;
  font-size: 12px;
  font-weight: 600;
  color: var(--cl-text-faint);
  position: sticky;
  top: 0;
  z-index: 1;
  background: var(--cl-panel-elevated);
}

.grid {
  display: grid;
  grid-template-columns: repeat(auto-fill, minmax(min(100%, var(--cl-thumb-height)), 1fr));
  gap: 12px;
  padding: 4px 20px 16px;
}

.card {
  min-width: 0;
  display: flex;
  flex-direction: column;
  gap: 6px;
  cursor: pointer;
  border-radius: 6px;
  padding: 4px;
  transition: background 0.12s ease;
}

.card:hover {
  background: var(--cl-hover);
}

.card.selected {
  background: var(--cl-selected-strong);
}

.thumb-btn {
  position: relative;
  border: none;
  padding: 0;
  background: var(--cl-bg);
  cursor: zoom-in;
  border-radius: 6px;
  overflow: hidden;
  height: var(--cl-thumb-height);
  width: 100%;
  border: 1px solid var(--cl-border-subtle);
  flex-shrink: 0;
  display: block;
}

.card-meta {
  display: flex;
  flex-direction: column;
  gap: 2px;
  min-width: 0;
  min-height: 34px;
}

.card-title {
  font-size: 12px;
  font-weight: 500;
  color: var(--cl-text);
  line-height: 1.35;
  overflow: hidden;
  text-overflow: ellipsis;
  white-space: nowrap;
}

.card-sub {
  display: flex;
  align-items: center;
  gap: 4px;
  font-size: 11px;
  color: var(--cl-text-faint);
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.source-dot {
  width: 6px;
  height: 6px;
  border-radius: 50%;
  flex-shrink: 0;
}

.footer {
  padding: 12px 20px 20px;
  text-align: center;
  font-size: 12px;
  color: var(--cl-text-faint);
}
</style>
