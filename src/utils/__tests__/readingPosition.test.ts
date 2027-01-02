import { describe, expect, it } from "vitest";
import { pickCurrentQuestion } from "../../composables/useReadingPosition";

const questions = [
  { id: "q1", top: -400, bottom: -200 },
  { id: "q2", top: -180, bottom: 20 },
  { id: "q3", top: 40, bottom: 220 },
  { id: "q4", top: 260, bottom: 420 },
  { id: "q5", top: 460, bottom: 620 },
];

describe("pickCurrentQuestion", () => {
  it("uses the last question that reached the top of the reader", () => {
    expect(pickCurrentQuestion(questions, 0, 500, false)).toBe("q2");
  });

  it("selects the last visible question when the reader cannot scroll further", () => {
    expect(pickCurrentQuestion(questions, 0, 500, true)).toBe("q5");
    expect(pickCurrentQuestion(questions, 0, 450, true)).toBe("q4");
  });
});
