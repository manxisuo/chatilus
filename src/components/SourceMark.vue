<script setup lang="ts">
import { computed } from "vue";
import { sourceAccentColor, sourceLabel } from "../utils/dataSource";

const props = defineProps<{ source?: string | null }>();
const symbols: Record<string, string> = {
  chatgpt: "✺", codex: "⌘", gemini: "✦", claude: "✳", cursor: "◈",
  deepseek: "D", copilot: "∞", grok: "G", grokbot: "G", opencode: "O", mimo: "M", minimaxcode: "X",
};
const name = computed(() => props.source?.toLowerCase() || "chatgpt");
</script>

<template>
  <span class="source-mark" :title="sourceLabel(name)" aria-hidden="true"
    :style="{ '--source-color': sourceAccentColor(name) }">
    {{ symbols[name] ?? sourceLabel(name).slice(0, 1) }}
  </span>
</template>

<style scoped>
.source-mark {
  display: inline-grid;
  place-items: center;
  flex: none;
  width: 24px;
  height: 24px;
  border-radius: 7px;
  color: white;
  background: var(--source-color);
  font: 600 15px/1 "Segoe UI Symbol", sans-serif;
}
</style>
