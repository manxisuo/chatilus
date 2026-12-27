import katex from "katex";
import type MarkdownIt from "markdown-it";

const closers = new Map([["\\(", "\\)"], ["\\[", "\\]"], ["$$", "$$"], ["$", "$"]]);

export function mathPlugin(md: MarkdownIt) {
  // A Markdown list marker or blank line inside a display must not split the formula.
  md.block.ruler.before("fence", "math_block", (state, start, end, silent) => {
    if (state.sCount[start] - state.blkIndent >= 4) return false;
    const line = (i: number) => state.src.slice(state.bMarks[i] + state.tShift[i], state.eMarks[i]).trimEnd();
    const open = line(start);
    if (open !== "\\[" && open !== "$$") return false;
    const close = closers.get(open)!;
    for (let i = start + 1; i < end; i++) {
      if (!state.isEmpty(i) && state.sCount[i] < state.blkIndent) return false;
      const text = line(i);
      if (text === close) {
        if (silent) return true;
        const token = state.push("math_block", "math", 0);
        token.markup = open;
        token.content = state.getLines(start, i + 1, state.blkIndent, false).trim();
        token.map = [start, i + 1];
        state.line = i + 1;
        return true;
      }
      if (text === open || /^(?:~{3,}|\x60{3,})/.test(text)) return false;
    }
    return false;
  }, { alt: ["paragraph", "blockquote", "list"] });

  // Match before Markdown consumes the backslashes in \( and \[.
  md.inline.ruler.before("escape", "math_inline", (state, silent) => {
    const { src, pos, posMax } = state;
    if (src[pos] !== "\\" && src[pos] !== "$") return false;
    const open = src[pos] === "$" && src[pos + 1] !== "$" ? "$" : src.slice(pos, pos + 2);
    const close = closers.get(open);
    if (!close) return false;
    const start = pos + open.length;
    if (open === "$" && (src[pos - 1] === "$" || /\s/.test(src[start]))) return false;
    for (let i = start; i < posMax; i++) {
      if (src[i] === "`" || (open === "$" && src[i] === "\n")) return false;
      if (src.startsWith(close, i)) {
        const end = i + close.length;
        if (i === start || end > posMax) return false;
        // Don't pair prices such as "$5 to $10" or a price with the next formula.
        if (open === "$" && (/\s/.test(src[i - 1]) || /[\d$]/.test(src[end]))) return false;
        if (!silent) {
          const token = state.push("math_inline", "math", 0);
          token.markup = open;
          token.content = src.slice(pos, end);
        }
        state.pos = end;
        return true;
      }
      if (src[i] === "\\") i++;
    }
    return false;
  });

  md.renderer.rules.math_inline = md.renderer.rules.math_block = (tokens, idx) => {
    const { content, markup } = tokens[idx];
    try {
      return katex.renderToString(content.slice(markup.length, -markup.length), {
        displayMode: markup === "\\[" || markup === "$$",
        trust: false, throwOnError: true, maxSize: 20, maxExpand: 1000,
      });
    } catch {
      return '<span class="math-source">' + md.utils.escapeHtml(content) + "</span>";
    }
  };
}
