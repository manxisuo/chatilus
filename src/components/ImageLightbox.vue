<script setup lang="ts">
import { computed, onMounted, onUnmounted, ref, watch, withDefaults } from "vue";
import { useI18n } from "vue-i18n";
import { ElMessage } from "element-plus";
import { promptAndSaveImage } from "../utils/saveImage";

export interface GalleryImage {
  path: string;
  fileKey: string;
  origin?: { conversationId: string; messageId: string };
}

const props = withDefaults(
  defineProps<{
    visible: boolean;
    images: GalleryImage[];
    initialIndex: number;
    resolveSrc: (path: string) => string;
    onImageError?: (path: string) => void;
    captions?: string[];
    canLoadMore?: boolean;
    loadingMore?: boolean;
  }>(),
  {
    canLoadMore: false,
    loadingMore: false,
  },
);

const emit = defineEmits<{
  "update:visible": [value: boolean];
  openConversation: [conversationId: string, messageId: string, path: string];
  loadMore: [];
}>();

const { t } = useI18n();

const currentIndex = ref(0);
const saving = ref(false);

const currentImage = computed(() => props.images[currentIndex.value] ?? null);

const captionText = computed(() => {
  if (!props.captions?.length) return "";
  return props.captions[currentIndex.value] ?? "";
});

const counterText = computed(() => {
  if (props.images.length === 0) return "";
  return `${currentIndex.value + 1} / ${props.images.length}`;
});

function openConversation() {
  const image = currentImage.value;
  if (!image?.origin) return;
  emit("openConversation", image.origin.conversationId, image.origin.messageId, image.path);
  close();
}

async function downloadCurrent() {
  if (!currentImage.value || saving.value) return;
  saving.value = true;
  try {
    const saved = await promptAndSaveImage(currentImage.value.path, {
      fileKey: currentImage.value.fileKey,
      dialogTitle: t("gallery.saveDialogTitle"),
    });
    if (saved) {
      ElMessage.success(t("gallery.saveSuccess"));
    }
  } catch (error) {
    ElMessage.error(String(error));
  } finally {
    saving.value = false;
  }
}

const canGoPrev = computed(() => currentIndex.value > 0);

const atLastImage = computed(
  () => props.images.length > 0 && currentIndex.value >= props.images.length - 1,
);

const canActivateNext = computed(
  () => currentIndex.value < props.images.length - 1 || props.canLoadMore,
);

const nextDisabled = computed(
  () => !canActivateNext.value || (props.loadingMore && atLastImage.value),
);

const nextAriaLabel = computed(() => {
  if (atLastImage.value && props.canLoadMore) {
    return props.loadingMore
      ? t("gallery.listFooter.loading")
      : t("gallery.lightboxLoadMore");
  }
  return t("common.next");
});

watch(
  () => props.visible,
  (open) => {
    if (!open) return;
    currentIndex.value = Math.min(
      Math.max(props.initialIndex, 0),
      Math.max(props.images.length - 1, 0),
    );
  },
);

watch(
  () => props.initialIndex,
  (index) => {
    if (props.visible) {
      currentIndex.value = index;
    }
  },
);

function close() {
  emit("update:visible", false);
}

function goPrev() {
  if (canGoPrev.value) {
    currentIndex.value -= 1;
  }
}

function goNext() {
  if (currentIndex.value < props.images.length - 1) {
    currentIndex.value += 1;
    return;
  }
  if (props.canLoadMore && !props.loadingMore) {
    emit("loadMore");
  }
}

const zoom = ref(1);
const preview = ref<HTMLImageElement>();
const dimensions = ref("");
const failed = ref(false);
const x = ref(0);
const y = ref(0);
let drag: { x: number; y: number } | null = null;

function pan(left: number, top: number) {
  const image = preview.value;
  if (!image?.parentElement) return;
  const dx = Math.max(0, (image.offsetWidth * zoom.value - image.parentElement.clientWidth) / 2);
  const dy = Math.max(0, (image.offsetHeight * zoom.value - image.parentElement.clientHeight) / 2);
  x.value = Math.max(-dx, Math.min(dx, left));
  y.value = Math.max(-dy, Math.min(dy, top));
}

