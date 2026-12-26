import MarkdownIt from "markdown-it";
import hljs from "highlight.js";

const md = new MarkdownIt({
  html: false,
  linkify: true,
  breaks: true,
  highlight(code, language) {
    if (language && hljs.getLanguage(language)) {
      return hljs.highlight(code, { language }).value;
    }
    return hljs.highlightAuto(code).value;
  },
});

for (const rule of ["fence", "code_block"]) {
  const original = md.renderer.rules[rule]!;
  md.renderer.rules[rule] = (tokens, idx, options, env, self) => {
    const rendered = original(tokens, idx, options, env, self);
    const lang = md.utils.escapeHtml(tokens[idx].info.trim().split(/\s+/)[0] || "code");
    const copy = md.utils.escapeHtml(env.copyCode);
    return `<div class="code-block"><details open><summary class="code-actions">${lang}</summary>${rendered}</details><button type="button" class="code-actions copy-code">${copy}</button></div>`;
  };
}

export function renderMarkdown(content: string, copyCode = "Copy code") {
  return md.render(content || "", { copyCode });
}
