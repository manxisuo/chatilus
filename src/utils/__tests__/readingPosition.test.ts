import { describe, expect, it } from "vitest";
import {
  adjacentQuestionId,
  owningQuestionId,
  pickCurrentQuestion,
} from "../readingPosition";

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

  it("returns empty when there are no questions", () => {
    expect(pickCurrentQuestion([], 0, 500, true)).toBe("");
  });
});

describe("adjacentQuestionId", () => {
  const ids = ["q1", "q2", "q3", "q4", "q5"];

  it("moves by question order instead of viewport geometry", () => {
    expect(adjacentQuestionId(ids, "q3", 1)).toBe("q4");
    expect(adjacentQuestionId(ids, "q4", 1)).toBe("q5");
    expect(adjacentQuestionId(ids, "q5", -1)).toBe("q4");
  });

  it("stops at the ends and starts from the first question when current is unknown", () => {
    expect(adjacentQuestionId(ids, "q5", 1)).toBe("");
    expect(adjacentQuestionId(ids, "q1", -1)).toBe("");
    expect(adjacentQuestionId(ids, "", 1)).toBe("q1");
    expect(adjacentQuestionId(ids, "", -1)).toBe("");
  });
});

describe("owningQuestionId", () => {
  const messages = [
    { id: "q1", role: "user" },
    { id: "a1", role: "assistant" },
    { id: "q2", role: "user" },
    { id: "a2", role: "assistant" },
  ];

  it("maps a reply back to the question that owns it", () => {
    expect(owningQuestionId(messages, "q2")).toBe("q2");
    expect(owningQuestionId(messages, "a2")).toBe("q2");
    expect(owningQuestionId(messages, "missing")).toBe("");
  });
});
