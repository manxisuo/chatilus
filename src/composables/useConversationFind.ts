import { computed, nextTick, onBeforeUnmount, ref, shallowRef, watch, type Ref } from "vue";

// 在渲染后的文本上匹配，可跨 Markdown 强调标签和代码高亮片段。
function findRanges(container: HTMLElement, query: string) {
  const pattern = new RegExp(query.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"), "giu");
  const ranges: Range[] = [];
  for (const block of container.querySelectorAll(".message-markdown")) {
    const walker = document.createTreeWalker(block, NodeFilter.SHOW_TEXT);
    const runs: { node: Text; offset: number }[] = [];
    let text = "";
    while (walker.nextNode()) {
      const node = walker.currentNode as Text;
      if (!node.length || node.parentElement?.closest(".code-actions, .katex-mathml")) continue;
      runs.push({ node, offset: text.length });
      text += node.data;
    }
    let i = 0;
    for (const match of text.matchAll(pattern)) {
      const start = match.index!;
      const end = start + match[0].length;
      while (runs[i + 1]?.offset <= start) i++;
      const range = new Range();
      range.setStart(runs[i].node, start - runs[i].offset);
      while (runs[i + 1]?.offset < end) i++;
      range.setEnd(runs[i].node, end - runs[i].offset);
      ranges.push(range);
    }
  }
  return ranges;
}

export function useConversationFind(container: Ref<HTMLElement | null>, cancelJump: () => void) {
  const input = ref<HTMLInputElement>();
  const visible = ref(false);
  const query = ref("");
  const ranges = shallowRef<Range[]>([]);
  const current = ref(0);
  const count = computed(() => ranges.value.length);

  function clearMarks() {
    CSS.highlights?.delete("chat-match");
    CSS.highlights?.delete("chat-current");
  }

  function step(direction: number) {
    if (!count.value) return;
    cancelJump();
    current.value = (current.value + direction + count.value) % count.value;
    const range = ranges.value[current.value];
    const parent = range.startContainer.parentElement;
    const code = parent?.closest("details");
    if (code) code.open = true;
    if (CSS.highlights) {
      CSS.highlights.set("chat-current", new Highlight(range));
    } else {
      const selection = window.getSelection();
      selection?.removeAllRanges();
      selection?.addRange(range);
    }
    const el = container.value;
    if (el) el.scrollTop += range.getBoundingClientRect().top - el.getBoundingClientRect().top - el.clientHeight / 3;
  }

  function refresh() {
    clearMarks();
    current.value = 0;
    const term = query.value.trim();
    ranges.value = container.value && term ? findRanges(container.value, term) : [];
    if (!count.value) return;
    if (CSS.highlights) {
      const all = new Highlight();
      for (const range of ranges.value) all.add(range);
      CSS.highlights.set("chat-match", all);
    }
    step(0);
  }

  watch(query, refresh, { flush: "post" });
  onBeforeUnmount(clearMarks);

  async function openFind() {
    visible.value = true;
    await nextTick();
    input.value?.focus();
    input.value?.select();
  }

  function closeFind() {
    visible.value = false;
    query.value = "";
    clearMarks();
  }

  return { input, visible, query, current, count, step, openFind, closeFind, refresh };
}
