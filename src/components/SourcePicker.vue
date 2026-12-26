<script setup lang="ts">
import { computed, ref } from "vue";
import { ArrowDown } from "@element-plus/icons-vue";
import { useI18n } from "vue-i18n";
import SourceNav from "./SourceNav.vue";

const props = defineProps<{
  items: Array<{ id: string | null; label: string; count: number }>;
  activeId: string | null;
}>();
const emit = defineEmits<{ select: [id: string | null] }>();
const { t } = useI18n();
const open = ref(false);
const active = computed(() => props.items.find(item => item.id === props.activeId));
</script>

<template>
  <el-popover v-model:visible="open" placement="bottom-start" trigger="click" :width="244">
    <template #reference>
      <button type="button" class="source-picker" :aria-expanded="open" :title="t('filter.sources')">
        <span>{{ active?.label ?? t("filter.sources") }}</span>
        <small>{{ active?.count.toLocaleString() }}</small>
        <el-icon><ArrowDown /></el-icon>
      </button>
    </template>
    <div class="source-options">
      <SourceNav :items="items" :active-id="activeId" :title="t('filter.sources')" show-dots
        @select="emit('select', $event); open = false" />
    </div>
  </el-popover>
</template>

<style scoped>
.source-picker {
  display: flex;
  align-items: center;
  flex-shrink: 0;
  gap: 8px;
  padding: 8px 10px;
  cursor: pointer;
  font-size: 14px;
  font-weight: 600;
  border: 1px solid var(--cl-border);
  border-radius: 6px;
  color: var(--cl-text);
  background: var(--cl-panel-elevated);
}
.source-picker:hover { border-color: var(--cl-accent); }
.source-picker small { margin-left: auto; font-weight: 400; color: var(--cl-text-muted); }
.source-options { max-height: 50vh; overflow: auto; }
</style>
