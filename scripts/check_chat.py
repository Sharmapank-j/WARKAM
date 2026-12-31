"""ChromeDriver smoke test against the production UI and local runtime fixture."""
import base64
import json
from pathlib import Path
import subprocess
import time
from urllib.request import urlopen, Request


def check_chat(url):
    with subprocess.Popen(["chromedriver", "--port=9515"]) as driver:
        session = ""

        def wd(path, body=None):
            req = Request("http://127.0.0.1:9515" + session + path,
                          None if body is None else json.dumps(body).encode(),
                          {"Content-Type": "application/json"})
            with urlopen(req, timeout=30) as response:
                return json.load(response)["value"]

        def wait(script):
            for _ in range(100):
                if wd("/execute/sync", {"script": script, "args": []}):
                    return
                time.sleep(.1)
            raise AssertionError(script)

        def button(label):
            wait(f"""const el = [...document.querySelectorAll('button')].find(
              x => x.offsetWidth && !x.disabled && x.innerText.includes('{label}'))
              if (!el) return false
              el.click()
              return true""")

        def open_nav_if_closed():
            wd("/execute/sync", {"script": """
              if ([...document.querySelectorAll('nav[aria-label="Primary navigation"]')].some(x => x.offsetWidth)) return;
              const menu = [...document.querySelectorAll('button[aria-label="Open navigation menu"]')].find(x => x.offsetWidth);
              if (menu) menu.click();
            """, "args": []})

        def open_view(label):
            open_nav_if_closed()
            wait(f"""const nav = [...document.querySelectorAll('nav[aria-label="Primary navigation"]')].find(x => x.offsetWidth);
              if (!nav) return false;
              const target = [...nav.querySelectorAll('button[aria-label="{label}"]')].find(x => x.offsetWidth);
              if (target) {{ target.click(); return true; }}
              const more = [...nav.querySelectorAll('button')].find(x => x.offsetWidth && x.innerText.includes('More'));
              if (more && more.getAttribute('aria-expanded') === 'false') more.click();
              return false;""")

        def new_chat():
            open_nav_if_closed()
            wait("""const el = [...document.querySelectorAll('button[aria-label="New chat"]')].find(x => x.offsetWidth);
              if (!el) return false;
              el.click();
              return true""")

        def check_phone():
            def size(width, height):
                wd("/goog/cdp/execute", {"cmd": "Emulation.setDeviceMetricsOverride", "params": {
                    "width": width, "height": height, "deviceScaleFactor": 1, "mobile": True}})

            def back():
                assert wd("/execute/sync", {"args": [], "script":
                    "return !window.dispatchEvent(new Event('warkam:back', {cancelable:true}))"})

            size(360, 720)
            wd("/url", {"url": url})
            wait("""return document.querySelector('.wk-shortcuts button')?.offsetWidth &&
                !document.querySelector('[aria-label="Choose skills"]')?.disabled""")
            for width, height in [(320, 568), (360, 720), (390, 330), (720, 330), (412, 810)]:
                size(width, height)
                wait("""const buttons = ['Attach file', 'Choose skills', 'More tools and response settings', 'Send objective']
                      .map(label => document.querySelector('button[aria-label="' + label + '"]')?.getBoundingClientRect());
                    const header = document.querySelector('.wk-load-model')?.getBoundingClientRect();
                    const toolbar = document.querySelector('.wk-toolbar');
                    return header && header.height >= 44 && header.right <= innerWidth
                      && toolbar && toolbar.scrollWidth <= toolbar.clientWidth + 1
                      && buttons.every(b => b && b.width >= 44 && b.height >= 44 && b.left >= 0
                        && b.right <= innerWidth && b.bottom <= innerHeight && Math.abs(b.top - buttons[0].top) < 2)
                      && document.querySelector('main').scrollWidth <= innerWidth""")
                if width in (320, 360, 390):
                    Path(f"ci-artifacts/compose-{width}-{height}.png").write_bytes(base64.b64decode(wd("/screenshot")))
            print("PASS phone toolbar, small-screen and keyboard-height viewports")
            wait("""const b = document.querySelector('button[aria-label="Attach file"]');
                if (!b) return false; b.click(); return true""")
            wait("""const d = document.querySelector('[role="dialog"]');
                return d && d.innerText.includes("Choose video frames") && d.scrollWidth <= d.clientWidth""")
            Path("ci-artifacts/attachment-menu.png").write_bytes(base64.b64decode(wd("/screenshot")))
            wait("""const b = document.querySelector('button[aria-label="Close dialog"]');
                if (!b) return false; b.click(); return true""")
            wait("""return !document.querySelector('[role="dialog"]')""")
            button("Study")
            wait("""return document.querySelector('textarea')?.value.startsWith('Explain this step by step')""")
            wait("""const more = document.querySelector('[aria-label="More tools and response settings"]');
                if (!more) return false;
                more.click(); return true""")
            wait("""return !!document.querySelector('[role="dialog"] #provider-route')""")
            wait("""const depth = document.querySelectorAll('.wk-depth button');
                if (depth.length !== 5) return false;
                depth[3].click(); return true""")
            wait("""return document.querySelector('.wk-depth [aria-pressed=true]')?.textContent === 'deep'""")
            control = wd("/element", {"using": "css selector", "value": '[role="switch"][aria-label="BLOOD peer feedback"]'})
            action = "/element/" + next(iter(control.values())) + "/value"
            wd(action, {"text": "\ue00d"})
            wait("""return document.querySelector('[aria-label="BLOOD peer feedback"]')?.getAttribute('aria-checked') === 'false'""")
            wd(action, {"text": "\ue00d"})
            wait("""const panel = document.querySelector('.wk-tools-panel');
                return panel && panel.querySelector('[aria-label="BLOOD peer feedback"]')?.getAttribute('aria-checked') === 'true'
                  && panel.scrollWidth <= panel.clientWidth && [...panel.querySelectorAll('[role=switch]')].every(
                    b => b.offsetHeight >= 44 && b.offsetWidth >= 44 && b.getAttribute('aria-label'))""")
            wait("""const s = document.querySelector('select[aria-label="Appearance"]');
                if (!s) return false; s.value = 'light';
                s.dispatchEvent(new Event('change', {bubbles:true})); s.closest('.wk-response-options').scrollTop = 0; return true""")
            wait("""return document.documentElement.dataset.theme === 'light'""")
            time.sleep(.3)
            wait("""const done = document.querySelector('.wk-controls-done');
                const rect = done?.getBoundingClientRect();
                return rect && rect.bottom <= innerHeight && done.contains(document.elementFromPoint(rect.x + 30, rect.y + 20))""")
            Path("ci-artifacts/controls-light.png").write_bytes(base64.b64decode(wd("/screenshot")))
            wait("""const depth = document.querySelectorAll('.wk-depth button');
                depth[2].click(); return true""")
            back()
            wait("""return !document.querySelector('[role="dialog"]') &&
                document.querySelector('textarea')?.value.startsWith('Explain this step by step')""")
            Path("ci-artifacts/chat-light.png").write_bytes(base64.b64decode(wd("/screenshot")))
            wait("""const more = document.querySelector('[aria-label="More tools and response settings"]');
                if (!more) return false; more.click(); return true""")
            wait("""const s = document.querySelector('select[aria-label="Appearance"]');
                if (!s) return false; s.value = 'dark';
                s.dispatchEvent(new Event('change', {bubbles:true})); return true""")
            wait("""return document.documentElement.dataset.theme === 'dark'""")
            print("PASS keyboard-operated BLOOD switch, depth, appearance and draft preservation")
            back()
            wait("""return !document.querySelector('[role="dialog"]')""")
            open_nav_if_closed()
            wait("""return !!document.querySelector('.wk-drawer')""")
            back()
            wait("""return !document.querySelector('.wk-drawer')""")
            button("Manage models")
            wait("""return !!document.querySelector('main .wk-load-model')""")
            for width in (320, 390):
                size(width, 720)
                wait("""const files = document.querySelector('.wk-model-files');
                      const field = document.querySelector('[aria-label="Local GGUF file"]');
                      const del = document.querySelector('[aria-label="Delete model file"]');
                      return field && del && field.clientWidth >= innerWidth * 0.60 &&
                        files.scrollWidth <= files.clientWidth && del.getBoundingClientRect().top >= field.getBoundingClientRect().bottom;""")
            wd("/execute/sync", {"args": [], "script": """
                const dt = new DataTransfer();
                dt.items.add(new File(['GGUF'], 'sample-file-selected-for-import.gguf'));
                const input = document.querySelector('main input[accept=".gguf"]');
                input.files = dt.files;
                input.dispatchEvent(new Event('change', {bubbles:true}));
            """})
            wait("""const box = document.querySelector('.wk-staged');
                return box && box.innerText.includes('Import GGUF') && box.scrollWidth <= box.clientWidth;""")
            Path("ci-artifacts/import-390.png").write_bytes(base64.b64decode(wd("/screenshot")))
            wd("/execute/sync", {"args": [], "script": """
                document.querySelector('[aria-label="Discard selection"]').click()
            """})
            wait("return !document.querySelector('.wk-staged')")
            print("PASS readable model selector and staged GGUF import with discard")
            back()
            wait("""return document.querySelector('textarea')?.value.startsWith('Explain this step by step')""")
            wait("""const btn = document.querySelector('[aria-label="Start new chat"]');
                if (!btn || btn.disabled) return false;
                btn.click(); return true""")
            wait("""return document.querySelector('textarea')?.value === '' &&
                !Object.values(localStorage).some(value => value.includes("Explain this step by step and quiz me"))""")
            print("PASS Back, draft restoration, new-chat reset and no draft persistence")

        try:
            for _ in range(60):
                try:
                    if wd("/status")["ready"]:
                        break
                except OSError:
                    time.sleep(.1)
            options = {"browserName": "chrome", "goog:chromeOptions":
                       {"args": ["--headless", "--disable-dev-shm-usage", "--disable-background-networking"]}}
            session = "/session/" + wd("/session", {"capabilities": {"alwaysMatch": options}})["sessionId"]
            check_phone()
            for width, height in [(390, 844), (1366, 900)]:
                wd("/goog/cdp/execute", {"cmd": "Emulation.setDeviceMetricsOverride", "params": {
                    "width": width, "height": height, "deviceScaleFactor": 1, "mobile": width < 600}})
                wd("/url", {"url": url})
                wait("""const el = document.querySelector('textarea[aria-label="Objective composer"]')
                    return el && el.offsetWidth && el.getBoundingClientRect().bottom <= innerHeight
                      && document.documentElement.scrollWidth <= innerWidth""")
                wait("""return !document.querySelector('[aria-label="Choose skills"]')?.disabled""")
                time.sleep(.3)  # Capture the settled greeting and toolbar.
                Path(f"ci-artifacts/chat-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                wait("""return [...document.querySelectorAll("button")].some(x => x.offsetWidth && x.innerText.includes("Load model file"))""")
                open_view("Models")
                wait("""return document.querySelector('input[accept=".gguf"]') &&
                    document.querySelector('a[download][href*="/api/models/download/"]') &&
                    document.querySelector('main').innerText.includes('PocketNPU') &&
                    document.querySelector('main').innerText.includes('llama.cpp') &&
                    document.documentElement.scrollWidth <= innerWidth""")
                Path(f"ci-artifacts/models-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                button("Load and test")
                button("Open chat")
                wait("return !!document.querySelector('textarea')")
                button("Skills")
                button("Fix a bug")
                wait("""const dialog = document.querySelector('[role="dialog"]');
                     if (!dialog || !dialog.querySelector('[aria-label="Remove Debugging"]')) return false;
                     const rect = dialog.getBoundingClientRect();
                     const done = [...dialog.querySelectorAll('button')].find(b => b.innerText === 'Done');
                     if (!done) return false;
                     const {x, y, width, height} = done.getBoundingClientRect();
                     return rect.left >= 0 && rect.top >= 0 && rect.right <= innerWidth &&
                        rect.bottom <= innerHeight && dialog.scrollWidth <= dialog.clientWidth &&
                        done.contains(document.elementFromPoint(x + width / 2, y + height / 2))""")
                time.sleep(.25)
                Path(f"ci-artifacts/skills-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                done = wd("/element", {"using": "xpath", "value": "//button[normalize-space(.)='Done']"})
                wd("/element/" + next(iter(done.values())) + "/click", {})
                wait("""return document.querySelector('[aria-label="Choose skills"]').innerText.includes('3')""")
                el = wd("/element", {"using": "css selector", "value": 'textarea[aria-label="Objective composer"]'})
                wd("/element/" + next(iter(el.values())) + "/value", {"text": "Explain typography\ue007"})
                wait("return !!document.querySelector('main')?.innerText.includes('fixture reply')")
                wait("""return document.querySelector('[aria-label="Choose skills"]').innerText.includes('Auto')""")
                new_chat()
                wait("return !!document.querySelector('main')?.innerText.includes('What would you like to work on?')")
                el = wd("/element", {"using": "css selector", "value": 'textarea[aria-label="Objective composer"]'})
                wd("/element/" + next(iter(el.values())) + "/value", {"text": "My app keeps crashing\ue007"})
                wait("""return document.querySelector('button[aria-label="Applied skills"]')
                     ?.innerText.includes('Debugging')""")
                wait("""const paragraph = document.querySelector('.wk-answer .wk-prose p');
                    return paragraph && parseFloat(getComputedStyle(paragraph).fontSize) >= (innerWidth < 600 ? 16 : 15)""")
                wait("""const more = document.querySelector('.wk-reply-extra summary');
                    if (!more) return false; more.click(); return true""")
                wait("""return document.querySelector('.wk-reply-extra[open]')?.innerText.includes('Checklist')
                     && document.documentElement.scrollWidth <= innerWidth""")
                Path(f"ci-artifacts/conversation-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                print(f"PASS {width}px automatic text skill without opening the picker")
                new_chat()
                wait("return !!document.querySelector('main')?.innerText.includes('What would you like to work on?')")
                if width < 600:
                    wait("""return ![...document.querySelectorAll('nav[aria-label="Primary navigation"]')].some(x => x.offsetWidth)""")
                    wd("/execute/sync", {"args":[], "script":"""
                      const canvas = document.createElement('canvas');
                      canvas.width = 320; canvas.height = 180;
                      const ctx = canvas.getContext('2d');
                      const media = canvas.captureStream(12);
                      const recorder = new MediaRecorder(media, {mimeType:'video/webm;codecs=vp8'});
                      const chunks = [];
                      recorder.ondataavailable = e => chunks.push(e.data);
                      recorder.onstop = () => {
                        media.getTracks().forEach(t => t.stop());
                        const input = document.querySelector('input[aria-label="Choose local video"]');
                        const dt = new DataTransfer();
                        dt.items.add(new File(chunks, "local.webm", {type:"video/webm"}));
                        input.files = dt.files;
                        input.dispatchEvent(new Event('change', {bubbles:true}));
                      };
                      recorder.start();
                      let n = 0;
                      const timer = setInterval(() => {
                        ctx.fillStyle = '#1e3762'; ctx.fillRect(0,0,320,180);
                        ctx.fillStyle = '#95ddcc'; ctx.fillRect(18 + n,30,90,4);
                        ctx.fillStyle = '#fff'; ctx.font = 'bold 20px sans-serif';
                        ctx.fillText('Local video', 18, 72);
                        ctx.font = '14px sans-serif'; ctx.fillText('Frame ' + (++n), 18, 100);
                        if (n === 10) { clearInterval(timer); recorder.stop(); }
                      }, 90);
                    """})
                    button("Add frame")
                    wait("""return document.querySelector('[role="dialog"]')?.innerText.includes('1 of 3 images')""")
                    Path("ci-artifacts/video-frame.png").write_bytes(base64.b64decode(wd("/screenshot")))
                    button("Done")
                    wait("""const img = document.querySelector('img[alt^="frame-"]');
                        return img && img.src.startsWith('data:image/jpeg') && !document.querySelector('video[aria-label="Local video preview"]')""")
                    print("PASS local WebM decoding and still-frame selection before submission")
                    wd("/execute/sync", {"args":[], "script":"""
                      const c = document.createElement('canvas');
                      c.width = 64; c.height = 32;
                      c.getContext('2d').fillRect(0,0,64,32);
                      c.toBlob(blob => {
                        const input = document.querySelector('input[aria-label="Attach images or text"]');
                        const dt = new DataTransfer();
                        dt.items.add(new File([blob],"example.png",{type:"image/png"}));
                        input.files = dt.files;
                        input.dispatchEvent(new Event('change',{bubbles:true}));
                      });
                    """})
                    wait("""const send = document.querySelector('button[aria-label="Send objective"]');
                        if (!send || send.disabled || !document.querySelector('img[alt="example.png"]')) return false;
                        send.click(); return true""")
                    wait("""return document.querySelector('[data-live-answer]')?.textContent === 'Visible Δ'""")
                    Path(f"ci-artifacts/vision-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                    wait("""return !document.querySelector('[data-live-answer]') && document.querySelector('main').innerText.includes('Visible Δ final')""")
                    wait("""return document.querySelector('button[aria-label="Applied skills"]')
                         ?.innerText.includes('Visual interpretation')""")
                    print("PASS automatic image skill without opening the picker")
                    print("PASS mobile image input and live partial answer rendered before final response")
                    new_chat()
                wait("""return !!document.querySelector('textarea[aria-label="Objective composer"]')""")
                el = wd("/element", {"using":"css selector", "value":'textarea[aria-label="Objective composer"]'})
                wd("/element/" + next(iter(el.values())) + "/value", {"text":"preview-fixture\ue007"})
                wait("""const f = document.querySelector('[data-live-answer] iframe');
                    return f && f.getAttribute('sandbox') === '' && f.srcdoc.includes('Sandbox demo')""")
                wait("""const f = document.querySelector('.wk-live-preview iframe');
                    return !document.querySelector('[data-live-answer]') && f &&
                      !f.srcdoc.includes('preview-ready') && !f.sandbox.length && !f.contentDocument""")
                button("Run JS")
                wait("""const f = document.querySelector('.wk-live-preview iframe');
                    return f && f.sandbox.length === 1 && f.sandbox.contains('allow-scripts')
                      && !f.contentDocument && document.querySelector('.wk-preview-log')?.innerText.includes('preview-ready')""")
                wait("""const b = document.querySelector('button[aria-label="Phone preview"]');
                    if (!b) return false; b.click(); return true""")
                wait("""const f = document.querySelector('.wk-live-preview iframe');
                    return f && f.offsetWidth === 390 && document.documentElement.scrollWidth <= innerWidth""")
                Path(f"ci-artifacts/preview-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                frame = wd("/element", {"using": "css selector", "value": ".wk-live-preview iframe"})
                wd("/frame", {"id": frame})
                try:
                    wait("""const b = document.querySelector('#add');
                        if (!b) return false; b.click(); return document.querySelector('#count').textContent === '1'""")
                finally:
                    wd("/frame", {"id": None})
                wait("""return document.querySelector('.wk-preview-log')?.innerText.includes('count 1')""")
                button("Stop JS")
                wait("""const f = document.querySelector('.wk-live-preview iframe');
                    return f && !f.sandbox.length && !document.querySelector('.wk-preview-log')""")
                print(f"PASS {width}px streaming preview, explicit execution, console, phone layout and stop")
                wait("""const b = document.querySelector('button[aria-label="Open in Studio editor"]');
                    if (!b) return false; b.click(); return true""")
                wait("""const f = document.querySelector('.wk-live-preview.is-studio iframe');
                    return f && f.srcdoc.includes('Sandbox demo') && !f.sandbox.length &&
                        document.querySelector('.monaco-editor')""")
                button("Check Code")
                wait("""return document.querySelector("main").innerText.includes("No static warnings")""")
                button("Run JS")
                wait("""return document.querySelector('.wk-preview-log')?.innerText.includes('preview-ready')""")
                wait("""const s = document.querySelector('select[aria-label="Load starter template"]');
                    if (!s) return false; s.value = 'landing';
                    s.dispatchEvent(new Event('change', {bubbles:true})); return true""")
                wait("""const f = document.querySelector('.wk-live-preview.is-studio iframe');
                    return f && f.srcdoc.includes('PulseFlow') && !f.sandbox.length &&
                      !document.querySelector('.wk-preview-log') && !document.querySelector("main").innerText.includes("No static warnings")""")
                wait("""return document.documentElement.scrollWidth <= innerWidth &&
                    [...document.querySelectorAll('.wk-studio-requests button')].every(b => b.offsetHeight >= (innerWidth < 600 ? 40 : 32))""")
                Path(f"ci-artifacts/studio-{width}.png").write_bytes(base64.b64decode(wd("/screenshot")))
                button("Review code")
                wait("""return document.querySelector('textarea[aria-label="Objective composer"]')?.value.startsWith('Review this code')
                    && document.querySelector('button[aria-label="Remove index.html"]')""")
                print(f"PASS {width}px interactive counter, Studio transfer, revoked script approval and unsent review draft")
                new_chat()
                if width > 1000:
                    open_view("History")
                    button("Explain typography")
                    wait("return !!document.querySelector('main')?.innerText.includes('fixture reply')")
                    new_chat()
                    wd("/refresh", {})
                    open_view("History")
                    button("Explain typography")
                    wait("return !!document.querySelector('main')?.innerText.includes('fixture reply')")
                    print("PASS restored saved conversation after browser refresh")
                    open_view("Observer")
                    wait("""return !!document.querySelector('section[aria-label="Model call budget"]')""")
                    print("PASS task trace in Observer")
                    new_chat()
                    wait("""return !!document.querySelector('textarea[aria-label="Objective composer"]')""")
                    el = wd("/element", {"using":"css selector","value":'textarea[aria-label="Objective composer"]'})
                    wd("/element/" + next(iter(el.values())) + "/value", {"text": "slow-test-browser\ue007"})
                    wait("return !!document.querySelector('main')?.innerText.includes('Synthesis')")
                    wd("/refresh", {})
                    wait("""const stop = document.querySelector('button[aria-label="Stop task"]')
                        if (!stop || stop.disabled) return false
                        stop.click()
                        return true""")
                    wait("return !!document.querySelector('main')?.innerText.includes('Task stopped.')")
                    print("PASS reload while running, reattach and stop")
                print(f"PASS {width}px model setup, chat, new conversation")
        finally:
            driver.terminate()
