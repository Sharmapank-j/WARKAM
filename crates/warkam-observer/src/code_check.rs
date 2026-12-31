//! Pure-Rust, zero-execution static sanity and degeneration detector for model outputs.
//! Catches runaway token repetition loops, unclosed code fences, missing HTML closing tags,
//! and common Python pitfalls without ever executing untrusted model-generated code on the host.

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CodeCheckReport {
    pub ok: bool,
    pub repetition_detected: bool,
    pub unclosed_fence: bool,
    pub warnings: Vec<String>,
}

fn has_svg_rect_missing_size(lower_svg: &str) -> bool {
    let mut rest = lower_svg;
    while let Some(pos) = rest.find("<rect") {
        let after = &rest[pos + 5..];
        let next_ch = after.as_bytes().first().copied();
        if matches!(next_ch, Some(b' ' | b'\t' | b'\r' | b'\n' | b'/' | b'>')) {
            if let Some(end) = after.find('>') {
                let attrs = &after[..end];
                if !attrs.contains("width=") || !attrs.contains("height=") {
                    return true;
                }
                rest = &after[end + 1..];
                continue;
            }
        }
        rest = after;
    }
    false
}

fn extract_get_element_ids(lower_code: &str) -> Vec<String> {
    let mut ids = Vec::new();
    let needle = "getelementbyid(";
    let mut rest = lower_code;
    while let Some(pos) = rest.find(needle) {
        let after = rest[pos + needle.len()..].trim_start();
        if let Some(qb) = after
            .as_bytes()
            .first()
            .copied()
            .filter(|b| *b == b'\'' || *b == b'"')
        {
            let q = qb as char;
            let inner = &after[1..];
            if let Some(end) = inner.find(q) {
                let id = inner[..end].trim();
                let valid = !id.is_empty()
                    && id.len() <= 64
                    && id
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
                if valid && !ids.iter().any(|x| x == id) {
                    ids.push(id.to_string());
                }
            }
        }
        rest = &rest[pos + needle.len()..];
    }
    ids
}

fn extract_timer_handles(lower_code: &str) -> Vec<String> {
    let mut handles = Vec::new();
    for needle in ["clearinterval(", "cleartimeout("] {
        let mut rest = lower_code;
        while let Some(pos) = rest.find(needle) {
            let after = &rest[pos + needle.len()..];
            if let Some(end) = after.find(')') {
                let ident = after[..end].trim();
                let valid_ident = !ident.is_empty()
                    && ident
                        .chars()
                        .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '$')
                    && ident
                        .chars()
                        .next()
                        .is_some_and(|c| c.is_ascii_alphabetic() || c == '_' || c == '$');
                if valid_ident && !handles.iter().any(|h| h == ident) {
                    handles.push(ident.to_string());
                }
            }
            rest = &rest[pos + needle.len()..];
        }
    }
    handles
}

fn has_repetition_loop(text: &str) -> bool {
    let mut prev_line = "";
    let mut same_line_run = 1usize;
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.len() >= 12 {
            if trimmed == prev_line {
                same_line_run += 1;
                if same_line_run >= 5 {
                    return true;
                }
            } else {
                prev_line = trimmed;
                same_line_run = 1;
            }
        }
        // Catch intra-line selector/token loops like `.fa-circle .fa-circle .fa-circle ...`
        let tokens: Vec<&str> = trimmed.split_whitespace().collect();
        if tokens.len() >= 8 {
            let mut prev_tok = "";
            let mut tok_run = 1usize;
            for tok in tokens {
                if tok.len() >= 3 && tok == prev_tok {
                    tok_run += 1;
                    if tok_run >= 6 {
                        return true;
                    }
                } else {
                    prev_tok = tok;
                    tok_run = 1;
                }
            }
        }
    }
    false
}

fn extract_fenced_blocks(text: &str) -> Vec<(String, String, bool)> {
    let mut blocks = Vec::new();
    let mut in_fence = false;
    let mut lang = String::new();
    let mut body = String::new();
    for line in text.lines() {
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("```") {
            if !in_fence {
                in_fence = true;
                lang = rest
                    .split_whitespace()
                    .next()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                body.clear();
            } else {
                blocks.push((lang.clone(), body.clone(), true));
                in_fence = false;
                lang.clear();
                body.clear();
            }
        } else if in_fence {
            body.push_str(line);
            body.push('\n');
        }
    }
    if in_fence {
        blocks.push((lang, body, false));
    }
    blocks
}

