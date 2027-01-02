import { describe, expect, it } from "vitest";
import { sanitizeSvgMarkup } from "../svgPreview";

describe("sanitizeSvgMarkup", () => {
  it("keeps plain SVG drawings", () => {
    const svg = '<svg viewBox="0 0 10 10"><rect width="10" height="10"/></svg>';
    expect(sanitizeSvgMarkup(svg)).toBe(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>',
    );
  });

  it("strips scripts and event handlers", () => {
    const svg =
      '<svg viewBox="0 0 10 10" onclick="alert(1)"><script>alert(1)</script><rect width="10" height="10"/></svg>';
    expect(sanitizeSvgMarkup(svg)).toBe(
      '<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 10 10"><rect width="10" height="10"/></svg>',
    );
  });

  it("rejects hidden decorative SVG markup", () => {
    expect(
      sanitizeSvgMarkup('<svg width="0" height="0" aria-hidden="true"><rect width="1" height="1"/></svg>'),
    ).toBeNull();
  });

  it("rejects non-SVG markup", () => {
    expect(sanitizeSvgMarkup("<div></div>")).toBeNull();
  });
});
