<script lang="ts">
// Each scroll container shares a single observer, even with many pages of images.
const observers = new WeakMap<HTMLElement, IntersectionObserver>();
const reveal = new WeakMap<Element, () => void>();

function observerFor(root: HTMLElement) {
  let observer = observers.get(root);
  if (!observer) {
    observer = new IntersectionObserver(entries => {
      for (const entry of entries) {
        if (entry.isIntersecting) reveal.get(entry.target)?.();
      }
    }, { root, rootMargin: "240px 0px" });
    observers.set(root, observer);
  }
  return observer;
}
</script>

<script setup lang="ts">
import { ref, watch } from "vue";

const props = defineProps<{
  path: string;
  alt: string;
  scrollRoot: HTMLElement | null;
  loadFailed: (path: string) => boolean;
  resolveSrc: (path: string) => string;
  onImageError: (path: string) => void;
  missingLabel: string;
}>();

const host = ref<HTMLElement | null>(null);
const visible = ref(false);
const loaded = ref(false);
watch(() => props.path, () => { loaded.value = false; });

watch([host, () => props.scrollRoot], ([element, root], _, cleanup) => {
  if (!element || !root || visible.value) return;
  const observer = observerFor(root);
  const stop = () => {
    observer.unobserve(element);
    reveal.delete(element);
  };
  reveal.set(element, () => {
    visible.value = true;
    stop();
  });
  observer.observe(element);
  cleanup(stop);
}, { flush: "post" });
</script>

<template>
  <div ref="host" class="thumb-media" :class="{ pending: visible && !loaded && !loadFailed(path) }">
    <img
      v-if="visible && path && !loadFailed(path)"
      :src="resolveSrc(path)"
      :alt="alt"
      decoding="async"
      @load="loaded = true"
      @error="onImageError(path)"
    />
    <div v-else-if="visible && loadFailed(path)" class="thumb-missing">
      {{ missingLabel }}
    </div>
  </div>
</template>

<style scoped>
.thumb-media {
  width: 100%;
  height: 100%;
}

.pending::after {
  content: "";
  position: absolute;
  inset: 0;
  background: linear-gradient(110deg, var(--cl-bg) 30%, var(--cl-selected-strong) 50%, var(--cl-bg) 70%);
  background-size: 240% 100%;
  animation: shimmer 1.5s ease infinite;
  pointer-events: none;
}
@keyframes shimmer { to { background-position: -180% 0; } }

.thumb-media img {
  width: 100%;
  height: 100%;
  object-fit: contain;
  display: block;
  background: var(--cl-bg);
}

.thumb-missing {
  width: 100%;
  height: 100%;
  display: flex;
  align-items: center;
  justify-content: center;
  font-size: 12px;
  color: var(--cl-text-muted);
  background: var(--cl-selected);
}
</style>
