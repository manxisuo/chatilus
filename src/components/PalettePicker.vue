<script setup lang="ts">
import { ref } from "vue";
import { useI18n } from "vue-i18n";

const { t } = useI18n();
const palettes = ["teal", "indigo", "ocean"] as const;
type Palette = typeof palettes[number];
const storageKey = "chatilus-palette";
const active = ref<Palette>("teal");

try {
  const saved = localStorage.getItem(storageKey);
  active.value = palettes.find(name => name === saved) ?? "teal";
} catch {
  // Storage may be unavailable in a restricted WebView.
}
document.documentElement.dataset.palette = active.value;

function choose(palette: Palette) {
  active.value = palette;
  document.documentElement.dataset.palette = palette;
  try {
    localStorage.setItem(storageKey, palette);
  } catch {
    // Keep the selected palette for this session.
  }
}
</script>

<template>
  <div class="palette" role="group" :aria-label="t('palette.title')">
    <span>{{ t('palette.' + active) }}</span>
    <button v-for="name in palettes" :key="name" type="button"
      :style="{ backgroundColor: 'var(--cl-' + name + ')' }"
      :title="t('palette.' + name)" :aria-label="t('palette.' + name)"
      :aria-pressed="active === name" @click="choose(name)" />
  </div>
</template>

<style scoped>
.palette { display: flex; align-items: center; gap: 5px; margin-inline: 8px 14px; }
span { font-size: 12px; color: var(--cl-text-muted); margin-right: 6px; }
button {
  width: 23px;
  height: 23px;
  border: 3px solid transparent;
  background-clip: padding-box;
  border-radius: 50%;
  cursor: pointer;
  padding: 0;
}
button:hover { box-shadow: 0 0 0 1px var(--cl-text-muted); }
button[aria-pressed=true] { box-shadow: 0 0 0 1.5px var(--cl-accent); }
button:focus-visible { outline-offset: 2px; }
@media (max-width: 1150px) { span { display: none; } }
</style>
