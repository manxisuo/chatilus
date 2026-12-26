<script setup lang="ts">
defineProps<{
  title?: string;
}>();
</script>

<template>
  <section class="inspector-section">
    <h4 v-if="title" class="inspector-section-title">{{ title }}</h4>
    <slot />
  </section>
</template>

<style scoped>
.inspector-section + .inspector-section {
  margin-top: 16px;
  padding-top: 16px;
  border-top: 1px solid var(--cl-border-subtle);
}

.inspector-section-title {
  margin: 0 0 10px;
  font-size: 14px;
  font-weight: 600;
  color: var(--cl-text);
}
</style>
