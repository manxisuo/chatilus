import { describe, expect, it } from "vitest";
import { renderMarkdown } from "../markdown";

describe("renderMarkdown", () => {
  it("adds copy and collapse controls only to block code", () => {
    const html = renderMarkdown("```js\nconst n = 2;\n```", "复制代码");
    expect(html).toContain("<details open>");
    expect(html).toContain(">js</summary>");
    expect(html).toContain(">复制代码</button>");
    expect(renderMarkdown("    indented")).toContain("copy-code");
    expect(renderMarkdown("`inline`")).not.toContain("copy-code");
  });

  it("escapes code labels and injected markup", () => {
    const html = renderMarkdown("```<img>\n<script>\n```", "<svg>");
    expect(html).not.toMatch(/<(img|script|svg)>/);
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
