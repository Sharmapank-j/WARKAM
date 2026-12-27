# WARKAM local workspace preview

Use a trusted single-user device. The server binds to loopback. Other local processes can access the API. There is no user authentication, professional credential check, or encrypted project vault. Use synthetic material for evaluation.

## Launch a portable desktop build

Extract the inner platform ZIP from the matching Actions artifact. Run Start.cmd on Windows, Start.command on macOS or Start.sh on Linux. Keep the terminal open. Once the service announces that it is listening, visit http://127.0.0.1:8787 in your browser. Stop with Ctrl+C. The archives contain a native Rust executable and an offline web bundle. Signing, installation, updates and a native desktop window are still pending.

Windows launchers use %LOCALAPPDATA%\WARKAM for data. The Linux and macOS launchers use ~/.local/share/warkam. A manual server uses its --data-dir setting.

## Work across projects

Open Saved chats. Create a short project name with lowercase letters, digits or hyphens. Selecting a project reloads the client and discards unsent drafts. Named project data lives under projects/p-NAME within the server data directory. Each has a workspace folder. Tools in the default HTTP workspace now use the workspace folder inside the default data directory. The shared emergency stop applies across all projects.

Use Saved conversations to reopen a chat after a restart. This reconstructs successful turns from task records, including submitted attachment text. A new chat starts a new session. Removing an item from Recent only removes a shortcut. The task journal and audit history remain on disk. No retention policy is enforced. Do not enter secrets.

## Models and adaptation

* Under Models, test an installed local Ollama model. Select two distinct installed models and choose Use pair. For Deep or Maximum requests with two detected disciplines and enough local budget, the first and second reviews run sequentially before synthesis. The two models receive the same base context. Check the Observer event log for the actual calls. The reviewer pair and active model selection are runtime settings.
* For trusted local GGUF files, configure WARKAM_POCKETNPU_BIN to point to an installed compatible executable before starting the server. Place files in models under that project's data folder. Choose Rescan, select a file and choose Test GGUF. A basic header check and a short CLI inference must pass. No weights or PocketNPU executable ship with these builds. PocketNPU receives the prompt as a process argument. Other local users may be able to see it.
* Enable format learning in Evolution. After three repeated explicit selections with a unique leader, Auto requests that format. Undo, pause or clear the choice history there. The browser retains up to twelve format names per project and origin. Explicit choices take priority. Model weights and execution permissions stay unchanged.
* In Observer, open the task and inspect its output and evidence. Record the reviewer, decision and rationale. The local ledger retains the decision and proof reference. A stale proof is rejected. A review cannot authorize execution or change the model verdict. Use an independent, appropriately qualified professional for consequential decisions.

## Device checks

Run python scripts/check_android_device.py on a host with adb and one authorized ARM64 device running this debug build. This checks the running application and loopback endpoints without installing an APK or sending chat content. Follow mobile-ui-evaluation.md for hands-on checks including keyboard, rotation, stop and recovery. Desktop viewport simulations do not validate Android WebView or real model behavior.
