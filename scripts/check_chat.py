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
            for width, height in [(390, 844), (1366, 900)]:
                wd("/goog/cdp/execute", {"cmd": "Emulation.setDeviceMetricsOverride", "params": {
                    "width": width, "height": height, "deviceScaleFactor": 1, "mobile": width < 600}})
                wd("/url", {"url": url})
                wait("""const el = document.querySelector('textarea[aria-label="Objective composer"]')
                    return el && el.offsetWidth && el.getBoundingClientRect().bottom <= innerHeight
                      && document.documentElement.scrollWidth <= innerWidth""")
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
                print(f"PASS {width}px automatic text skill without opening the picker")
                new_chat()
                wait("return !!document.querySelector('main')?.innerText.includes('What would you like to work on?')")
                if width < 600:
                    wait("""return ![...document.querySelectorAll('nav[aria-label="Primary navigation"]')].some(x => x.offsetWidth)""")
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
