import type { ObjectDirective } from "vue";

let nextId = 0;
let currentTheme: string | undefined;

async function draw(preview: HTMLElement, error: string, signal: AbortSignal) {
  const details = preview.parentElement!.querySelector("details")!;
  const source = details.querySelector("code")!.textContent ?? "";
  try {
    if (!source.trim()) throw new Error("Empty diagram");
    const { default: mermaid } = await import("mermaid");
    if (signal.aborted) return;
    const theme = document.documentElement.dataset.theme === "dark" ? "dark" : "default";
    if (currentTheme !== theme) {
      mermaid.initialize({
        startOnLoad: false, securityLevel: "strict", suppressErrorRendering: true,
        htmlLabels: false, theme,
      });
      currentTheme = theme;
    }
    const { svg } = await mermaid.render(`chatilus-diagram-${++nextId}`, source);
    if (signal.aborted) return;
    // Keep generated markup and its styles outside the conversation DOM.
    const img = new Image();
    img.alt = "Mermaid";
    // Mermaid uses percentage widths. Preserve its layout scale even in narrow panes.
    const viewBox = svg.match(/<svg\b[^>]*\bviewBox="([^"]+)"/)?.[1];
    const width = Number(viewBox?.trim().split(/[\s,]+/)[2]);
    if (Number.isFinite(width) && width > 0) img.width = Math.ceil(width);
    img.src = "data:image/svg+xml;charset=utf-8," + encodeURIComponent(svg);
    await img.decode();
    if (!signal.aborted) preview.replaceChildren(img);
  } catch {
    if (signal.aborted) return;
    details.open = true;
    preview.textContent = error;
  }
}

const cleanups = new WeakMap<HTMLElement, () => void>();

function observe(el: HTMLElement, error: string) {
  cleanups.get(el)?.();
  const previews = el.querySelectorAll<HTMLElement>(".mermaid-preview");
  if (!previews.length) return;

  let controller = new AbortController();
  const visible = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      visible.unobserve(entry.target);
      void draw(entry.target as HTMLElement, error, controller.signal);
    }
  }, { rootMargin: "300px" });
  const theme = new MutationObserver(() => {
    controller.abort();
    controller = new AbortController();
    previews.forEach(node => visible.observe(node));
  });
  theme.observe(document.documentElement, { attributes: true, attributeFilter: ["data-theme"] });
  previews.forEach(node => visible.observe(node));
  cleanups.set(el, () => {
    controller.abort();
    visible.disconnect();
    theme.disconnect();
    cleanups.delete(el);
  });
}

export const vMermaid: ObjectDirective<HTMLElement, string> = {
  mounted(el, { value }) { observe(el, value); },
  updated(el, { value, oldValue }, vnode, previous) {
    if (value !== oldValue || vnode.props?.innerHTML !== previous?.props?.innerHTML) {
      observe(el, value);
    }
  },
  beforeUnmount(el) { cleanups.get(el)?.(); },
};
