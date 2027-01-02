import MarkdownIt from "markdown-it";
import hljs from "highlight.js";
import { mathPlugin } from "./math";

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
}).use(mathPlugin);

// Contain wide tables without scrolling the entire conversation.
md.renderer.rules.table_open = () => '<div class="table-scroll"><table>';
md.renderer.rules.table_close = () => "</table></div>\n";

for (const rule of ["fence", "code_block"]) {
  const original = md.renderer.rules[rule]!;
  md.renderer.rules[rule] = (tokens, idx, options, env, self) => {
    const lang = md.utils.escapeHtml(tokens[idx].info.trim().split(/\s+/)[0] || "code");
    const copy = md.utils.escapeHtml(env.copyCode);
    const language = lang.toLowerCase();
    const diagram = rule === "fence" && language === "mermaid";
    const svg = rule === "fence" && language === "svg";
    const previewable = diagram || svg;
    const rendered = previewable
      ? `<pre><code>${md.utils.escapeHtml(tokens[idx].content)}</code></pre>`
      : original(tokens, idx, options, env, self);
    const preview = diagram
      ? '<div class="mermaid-preview"></div>'
      : svg
        ? '<div class="svg-preview"></div>'
        : "";
    return `<div class="code-block"><details${previewable ? "" : " open"}><summary class="code-actions">${lang}</summary>${rendered}</details><button type="button" class="code-actions copy-code">${copy}</button>${preview}</div>`;
  };
}

export function renderMarkdown(content: string, copyCode = "Copy code") {
  return md.render(content || "", { copyCode });
}
