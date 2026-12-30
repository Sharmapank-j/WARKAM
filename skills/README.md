# WARKAM skills

The built-in catalogue contains 50 model guides. Each guide describes a specific task and how to check or hand off its result. The [catalogue](../crates/warkam-kernel/src/skills/catalog.rs) is compiled into the application. Its metadata and instructions occupy a small fixed amount of binary space.

## Use a skill

With a language model ready, send a message normally. WARKAM automatically applies matching guides. For example, “My app keeps crashing” selects debugging and test design when space permits. Select the skills below a reply to inspect the plan in Observer. To override Auto for one message, open **Skills** and choose **Off**, a bundle or up to four guides. For example, **Fix a bug** combines code review, debugging and test design. Supply the code and observed failure in the message. **Study from images** requires an image and a vision-capable provider.

The Observer's execution trace lists the plan, the instruction size for synthesis and any limit that applied. A plan records intended guidance. It does not certify the result or grant access to any tool.

```sh
warkam skills
warkam run "Compare these proposals" --skills compare,critique
warkam run "Explain this term" --skills off
```

The HTTP API returns IDs, names and stages at `GET /api/skills`. On `POST /api/tasks`, omit `skills` for Auto, use `[]` for Off, or pass unique IDs. Duplicate, unknown and excessive IDs return HTTP 400. Read `skills` from `GET /api/tasks/{id}/trace` after the planning event.

```json
{
  "objective": "Review this code and write tests for the empty list case.",
  "skills": ["code-review", "debug", "test-design"],
  "max_inference_calls": 1
}
```

## How orchestration works

- Auto checks skill names, English phrases and combinations of actions and subjects in the first 4,096 characters of the current objective, stopping at the chat attachment marker. It skips chat history and retrieved documents. Image inputs suggest transcription for reading tasks or visual interpretation otherwise. Explicit phrase matches rank above inferred skills and optional companion checks. Manual order determines priority when capacity is limited.
- The runtime admits up to four guides on balanced and high-capacity profiles, two on constrained devices and one on critical devices. It stops before the next guide would exceed remaining prompt space. Empty matches, policy blocks and deterministic routing add zero guide bytes.
- Admitted guides run in Plan → Analyze → Create → Verify order, preserving priority within each stage. When the existing reviewer budget allows, each review slot gets one distinct guide as its focus. The final model receives the ordered guidance and any provisional reviewer notes. A one-call task combines all admitted steps in one prompt.
- Each request owns its plan and prompt. Completion, cancellation and error paths drop those allocations. No skill starts an idle worker, downloads weights or reserves a model. The underlying provider controls model residency. Event records retain selection metadata.
- These instructions do not install plugins, execute code, fetch sources or authorize device actions. Professional drafts require appropriate human review. The learned experience registry remains separate and has no automatic activation path.

## Coding workflows

| Request | Automatic guides when space permits |
| --- | --- |
| Upgrade the full codebase | Code review, refactoring, test design |
| Build a responsive React component | Code generation, UI and UX design, test design, accessibility review |
| My build failed | Debugging, test design |
| Write a Rust parser without unit tests | Code generation |

Only task instructions participate in matching. Text in attachments stays out of skill selection. Use an explicit file layout for multi-file output. In Studio, **Review code**, **Fix issues** and **Write tests** prepare a draft without sending it. Run the proposed project tests independently. The [300 routing cases](../crates/warkam-kernel/tests/skill-routing.tsv) evaluate guide selection, not model accuracy.

## Catalogue by stage

### Plan

| Skill | ID |
| --- | --- |
| Task breakdown | `decompose` |
| Project planning | `roadmap` |
| Requirements analysis | `requirements` |
| Creative ideation | `ideation` |
| Research design | `research-plan` |
| System architecture | `architecture` |
| Workflow automation | `workflow` |
| Hardware and model fit | `resource-plan` |

### Analyze

| Skill | ID |
| --- | --- |
| Root cause analysis | `root-cause` |
| Option comparison | `compare` |
| Cross-domain synthesis | `synthesis` |
| Literature review | `literature` |
| Hypothesis generation | `hypotheses` |
| Structured extraction | `extract` |
| Image transcription | `ocr` |
| Visual interpretation | `visual` |
| Data analysis | `data` |
| Financial modeling | `finance` |
| Contract review | `legal` |
| Code review | `code-review` |
| Debugging | `debug` |
| Knowledge organization | `knowledge` |

### Create

| Skill | ID |
| --- | --- |
| Summarization | `summary` |
| Report writing | `report` |
| Email drafting | `email` |
| Translation | `translation` |
| Presentation design | `slides` |
| Spreadsheet design | `spreadsheet` |
| Data visualization | `charts` |
| Code generation | `coding` |
| Refactoring | `refactor` |
| API design | `api-design` |
| UI and UX design | `ui-design` |
| Adaptive tutoring | `tutoring` |
| Quiz and flashcards | `quiz` |
| Clinical documentation | `clinical-notes` |
| Study notes | `study-notes` |
| Editing and rewriting | `rewrite` |

### Verify

| Skill | ID |
| --- | --- |
| Evidence verification | `fact-check` |
| Test design | `test-design` |
| Defensive security review | `security` |
| Privacy review | `privacy` |
| Risk assessment | `risk` |
| Calculation checks | `math-check` |
| Performance review | `performance` |
| Accessibility review | `accessibility` |
| Release readiness | `release` |
| Independent critique | `critique` |
| Completeness audit | `completeness` |
| Consistency checks | `consistency` |
