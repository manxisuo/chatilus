import type { ObjectDirective } from "vue";

export function sanitizeSvgMarkup(svg: string): string | null {
  const trimmed = svg.trim();
  if (!/^<svg[\s>]/i.test(trimmed) || !/<\/svg>\s*$/i.test(trimmed)) {
    return null;
  }

  const cleaned = trimmed
    .replace(/<script\b[\s\S]*?<\/script>/gi, "")
    .replace(/<foreignObject\b[\s\S]*?<\/foreignObject>/gi, "")
    .replace(/\son[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)/gi, "")
    .replace(/\s(?:href|xlink:href)\s*=\s*("\s*javascript:[^"]*"|'\s*javascript:[^']*')/gi, "");

  if (/<script[\s>]/i.test(cleaned) || /javascript:/i.test(cleaned)) {
    return null;
  }
  if (!isPreviewableSvg(cleaned)) {
    return null;
  }
  return ensureSvgXmlns(cleaned);
}

function svgOpenTag(svg: string): string {
  const end = svg.indexOf(">");
  return end >= 0 ? svg.slice(0, end + 1) : svg;
}

function isPreviewableSvg(svg: string): boolean {
  const open = svgOpenTag(svg);
  if (/\baria-hidden\s*=\s*["']true["']/i.test(open)) return false;
  const zeroWidth = /\bwidth\s*=\s*["']?0["']?/i.test(open);
  const zeroHeight = /\bheight\s*=\s*["']?0["']?/i.test(open);
  return !(zeroWidth && zeroHeight);
}

function ensureSvgXmlns(svg: string): string {
  const open = svgOpenTag(svg);
  if (/\sxmlns\s*=/i.test(open)) return svg;
  return svg.replace(/^<svg\b/i, '<svg xmlns="http://www.w3.org/2000/svg"');
}

async function draw(preview: HTMLElement, error: string, signal: AbortSignal) {
  const details = preview.parentElement!.querySelector("details")!;
  const source = details.querySelector("code")!.textContent ?? "";
  try {
    const svg = sanitizeSvgMarkup(source);
    if (!svg) throw new Error("Unsafe or empty SVG");
    const img = new Image();
    img.alt = "SVG";
    const viewBox = svg.match(/<svg\b[^>]*\bviewBox="([^"]+)"/i)?.[1];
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
  const previews = el.querySelectorAll<HTMLElement>(".svg-preview");
  if (!previews.length) return;

  const controller = new AbortController();
  const visible = new IntersectionObserver(entries => {
    for (const entry of entries) {
      if (!entry.isIntersecting) continue;
      visible.unobserve(entry.target);
      void draw(entry.target as HTMLElement, error, controller.signal);
    }
  }, { rootMargin: "300px" });
  previews.forEach(node => visible.observe(node));
  cleanups.set(el, () => {
    controller.abort();
    visible.disconnect();
    cleanups.delete(el);
  });
}

export const vSvg: ObjectDirective<HTMLElement, string> = {
  mounted(el, { value }) { observe(el, value); },
  updated(el, { value, oldValue }, vnode, previous) {
    if (value !== oldValue || vnode.props?.innerHTML !== previous?.props?.innerHTML) {
      observe(el, value);
    }
  },
  beforeUnmount(el) { cleanups.get(el)?.(); },
};
