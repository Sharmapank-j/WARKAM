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
                wait("const el = document.querySelector('.wk-model'); if (!el) return false; el.click(); return true")
                button("Load and test")
                button("Open chat")
                wait("return !!document.querySelector('textarea')")
                el = wd("/element", {"using": "css selector", "value": 'textarea[aria-label="Objective composer"]'})
                wd("/element/" + next(iter(el.values())) + "/value", {"text": "Explain typography\ue007"})
                wait("return document.querySelector('.wk-answer')?.innerText.includes('fixture reply')")
                button("New chat")
                wait("return document.body.innerText.includes('What can I help with?')")
                if width > 1000:
                    button("Explain typography")
                    wait("return document.querySelector('.wk-answer')?.innerText.includes('fixture reply')")
                    button("New chat")
                    wd("/refresh", {})
                    button("Saved chats")
                    button("Explain typography")
                    wait("return document.querySelector('.wk-answer')?.innerText.includes('fixture reply')")
                    print("PASS restored saved conversation after browser refresh")
                print(f"PASS {width}px model setup, chat, new conversation")
        finally:
            driver.terminate()