function setZoom(value: number, event?: MouseEvent) {
  if (failed.value) return;
  const next = Math.min(8, Math.max(1, value));
  const ratio = next / zoom.value;
  const rect = preview.value?.parentElement?.getBoundingClientRect();
  const cx = event && rect ? event.clientX - rect.left - rect.width / 2 : 0;
  const cy = event && rect ? event.clientY - rect.top - rect.height / 2 : 0;
  zoom.value = next;
  pan(cx + (x.value - cx) * ratio, cy + (y.value - cy) * ratio);
}

function startDrag(event: PointerEvent) {
  if (zoom.value <= 1 || event.button !== 0) return;
  (event.currentTarget as HTMLElement).setPointerCapture(event.pointerId);
  drag = { x: event.clientX - x.value, y: event.clientY - y.value };
}

function loaded(event: Event) {
  const image = event.target as HTMLImageElement;
  dimensions.value = image.naturalWidth + " × " + image.naturalHeight;
  failed.value = false;
}

watch([() => props.visible, () => currentImage.value?.path], () => {
  zoom.value = 1;
  x.value = y.value = 0;
  failed.value = false;
  dimensions.value = "";
  drag = null;
});

function onKeydown(event: KeyboardEvent) {
  if (!props.visible) return;

  if (["+", "=", "-", "0"].includes(event.key)) {
    event.preventDefault();
    setZoom(event.key === "0" ? 1 : zoom.value * (event.key === "-" ? 0.8 : 1.25));
  } else if (event.key === "Escape") {
    close();
  } else if (event.key === "ArrowLeft") {
    goPrev();
  } else if (event.key === "ArrowRight") {
    goNext();
  } else if ((event.key === "s" || event.key === "S") && (event.ctrlKey || event.metaKey)) {
    event.preventDefault();
    void downloadCurrent();
  }
}

onMounted(() => {
  window.addEventListener("keydown", onKeydown);
});

onUnmounted(() => {
  window.removeEventListener("keydown", onKeydown);
});
</script>

<template>
  <Teleport to="body">
    <div
      v-if="visible && currentImage"
      class="lightbox"
      @click.self="close"
    >
      <button class="close-btn" type="button" :aria-label="t('common.close')" @click="close">
        ✕
      </button>

      <button
        class="nav-btn prev"
        type="button"
        :aria-label="t('common.previous')"
        :disabled="!canGoPrev"
        @click.stop="goPrev"
      >
        ‹
      </button>

      <div class="stage" @click.stop>
        <div class="canvas" @wheel.prevent="setZoom(zoom * ($event.deltaY < 0 ? 1.25 : 0.8), $event)"
          @dblclick="setZoom(zoom === 1 ? 2 : 1, $event)"
          @pointerdown="startDrag" @lostpointercapture="drag = null"
          @pointermove="drag && pan($event.clientX - drag.x, $event.clientY - drag.y)">
          <img ref="preview" :key="currentImage.path" :src="resolveSrc(currentImage.path)"
            :alt="currentImage.fileKey" class="preview" draggable="false"
            :style="{ transform: 'translate(' + x + 'px,' + y + 'px) scale(' + zoom + ')', opacity: dimensions ? 1 : 0 }"
            @load="loaded" @error="failed = true; onImageError?.(currentImage.path)" />
          <span v-if="!dimensions" role="status">{{ failed ? t("display.missing") : t("gallery.listFooter.loading") }}</span>
        </div>
        <div v-if="dimensions" class="zoom-controls">
          <span>{{ dimensions }}</span>
          <button :aria-label="t('display.zoomOut')" :disabled="zoom <= 1" @click="setZoom(zoom / 1.25)">−</button>
          <button :title="t('display.fit')" @click="setZoom(1)">{{ Math.round(zoom * 100) }}%</button>
          <button :aria-label="t('display.zoomIn')" :disabled="zoom >= 8" @click="setZoom(zoom * 1.25)">+</button>
        </div>
        <div class="meta">
          <span v-if="captionText" class="caption">{{ captionText }}</span>
          <div class="meta-actions">
            <button
              type="button"
              class="open-conv-btn"
              :disabled="saving"
              @click="downloadCurrent"
            >
              {{ saving ? t("gallery.saving") : t("gallery.saveToDisk") }}
            </button>
            <button
              v-if="currentImage?.origin"
              type="button"
              class="open-conv-btn"
              @click="openConversation"
            >
              {{ t("gallery.openConversation") }}
            </button>
            <span>{{ counterText }}</span>
          </div>
        </div>
      </div>

      <button
        class="nav-btn next"
        :class="{ loading: loadingMore && atLastImage }"
        type="button"
        :aria-label="nextAriaLabel"
        :disabled="nextDisabled"
        @click.stop="goNext"
      >
        ›
      </button>
    </div>
  </Teleport>
