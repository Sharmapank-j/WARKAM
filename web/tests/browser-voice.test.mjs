import assert from "node:assert/strict";
import test from "node:test";

const { parseChatBrowserIntent } = await import("../src/lib/browserIntent.ts");
const { sanitizeForSpeech } = await import("../src/lib/voice.ts");

test("browser launch commands request navigation without hijacking general questions", () => {
  const yt = parseChatBrowserIntent("open youtube", false);
  assert.equal(yt?.kind, "navigate");
  assert.equal(yt?.url, "https://www.youtube.com");

  const ytSearch = parseChatBrowserIntent("search youtube for rust programming", false);
  assert.equal(ytSearch?.kind, "navigate");
  assert.equal(
    ytSearch?.url,
    "https://www.youtube.com/results?search_query=rust%20programming"
  );

  const ytScroll = parseChatBrowserIntent("open youtube and scroll down", false);
  assert.equal(ytScroll?.kind, "navigate");
  assert.equal(ytScroll?.followUpScroll, "down");

  assert.equal(parseChatBrowserIntent("explain how youtube works", false), null);
  assert.equal(parseChatBrowserIntent("why is youtube popular?", true), null);
});

test("follow-up browser commands work when side-by-side panel is active", () => {
  assert.equal(parseChatBrowserIntent("scroll down", false), null);
  assert.deepEqual(parseChatBrowserIntent("scroll down", true)?.direction, "down");
  assert.deepEqual(parseChatBrowserIntent("hover [3]", true)?.ref, 3);
  assert.deepEqual(parseChatBrowserIntent("click 5", true)?.ref, 5);
  assert.equal(parseChatBrowserIntent("search lofi beats", true)?.kind, "search");
  assert.equal(parseChatBrowserIntent("go back", true)?.kind, "nav_history");
  assert.equal(parseChatBrowserIntent("read this page", true)?.kind, "read_page");
  assert.equal(parseChatBrowserIntent("go fullscreen", true)?.enabled, true);
  assert.equal(parseChatBrowserIntent("exit fullscreen", true)?.enabled, false);
  assert.deepEqual(parseChatBrowserIntent("press f", true)?.key, "f");
  assert.deepEqual(parseChatBrowserIntent("press m", true)?.key, "m");
  assert.deepEqual(parseChatBrowserIntent("press k", true)?.key, "k");
  assert.deepEqual(parseChatBrowserIntent("mute", true)?.key, "m");
  assert.deepEqual(parseChatBrowserIntent("pause video", true)?.key, "k");
  assert.deepEqual(parseChatBrowserIntent("player fullscreen", true)?.key, "f");
  assert.equal(parseChatBrowserIntent("close browser", true)?.kind, "stop");
});

test("sanitizeForSpeech strips code blocks, diagrams, HTML/SVG tags, markdown, and URLs cleanly", () => {
  const out = sanitizeForSpeech(
    "Opened **YouTube** (`https://www.youtube.com`).\n```js\nconsole.log(1)\n```\n```svg\n<svg><circle/></svg>\n```\n```mindmap\nroot\n  branch\n```\n```actions\n- do thing\n```\n<style>.a{color:red}</style><script>alert(1)</script><p>Done!</p>"
  );
  assert.equal(out.includes("console.log"), false);
  assert.equal(out.includes("circle"), false);
  assert.equal(out.includes("color:red"), false);
  assert.equal(out.includes("alert(1)"), false);
  assert.equal(out.includes("<p>"), false);
  assert.equal(out.includes("**"), false);
  assert.equal(out.includes("https://"), false);
  assert.ok(out.includes("Graphic omitted"));
  assert.ok(out.includes("Diagram omitted"));
  assert.ok(out.includes("Action checklist omitted"));
  assert.ok(out.includes("YouTube") && out.includes("Done!"));

  const unclosed = sanitizeForSpeech("Here is code:\n```python\nprint('secret_truncated')");
  assert.equal(unclosed.includes("secret_truncated"), false);
  assert.ok(unclosed.includes("Code block omitted"));

  const long = sanitizeForSpeech("word ".repeat(500));
  assert.ok(long.length <= 1601);
  assert.ok(long.endsWith("…"));
});
