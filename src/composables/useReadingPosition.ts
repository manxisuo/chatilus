import { nextTick, onBeforeUnmount, onMounted, watch, type Ref } from "vue";

interface Position {
  conversation: string;
  anchor: string;
  offset: number;
  scrollTop: number;
}

const key = "chatilus-reading-positions";
function readPositions(): Position[] {
  try {
    const saved = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(saved) ? saved : [];
  } catch {
    return [];
  }
}

export function pickCurrentQuestion(
  questions: { id: string; top: number; bottom: number }[],
  viewTop: number,
  viewBottom: number,
  atBottom: boolean,
): string {
  if (!questions.length) return "";
  const readingLine = viewTop + 12;
  let current = questions[0].id;
  for (const question of questions) {
    if (question.top <= readingLine) current = question.id;
    else break;
  }
  if (!atBottom) return current;
  for (const question of questions) {
    if (question.bottom > viewTop && question.top < viewBottom) current = question.id;
  }
  return current;
}

// 仅保留最近 100 个会话的定位信息，不写入消息正文。
export function useReadingPosition(
  conversation: string | null,
  container: Ref<HTMLElement | null>,
  hasTarget: () => boolean,
  onQuestion: (id: string) => void,
) {
  let timer: ReturnType<typeof setTimeout> | undefined;
  let frame = 0;
  let position: Position | undefined;
  let question: string | undefined;
  let observer: ResizeObserver | undefined;
  let restoreTimer: ReturnType<typeof setTimeout> | undefined;
  let heldQuestion: string | undefined;

  function stopRestore() {
    observer?.disconnect();
    observer = undefined;
    clearTimeout(restoreTimer);
  }

  function save() {
    if (!position) return;
    try {
      const rest = readPositions().filter(item => item.conversation !== conversation);
      localStorage.setItem(key, JSON.stringify([position, ...rest.slice(0, 99)]));
    } catch {
      // 存储空间不足时仍可正常阅读。
    }
  }

  function measure() {
    const el = container.value;
    if (!conversation || !el?.clientHeight) return;
    const top = el.getBoundingClientRect().top;
    const articles = el.getElementsByTagName("article");
    if (!articles.length) return;
    let low = 0, high = articles.length - 1;
    while (low < high) {
      const mid = (low + high) >> 1;
      if (articles[mid].getBoundingClientRect().bottom <= top + 12) low = mid + 1;
      else high = mid;
    }
    const anchor = articles[low];
    position = { conversation, anchor: anchor.id, offset: anchor.getBoundingClientRect().top - top, scrollTop: el.scrollTop };
    if (heldQuestion) {
      if (heldQuestion !== question) {
        question = heldQuestion;
        onQuestion(heldQuestion);
      }
      return;
    }
    const questions = Array.from(el.querySelectorAll<HTMLElement>("article.user")).map(article => {
      const rect = article.getBoundingClientRect();
      return { id: article.id.slice("message-".length), top: rect.top, bottom: rect.bottom };
    });
    const atBottom = el.scrollHeight - el.scrollTop - el.clientHeight <= 4;
    const id = pickCurrentQuestion(questions, top, top + el.clientHeight, atBottom);
    if (id !== question) {
      question = id;
      onQuestion(id);
    }
  }

  function holdQuestion(id: string) {
    heldQuestion = id;
    if (id && id !== question) {
      question = id;
      onQuestion(id);
    }
  }

  function releaseHold() {
    heldQuestion = undefined;
  }

  function onScroll() {
    cancelAnimationFrame(frame);
    frame = requestAnimationFrame(measure);
    clearTimeout(timer);
    timer = setTimeout(save, 300);
  }

  watch(container, async el => {
    stopRestore();
    heldQuestion = undefined;
    question = undefined;
    if (!el || !conversation) return;
    await nextTick();
    if (el !== container.value) return;
    const saved = position ?? readPositions().find(item => item.conversation === conversation);
    if (saved && !hasTarget()) {
      const anchor = document.getElementById(saved.anchor);
      const restore = () => {
        if (hasTarget() || !el.clientHeight) return;
        if (anchor && el.contains(anchor)) {
          el.scrollTop += anchor.getBoundingClientRect().top - el.getBoundingClientRect().top - saved.offset;
        } else el.scrollTop = saved.scrollTop;
      };
      restore();
      observer = new ResizeObserver(restore);
      for (const image of el.querySelectorAll("img")) observer.observe(image);
      restoreTimer = setTimeout(stopRestore, 3000);
    }
    measure();
  }, { flush: "post" });

  function flush() {
    measure();
    save();
  }
  onMounted(() => window.addEventListener("pagehide", flush));
  onBeforeUnmount(() => {
    window.removeEventListener("pagehide", flush);
    cancelAnimationFrame(frame);
    clearTimeout(timer);
    stopRestore();
    flush();
  });
  return { onScroll, stopRestore, holdQuestion, releaseHold };
}