/// A generated assertion is not a test run. Ignore examples inside fenced code.
pub fn claims_test_run(text: &str) -> bool {
    let mut in_code = false;
    text.lines().any(|line| {
        let line = line.trim();
        if line.starts_with("```") {
            in_code = !in_code;
            return false;
        }
        if in_code || line.starts_with('>') {
            return false;
        }
        let lower = line.to_ascii_lowercase();
        [
            "all tests passed",
            "tests passed successfully",
            "i ran the tests",
            "i ran cargo test",
            "i ran npm test",
            "verified by running",
            "test suite passed",
        ]
        .iter()
        .any(|phrase| lower.contains(phrase))
    })
}

pub fn inspect_generated_output(text: &str, is_code_task: bool) -> CodeCheckReport {
    inspect_requested_output(text, is_code_task, false)
}

pub fn inspect_requested_output(
    text: &str,
    is_code_task: bool,
    multi_file: bool,
) -> CodeCheckReport {
    let mut warnings = Vec::new();
    let lower_all = text.to_ascii_lowercase();
    if lower_all.contains("<untrusted_data") || lower_all.contains("</untrusted_data>") {
        warnings.push("Output leaked internal <untrusted_data> boundary markers.".into());
    }
    let repetition_detected = has_repetition_loop(text);
    if repetition_detected {
        warnings.push("Output hit a runaway repetition loop (repeated lines or tokens).".into());
    }

    let blocks = extract_fenced_blocks(text);
    let unclosed_fence = blocks.iter().any(|(_, _, closed)| !*closed);
    if unclosed_fence {
        warnings.push("Output contains an unclosed code fence (likely truncated).".into());
    }
    if is_code_task && blocks.is_empty() {
        warnings.push("Expected a complete fenced code block, but none was emitted.".into());
    }

    let html_blocks = blocks
        .iter()
        .filter(|(lang, code, _)| {
            lang == "html" && {
                let lc = code.to_ascii_lowercase();
                lc.contains("<style")
                    || lc.contains("<script")
                    || lc.contains("<!doctype")
                    || lc.contains("<html")
            }
        })
        .count();
    if is_code_task && !multi_file && html_blocks >= 2 {
        warnings.push(format!(
            "Emitted {html_blocks} separate HTML blocks instead of ONE self-contained runnable HTML file."
        ));
    }

    let json_blocks = blocks.iter().filter(|(lang, _, _)| lang == "json").count();
    if is_code_task && !multi_file && json_blocks >= 2 {
        warnings.push(format!(
            "Emitted {json_blocks} separate JSON blocks instead of ONE valid JSON document."
        ));
    }

    if is_code_task && claims_test_run(text) {
        warnings
            .push("Test execution claimed without a harness run. Label tests as suggested.".into());
    }
    for (index, (lang, code, _)) in blocks.iter().enumerate() {
        let lower_code = code.to_ascii_lowercase();
        let number = index + 1;
        if code.trim().is_empty() {
            warnings.push(format!("Block {number} is empty."));
        } else if lang == "json" {
            if let Err(error) = serde_json::from_str::<serde_json::Value>(code) {
                warnings.push(format!(
                    "Invalid JSON in block {number}, line {}, column {}.",
                    error.line(),
                    error.column()
                ));
            }
        }
        if is_code_task && !matches!(lang.as_str(), "text" | "md" | "markdown") {
            for (line, body) in lower_code.lines().enumerate() {
                let body = body.trim();
                if body.starts_with("// todo")
                    || body.starts_with("# todo")
                    || body.contains("todo!(")
                    || body.contains("unimplemented!(")
                    || body.starts_with("raise notimplementederror")
                    || body == "..."
                    || body == "// rest of code"
                {
                    warnings.push(format!(
                        "Incomplete implementation in block {number}, line {}.",
                        line + 1
                    ));
                    break;
                }
            }
        }
        if lang == "html" {
            if lower_code.contains("<html") && !lower_code.contains("</html>") {
                warnings.push("HTML block is missing closing </html> tag.".into());
            }
            if lower_code.contains("<head") && !lower_code.contains("</head>") {
                warnings.push("HTML block is missing closing </head> tag.".into());
            }
            if lower_code.contains("<style") && !lower_code.contains("</style>") {
                warnings.push("HTML block is missing closing </style> tag.".into());
            }
            if lower_code.contains("<script") && !lower_code.contains("</script>") {
                warnings.push("HTML block is missing closing </script> tag.".into());
            }
            if let (Some(script_pos), Some(body_pos)) =
                (lower_code.find("<script"), lower_code.find("<body"))
            {
                if script_pos < body_pos {
                    let before_body = &lower_code[script_pos..body_pos];
                    if (before_body.contains("getelementbyid(")
                        || before_body.contains("queryselector("))
                        && !before_body.contains("domcontentloaded")
                        && !before_body.contains("window.onload")
                    {
                        warnings.push("HTML <script> before <body> queries DOM elements without waiting for DOMContentLoaded.".into());
                    }
                }
            }
            if lower_code.contains("logic here") || lower_code.contains("// todo") {
                warnings.push("HTML/JS block contains unimplemented placeholder comments (e.g. 'logic here' / TODO).".into());
            }
            if lower_code.contains("src=\"http") || lower_code.contains("href=\"https://cdn") {
                warnings.push("HTML references external http(s) assets or CDNs.".into());
            }
            if lower_code.contains("<script") {
                if lower_code.contains("alert(")
                    || lower_code.contains("confirm(")
                    || lower_code.contains("prompt(")
                {
                    warnings.push(
                        "HTML <script> calls alert/confirm/prompt (blocked inside sandboxed iframe previews without allow-modals); render inline DOM status instead."
                            .into(),
                    );
                }
                for handle in extract_timer_handles(&lower_code) {
                    let declared = lower_code.contains(&format!("let {handle}"))
                        || lower_code.contains(&format!("const {handle}"))
                        || lower_code.contains(&format!("var {handle}"));
                    if !declared {
                        warnings.push(format!(
                            "HTML <script> uses timer handle '{handle}' without declaring it (let/const/var), which throws ReferenceError at runtime."
                        ));
                    }
                }
                if lower_code.contains("<body")
                    && !lower_code.contains("innerhtml")
                    && !lower_code.contains("createelement(")
                {
                    for dom_id in extract_get_element_ids(&lower_code) {
                        let has_double = lower_code.contains(&format!("id=\"{dom_id}\""));
                        let has_single = lower_code.contains(&format!("id='{dom_id}'"));
                        if !has_double && !has_single {
                            warnings.push(format!(
                                "HTML <script> calls getElementById('{dom_id}'), but no element with id=\"{dom_id}\" was found in the document."
                            ));
                        }
                    }
                }
            }
        } else if lang == "svg" {
            if lower_code.contains("<svg") && !lower_code.contains("</svg>") {
                warnings.push("SVG block is missing closing </svg> tag.".into());
            }
            if has_svg_rect_missing_size(&lower_code) {
                warnings.push("SVG <rect> element is missing explicit width or height attribute (renders invisible in browsers).".into());
            }
        } else if lang == "python" || lang == "py" {
            let needs_math = ["ceil(", "floor(", "sqrt("]
                .iter()
                .any(|f| lower_code.contains(f));
            if needs_math
                && !lower_code.contains("import math")
                && !lower_code.contains("from math import")
            {
                warnings.push("Python block calls ceil/floor/sqrt without importing math.".into());
            }
            if (lower_code.contains("sys.argv[1]") || lower_code.contains("sys.argv[2]"))
                && !lower_code.contains("len(sys.argv)")
                && !lower_code.contains("argparse")
            {
                warnings.push("Python block indexes sys.argv directly without checking len(sys.argv) or using argparse.".into());
            }
            if (lower_code.contains("p95") || lower_code.contains("percentile"))
                && (lower_code.contains("* 95") || lower_code.contains("*95"))
            {
                warnings.push("Suspicious percentile formula (multiplying by 95 instead of indexing sorted values).".into());
            }
            if lower_code.contains("# todo") || lower_code.contains("logic here") {
                warnings.push("Python block contains unimplemented placeholder comments.".into());
            }
            if lower_code.contains("add_subparsers(") && lower_code.contains("hasattr(args,") {
                warnings.push("Python argparse subparser dest is initialized to None; hasattr(args, ...) is always True (check `if not args.mode:` instead).".into());
            }
            if lower_code.contains("globals()[f") || lower_code.contains("globals()[ f") {
                warnings.push("Python block uses dynamic globals()[f'…'] dispatch; prefer an explicit dict mapping mode strings to functions to prevent KeyError.".into());
            }
        }
    }

    let ok = !repetition_detected && !unclosed_fence && warnings.is_empty();
    CodeCheckReport {
        ok,
        repetition_detected,
        unclosed_fence,
        warnings,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn identifies_partial_code_and_distinguishes_test_plans() {
        let code = "```rs\ntodo!()\n```\nAll tests passed.";
        let report = inspect_generated_output(code, true);
        assert!(!report.ok);
        assert!(report.warnings.iter().any(|s| s.contains("Incomplete")));
        assert!(claims_test_run(code));
        assert!(!claims_test_run("Run cargo test locally to verify."));
        assert!(!claims_test_run("```js\n// All tests passed\n```"));
        let files = "```json\n{}\n```\n```json\n[]\n```";
        assert!(inspect_requested_output(files, true, true).ok);
        assert!(!inspect_requested_output(files, true, false).ok);
        assert!(!inspect_generated_output("```json\n{missing}\n```", true).ok);
    }

    #[test]
    fn detects_css_repetition_loop_and_unclosed_fence() {
        let looped = "```html\n<html><style>\n.a .fa-circle .fa-circle .fa-circle .fa-circle .fa-circle .fa-circle .fa-circle { color: red; }";
        let rep = inspect_generated_output(looped, true);
        assert!(!rep.ok);
        assert!(rep.repetition_detected);
        assert!(rep.unclosed_fence);
        assert!(rep.warnings.iter().any(|w| w.contains("</html>")));
    }

    #[test]
    fn accepts_clean_complete_html_block() {
        let clean = "```html\n<!doctype html><html><head><style>body{margin:0;}</style></head><body><script>console.log(1)</script></body></html>\n```";
        let rep = inspect_generated_output(clean, true);
        assert!(rep.ok);
        assert!(rep.warnings.is_empty());
    }

    #[test]
    fn detects_early_dom_script_placeholders_and_fragmentation() {
        let frag = "```html\n<style>body{color:#fff}</style>\n```\n```html\n<html><head><script>document.getElementById('a').onclick=go;</script><body><script>// timer logic here</script></body></html>\n```";
        let rep = inspect_generated_output(frag, true);
        assert!(!rep.ok);
        assert!(rep
            .warnings
            .iter()
            .any(|w| w.contains("separate HTML blocks")));
        assert!(rep.warnings.iter().any(|w| w.contains("</head>")));
        assert!(rep.warnings.iter().any(|w| w.contains("DOMContentLoaded")));
        assert!(rep.warnings.iter().any(|w| w.contains("placeholder")));
    }

    #[test]
    fn catches_general_python_cli_bugs() {
        let buggy = "```python\nimport sys\npath = sys.argv[2]\np95 = ceil(sum(xs) / len(xs) * 95)\n# TODO handle stdin\n```";
        let rep = inspect_generated_output(buggy, true);
        assert!(!rep.ok);
        assert!(rep.warnings.len() >= 4);
    }

    #[test]
    fn catches_live_undeclared_js_timer_and_python_subparser_bugs() {
        let html = "```html\n<html><body><script>function start(){ clearInterval(intervalId); intervalId = setInterval(()=>{},1000); alert('done'); }</script></body></html>\n```";
        let hrep = inspect_generated_output(html, true);
        assert!(!hrep.ok);
        assert!(hrep.warnings.iter().any(|w| w.contains("intervalid")));
        assert!(hrep
            .warnings
            .iter()
            .any(|w| w.contains("alert/confirm/prompt")));

        let py = "```python\nimport argparse\np = argparse.ArgumentParser()\np.add_subparsers(dest='mode')\nargs = p.parse_args()\nif not hasattr(args, 'mode'): pass\nfn = globals()[f'{args.mode}_fn']\n```";
        let prep = inspect_generated_output(py, true);
        assert!(!prep.ok);
        assert!(prep.warnings.iter().any(|w| w.contains("hasattr(args,")));
        assert!(prep.warnings.iter().any(|w| w.contains("globals()[f")));
    }

    #[test]
    fn catches_missing_get_element_by_id_target() {
        let broken = "```html\n<html><body><button id=\"startBtn\">Go</button><script>document.getElementById('start-btn').onclick = () => {};</script></body></html>\n```";
        let rep = inspect_generated_output(broken, true);
        assert!(!rep.ok);
        assert!(rep
            .warnings
            .iter()
            .any(|w| w.contains("getElementById('start-btn')")));

        let ok = "```html\n<html><body><button id=\"startBtn\">Go</button><script>document.getElementById('startBtn').onclick = () => {};</script></body></html>\n```";
        assert!(inspect_generated_output(ok, true).ok);
    }

    #[test]
    fn catches_leaked_boundary_tags_duplicate_json_and_unsized_svg_rect() {
        let leak = "```json\n[{\"a\":1}]\n```\n</untrusted_data>\n```json\n[{\"b\":2}]\n```";
        let lrep = inspect_generated_output(leak, true);
        assert!(!lrep.ok);
        assert!(lrep.warnings.iter().any(|w| w.contains("untrusted_data")));
        assert!(lrep.warnings.iter().any(|w| w.contains("separate JSON")));

        let svg = "```svg\n<svg width=\"100\" height=\"100\"><rect x=\"0\" y=\"0\" fill=\"#000\"/></svg>\n```";
        let srep = inspect_generated_output(svg, true);
        assert!(!srep.ok);
        assert!(srep.warnings.iter().any(|w| w.contains("width or height")));
    }
}
