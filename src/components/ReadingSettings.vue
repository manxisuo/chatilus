<script setup lang="ts">
import { reactive, watchEffect } from "vue";
import { useI18n } from "vue-i18n";

const visible = defineModel<boolean>({ required: true });
const { t } = useI18n();
const key = "chatilus-reading-layout";
const defaults = { size: 14.5, width: 860, compact: false };
const layout = reactive({ ...defaults });
try {
  const saved = JSON.parse(localStorage.getItem(key) ?? "{}");
  if (Number.isFinite(saved.size) && saved.size >= 13 && saved.size <= 22) layout.size = saved.size;
  if (Number.isInteger(saved.width) && saved.width >= 600 && saved.width <= 1200) layout.width = saved.width;
  layout.compact = saved.compact === true;
} catch {
  // Use the defaults when local preferences cannot be read.
}

watchEffect(() => {
  const style = document.documentElement.style;
  style.setProperty("--cl-reading-size", layout.size + "px");
  style.setProperty("--cl-content-max-width", layout.width + "px");
  style.setProperty("--cl-row-padding", layout.compact ? "6px" : "12px");
  try {
    localStorage.setItem(key, JSON.stringify(layout));
  } catch {
    // The current session can still use the selected settings.
  }
});
</script>

<template>
  <el-dialog v-model="visible" :title="t('display.title')" width="min(440px, 92vw)" class="reading-settings">
    <div class="sample">{{ t("display.sample") }}</div>
    <label v-for="field in (['size', 'width'] as const)" :key="field">
      {{ t(field === 'size' ? 'display.font' : 'display.width') }}
      <output>{{ layout[field] }} px</output>
      <input v-model.number="layout[field]" type="range" :min="field === 'size' ? 13 : 600"
        :max="field === 'size' ? 22 : 1200" :step="field === 'size' ? 0.5 : 20" />
    </label>
    <el-switch v-model="layout.compact" :active-text="t('display.compact')" />
    <template #footer>
      <el-button text @click="Object.assign(layout, defaults)">{{ t("display.reset") }}</el-button>
      <el-button type="primary" @click="visible = false">{{ t("common.close") }}</el-button>
    </template>
  </el-dialog>
</template>

<style scoped>
.sample {
  font-size: var(--cl-reading-size);
  background: var(--cl-message-user-bg);
  color: var(--cl-text);
  border-radius: 8px;
  padding: 12px 14px;
  min-height: 96px;
  line-height: 1.65;
}
label { display: block; margin: 16px 0; }
output { float: right; font-variant-numeric: tabular-nums; }
input { display: block; width: 100%; margin: 10px 0; accent-color: var(--cl-accent); }
</style>
