export const READING_LINE_OFFSET = 12;

export interface QuestionBox {
  id: string;
  top: number;
  bottom: number;
}

export function pickCurrentQuestion(
  questions: QuestionBox[],
  viewTop: number,
  viewBottom: number,
  atBottom: boolean,
): string {
  if (!questions.length) return "";
  const readingLine = viewTop + READING_LINE_OFFSET;
  let current = questions[0].id;
  for (const question of questions) {
    if (question.top <= readingLine) current = question.id;
    else break;
  }
  if (!atBottom) return current;
  for (const question of questions) {
    if (question.bottom > viewTop && question.top < viewBottom) current = question.id;
  }
  return current;
}

export function adjacentQuestionId(ids: readonly string[], current: string, step: number): string {
  if (!ids.length || !step) return "";
  let index = ids.indexOf(current);
  if (index < 0) index = step > 0 ? -1 : 0;
  const next = index + Math.sign(step);
  return next >= 0 && next < ids.length ? ids[next] : "";
}

export function owningQuestionId(
  messages: readonly { id: string; role: string }[],
  messageId: string,
): string {
  const index = messages.findIndex(message => message.id === messageId);
  for (let i = index; i >= 0; i--) {
    if (messages[i].role === "user") return messages[i].id;
  }
  return "";
}
