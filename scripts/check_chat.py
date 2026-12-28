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
                el = wd("/element", {"using": "css selector", "value": 'textarea[aria-label="Objective composer"]'})
                wd("/element/" + next(iter(el.values())) + "/value", {"text": "Explain typography\ue007"})
                wait("return !!document.querySelector('main')?.innerText.includes('fixture reply')")
                new_chat()
                wait("return !!document.querySelector('main')?.innerText.includes('What would you like to work on?')")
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
