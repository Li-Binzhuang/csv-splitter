// Theme preference: explicit wins, system follows matchMedia, garbage is system.
import test from "node:test";
import assert from "node:assert/strict";
import { parseTheme, resolveTheme } from "../src/lib/theme.ts";

test("explicit preferences ignore the system", () => {
  assert.equal(resolveTheme("light", true), "light");
  assert.equal(resolveTheme("dark", false), "dark");
});

test("system follows matchMedia", () => {
  assert.equal(resolveTheme("system", true), "dark");
  assert.equal(resolveTheme("system", false), "light");
});

test("parsing only accepts the three known values", () => {
  assert.equal(parseTheme("light"), "light");
  assert.equal(parseTheme("dark"), "dark");
  assert.equal(parseTheme("system"), "system");
  assert.equal(parseTheme("Light"), "system", "case matters");
  assert.equal(parseTheme("blue"), "system");
  assert.equal(parseTheme(null), "system");
  assert.equal(parseTheme(""), "system");
});
