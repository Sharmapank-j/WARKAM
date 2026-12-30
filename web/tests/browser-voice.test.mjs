import assert from "node:assert/strict";
import test from "node:test";

const { parseChatBrowserIntent, routeBrowserCommand } = await import("../src/lib/browserIntent.ts");
const { sanitizeForSpeech } = await import("../src/lib/voice.ts");
const { numericArgs, parseSlideDeckJson } = await import("../src/lib/previewHelpers.ts");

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

test("only direct affirmative browser commands can use a session grant", () => {
  for (const open of [true, false]) for (const allowed of [true, false]) {
    const calls = [];
    for (const text of ["Do not open GitHub", "Please do not close browser", "Don’t open YouTube",
      "Do not go back", "Never scroll down", "open github but do not search", "open youtube mat karo",
      "Explain how to open GitHub", "I like the back button", "This is a scroll bar", "Do not refresh"]) {
      const route = routeBrowserCommand(text, open, allowed);
      if (route?.execute) calls.push(route.intent);
      assert.equal(route, null, text);
    }
    assert.deepEqual(calls, []);
    assert.equal(routeBrowserCommand("Please open GitHub", open, allowed)?.execute, open && allowed);
  }
});

test("sandbox arguments must match the chosen numeric signature", () => {
  assert.deepEqual(numericArgs("[1,2]", ["i32","i32"]), [1,2]);
  assert.deepEqual(numericArgs("[]", []), []);
  for (const args of ["[1,2,3]", "[1]", "[1,2.5]", "[1,null]", "[1,2147483648]", "[1,1e500]"]) {
    assert.throws(() => numericArgs(args, ["i32","i32"]));
  }
});

test("parseSlideDeckJson parses valid and control-char multiline slide decks", () => {
  const raw = '[{"title":"Slide 1","bullets":"line a\nline b"},{"title":"Slide 2","bullets":["c","d"]}]';
  const deck = parseSlideDeckJson(raw);
  assert.equal(deck?.normalizedControlChars, true);
  assert.equal(deck?.slides.length, 2);
  assert.deepEqual(deck?.slides[0].bullets, ["line a", "line b"]);
  assert.equal(parseSlideDeckJson('{"not":"array"}'), null);
});

const { buildPreviewDoc, previewKind, previewLog, previewPolicy } = await import("../src/lib/livePreview.ts");

test("live preview defaults to static output and limits console messages", () => {
  assert.equal(previewKind("xml", "<svg />"), "svg");
  assert.equal(previewKind("rust", "fn main(){}"), null);
  assert.match(previewPolicy(false), /script-src 'none'/);
  for (const interactive of [true, false]) {
    const policy = previewPolicy(interactive);
    for (const key of ["default-src", "base-uri", "form-action", "connect-src", "frame-src", "worker-src"]) {
      assert.ok(policy.includes(key + " 'none'"));
    }
  }
  assert.ok(!buildPreviewDoc("js","console.log(123)",false).includes("console.log(123)"));
  assert.ok(buildPreviewDoc("js","console.log(123)",true).includes("console.log(123)"));
  assert.equal(previewLog({type:"action",message:"do something"}), null);
  assert.equal(previewLog({type:"wk-preview-log",level:"error",message:"x".repeat(2000)}).message.length, 1000);
});