</template>

<style scoped>
.lightbox {
  position: fixed;
  inset: 0;
  z-index: 3000;
  display: flex;
  align-items: center;
  justify-content: center;
  padding: 24px;
  background: rgba(0, 0, 0, 0.88);
}

.stage {
  display: flex;
  flex-direction: column;
  align-items: center;
  width: 100%;
  height: 100%;
}
.canvas {
  display: grid;
  place-items: center;
  flex: 1;
  width: 100%;
  min-height: 0;
  overflow: hidden;
  position: relative;
  color: white;
  touch-action: none;
  cursor: v-bind("zoom > 1 ? 'grab' : 'zoom-in'");
}
.canvas:active { cursor: grabbing; }
.canvas span { position: absolute; }
.zoom-controls {
  display: flex;
  gap: 8px;
  align-items: center;
  color: #ddd;
  font-size: 12px;
  margin-top: 10px;
  font-variant-numeric: tabular-nums;
}
.zoom-controls button {
  background: #34363b;
  color: white;
  border: 0;
  border-radius: 6px;
  min-width: 32px;
  height: 28px;
  cursor: pointer;
}
.zoom-controls button:hover { background: #515560; }
.zoom-controls button:disabled { opacity: .45; }
.preview {
  position: absolute;
  max-width: 100%;
  max-height: 100%;
  object-fit: contain;
  border-radius: 8px;
  background: #111;
}

.meta {
  margin-top: 12px;
  color: rgba(255, 255, 255, 0.85);
  font-size: 14px;
  display: flex;
  flex-direction: column;
  gap: 4px;
  align-items: center;
}

.caption {
  font-size: 13px;
  opacity: 0.9;
  max-width: 70vw;
  text-align: center;
  white-space: nowrap;
  overflow: hidden;
  text-overflow: ellipsis;
}

.meta-actions {
  display: flex;
  align-items: center;
  gap: 12px;
}

.open-conv-btn {
  border: 1px solid rgba(255, 255, 255, 0.35);
  background: rgba(255, 255, 255, 0.1);
  color: #fff;
  padding: 4px 12px;
  border-radius: 999px;
  font-size: 12px;
  cursor: pointer;
}

.open-conv-btn:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.2);
}

.open-conv-btn:disabled {
  opacity: 0.55;
  cursor: wait;
}

.close-btn {
  z-index: 2;
  position: absolute;
  top: 16px;
  right: 20px;
  border: none;
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
  width: 36px;
  height: 36px;
  border-radius: 999px;
  cursor: pointer;
  font-size: 18px;
}

.close-btn:hover {
  background: rgba(255, 255, 255, 0.2);
}

.nav-btn {
  position: absolute;
  top: 50%;
  transform: translateY(-50%);
  z-index: 1;
  width: 44px;
  height: 44px;
  border: none;
  border-radius: 999px;
  background: rgba(255, 255, 255, 0.12);
  color: #fff;
  font-size: 28px;
  line-height: 1;
  cursor: pointer;
}

.nav-btn.prev {
  left: max(16px, env(safe-area-inset-left, 0px));
}

.nav-btn.next {
  right: max(16px, env(safe-area-inset-right, 0px));
}

.nav-btn:hover:not(:disabled) {
  background: rgba(255, 255, 255, 0.22);
}

.nav-btn.next.loading {
  cursor: wait;
  opacity: 0.55;
}

.nav-btn:disabled {
  opacity: 0.25;
  cursor: not-allowed;
}
</style>
