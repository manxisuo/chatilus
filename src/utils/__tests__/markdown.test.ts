import { describe, expect, it } from "vitest";
import { renderMarkdown } from "../markdown";

describe("renderMarkdown", () => {
  it("keeps escaped Mermaid source available for search and copy", () => {
    const html = renderMarkdown("~~~Mermaid title\nflowchart LR\nA --> B[<img>]\n~~~");
    expect(html).toContain('<div class="mermaid-preview"></div>');
    expect(html).toContain("<details>");
    expect(html).toContain("copy-code");
    expect(html).toContain("<code>flowchart LR\nA --&gt; B[&lt;img&gt;]\n</code>");
    expect(renderMarkdown("```text\nmermaid\n```")).not.toContain("mermaid-preview");
  });

  it("adds copy and collapse controls only to block code", () => {
    const html = renderMarkdown("```js\nconst n = 2;\n```", "复制代码");
    expect(html).toContain("<details open>");
    expect(html).toContain(">js</summary>");
    expect(html).toContain(">复制代码</button>");
    expect(renderMarkdown("    indented")).toContain("copy-code");
    expect(renderMarkdown("`inline`")).not.toContain("copy-code");
  });

  it("keeps escaped SVG source available for preview", () => {
    const html = renderMarkdown("```svg\n<svg viewBox=\"0 0 10 10\"><rect width=\"10\" height=\"10\"/></svg>\n```");
    expect(html).toContain('<div class="svg-preview"></div>');
    expect(html).toContain("<details>");
    expect(html).toContain("&lt;svg viewBox=&quot;0 0 10 10&quot;&gt;");
  });

  it("escapes code labels and injected markup", () => {
    const html = renderMarkdown("```<img>\n<script>\n```", "<svg>");
    expect(html).not.toMatch(/<(img|script|svg)>/);
  });

  it("wraps tables independently and preserves column alignment", () => {
    const html = renderMarkdown("|Name|Count|\n|---|---:|\n|item|2|\n\nAfter");
    expect(html).toContain('<div class="table-scroll"><table>');
    expect(html).toContain('style="text-align:right"');
    expect(html).toContain("</table></div>\n<p>After</p>");
  });

  it("renders emphasis and paragraphs", () => {
    const html = renderMarkdown("**bold** and *em*");
    expect(html).toContain("<strong>bold</strong>");
    expect(html).toContain("<em>em</em>");
  });

  it("does not render raw HTML (XSS guard)", () => {
    const html = renderMarkdown('<img src=x onerror="alert(1)">');
    expect(html).not.toContain("<img");
    expect(html).toContain("&lt;img");
  });

  it("handles empty input", () => {
    expect(renderMarkdown("")).toBe("");
    expect(renderMarkdown(undefined as unknown as string)).toBe("");
  });

  it("linkifies plain URLs", () => {
    const html = renderMarkdown("see https://example.com now");
    expect(html).toContain('href="https://example.com"');
  });
});

describe("math in conversations", () => {
  it("typesets ChatGPT delimiters before Markdown escapes them", () => {
    const html = renderMarkdown("向量 \\(x_c\\)\n\\[\n\\mathbf{v}=\\mathbf{P}-\\mathbf{C}\n\\]");
    expect(html.match(/class="katex"/g)).toHaveLength(2);
    expect(html.match(/class="katex-display"/g)).toHaveLength(1);
    expect(html).toContain("\\mathbf{v}=\\mathbf{P}-\\mathbf{C}");
  });

  it("handles dollar notation and quoted display math", () => {
    const html = renderMarkdown("$x^2$ 和 $$y_c$$\n\n> $$\n> \\frac{a}{b}\n> $$");
    expect(html.match(/class="katex"/g)).toHaveLength(3);
    expect(html.match(/class="katex-display"/g)).toHaveLength(2);
    expect(html).toContain("mfrac");
  });

  it("leaves currency, escaped dollars and code alone", () => {
    const html = renderMarkdown("从 $5 到 $10，另付 $2.50。\\$x\\$ " + "\x60$x$\x60\n\n~~~tex\n\\[x\\]\n~~~\n~~~mermaid\nA --> B[$x$]\n~~~");
    expect(html).not.toContain("katex");
    expect(html).toContain("mermaid-preview");
    expect(html).toContain("$2.50");
    expect(renderMarkdown("$5 and $x$")).toContain("$5 and <span class=\"katex\"");
  });

  it("keeps invalid TeX readable without inserting source markup", () => {
    const html = renderMarkdown("\\(\\unknownCommand{<img>}\\)");
    expect(html).toContain("\\(\\unknownCommand{&lt;img&gt;}\\)");
    expect(html).not.toContain("<img>");
  });
});
