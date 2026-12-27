import { appendFileSync } from "node:fs";
import { afterEach, beforeEach } from "node:test";

const file = process.env.ROOT_TEST_PROGRESS;
if (file && process.env.NODE_TEST_CONTEXT) {
  const note = (what) => (t) => appendFileSync(file, `${JSON.stringify({ [what]: t.name })}\n`);
  beforeEach(note("started"));
  afterEach(note("finished"));
}
