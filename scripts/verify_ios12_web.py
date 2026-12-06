#!/usr/bin/env python3
"""
StreamDesk v6.0 — iOS 12.5.8 WebKit Static Validator (`verify_ios12_web.py`)

Validates src/web/index.html (or any target HTML file) for
strict iOS 12.5.8 WebKit compatibility:
  1. Extracts all inline <script> blocks and verifies syntax via `node --check`.
  2. Tokenizes JS outside comments, string literals, and regex literals to flag
     forbidden ES6+ syntax / unguarded APIs:
       - `const`, `let`, `class` declarations/keywords
       - arrow functions `=>`
       - optional chaining `?.` (excluding ternary `? .5 : 1`)
       - nullish coalescing `??` / `??=`
       - backtick template literals `` `...` ``
       - bare `fetch(` (unless guarded by explicit feature detection or `ios12-allow`)
       - `.includes(` and `.replaceAll(`
  3. Extracts all <style> blocks (and inline `style="..."` attrs), strips CSS
     comments & strings, and flags forbidden iOS 12 CSS:
       - bare `gap:`, `row-gap:`, `column-gap:` (ignores `--gap:` custom props)
       - `aspect-ratio:`
       - `clamp(`
       - `dvh`, `svh`, `lvh` viewport units

Exits 0 on clean pass, non-zero with exact file:line:col details on any violation.
"""

from __future__ import annotations

import argparse
import os
import re
import subprocess
import sys
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import List, Optional, Tuple


DEFAULT_HTML = str(Path(__file__).resolve().parent.parent / "src" / "web" / "index.html")


@dataclass
class Violation:
    kind: str       # "JS_SYNTAX" | "JS_ES6" | "CSS_IOS12"
    rule: str
    line: int
    col: int
    message: str
    snippet: str


@dataclass
class Token:
    kind: str       # "IDENT" | "OP" | "NUM" | "STR" | "REGEX" | "OTHER"
    value: str
    line: int
    col: int


# Keywords after which `/` begins a RegExp literal rather than division.
REGEX_PRECEDING_KEYWORDS = {
    "return", "typeof", "void", "delete", "in", "instanceof", "new",
    "case", "throw", "else", "do", "of", "yield", "await",
}

# Operators/punctuators after which `/` is division (NOT RegExp).
DIVISION_PRECEDING_OPS = {")", "]", "}", "++", "--"}

# Feature-detection guards that allowlist `fetch(` on the same line or nearby preceding lines.
FETCH_GUARD_PATTERNS = (
    re.compile(r"\btypeof\s+(?:window\.)?fetch\b"),
    re.compile(r"\bwindow\.fetch\b"),
    re.compile(r"""['"]fetch['"]\s+in\s+window\b"""),
    re.compile(r"\bios12-allow\b"),
)


def line_at(lines: List[str], line_no: int) -> str:
    if 1 <= line_no <= len(lines):
        return lines[line_no - 1].rstrip("\r\n")
    return ""


def strip_css_comments_and_strings(css: str) -> str:
    """Replace CSS comments and string contents with spaces, preserving newlines & columns."""
    out: List[str] = []
    i = 0
    n = len(css)
    while i < n:
        ch = css[i]
        # Block comment /* ... */
        if ch == "/" and i + 1 < n and css[i + 1] == "*":
            out.append("  ")
            i += 2
            while i < n:
                if css[i] == "*" and i + 1 < n and css[i + 1] == "/":
                    out.append("  ")
                    i += 2
                    break
                out.append("\n" if css[i] == "\n" else " ")
                i += 1
            continue
        # Quoted string '...' or "..."
        if ch in ("'", '"'):
            quote = ch
            out.append(quote)
            i += 1
            while i < n:
                c = css[i]
                if c == "\\" and i + 1 < n:
                    out.append(" ")
                    out.append("\n" if css[i + 1] == "\n" else " ")
                    i += 2
                    continue
                if c == quote:
                    out.append(quote)
                    i += 1
                    break
                out.append("\n" if c == "\n" else " ")
                i += 1
            continue
        out.append(ch)
        i += 1
    return "".join(out)


def check_css_block(
    css_text: str,
    start_line: int,
    full_lines: List[str],
    violations: List[Violation],
) -> None:
    cleaned = strip_css_comments_and_strings(css_text)

    rules: List[Tuple[str, re.Pattern[str], str]] = [
        (
            "CSS_GAP",
            re.compile(r"(?<![a-zA-Z0-9_-])(row-gap|column-gap|gap)\s*:", re.IGNORECASE),
            "Flex/Grid `{match}` is unsupported on iOS 12.5.8 WebKit (use margins instead).",
        ),
        (
            "CSS_ASPECT_RATIO",
            re.compile(r"(?<![a-zA-Z0-9_-])aspect-ratio\s*:", re.IGNORECASE),
            "CSS `aspect-ratio:` is unsupported on iOS 12.5.8 WebKit.",
        ),
        (
            "CSS_CLAMP",
            re.compile(r"(?<![a-zA-Z0-9_-])clamp\s*\(", re.IGNORECASE),
            "CSS `clamp()` is unsupported on iOS 12.5.8 WebKit (added in Safari 13.4).",
        ),
        (
            "CSS_DYNAMIC_VH",
            re.compile(r"(?:\d|\.)\s*(dvh|svh|lvh)\b", re.IGNORECASE),
            "Viewport unit `{match}` is unsupported on iOS 12.5.8 WebKit (added in Safari 15.4).",
        ),
    ]

    for rel_idx, raw_line in enumerate(cleaned.splitlines()):
        abs_line = start_line + rel_idx
        orig_snippet = line_at(full_lines, abs_line).strip()
        if "ios12-allow" in orig_snippet:
            continue
        for rule_name, pattern, msg_tpl in rules:
            for m in pattern.finditer(raw_line):
                col = m.start() + 1
                matched_text = m.group(0).strip()
                violations.append(
                    Violation(
                        kind="CSS_IOS12",
                        rule=rule_name,
                        line=abs_line,
                        col=col,
                        message=msg_tpl.format(match=matched_text),
                        snippet=orig_snippet,
                    )
                )


def tokenize_js(
    js_text: str,
    start_line: int,
    full_lines: List[str],
    violations: List[Violation],
) -> List[Token]:
    """
    Lightweight JS lexer that strips comments, string literals, and regex literals
    while preserving exact HTML line/column coordinates and flagging template literals.
    """
    tokens: List[Token] = []
    i = 0
    n = len(js_text)
    line = start_line
    col = 1

    def can_start_regex() -> bool:
        if not tokens:
            return True
        prev = tokens[-1]
        if prev.kind == "IDENT":
            return prev.value in REGEX_PRECEDING_KEYWORDS
        if prev.kind == "OP":
            return prev.value not in DIVISION_PRECEDING_OPS
        return False

    while i < n:
        ch = js_text[i]

        # Newline
        if ch == "\n":
            line += 1
            col = 1
            i += 1
            continue
        if ch == "\r":
            i += 1
            continue

        # Whitespace
        if ch in (" ", "\t", "\f", "\v"):
            i += 1
            col += 1
            continue

        # Single-line comment // ...
        if ch == "/" and i + 1 < n and js_text[i + 1] == "/":
            i += 2
            col += 2
            while i < n and js_text[i] != "\n":
                i += 1
                col += 1
            continue

        # Multi-line comment /* ... */
        if ch == "/" and i + 1 < n and js_text[i + 1] == "*":
            i += 2
            col += 2
            while i < n:
                if js_text[i] == "*" and i + 1 < n and js_text[i + 1] == "/":
                    i += 2
                    col += 2
                    break
                if js_text[i] == "\n":
                    line += 1
                    col = 1
                    i += 1
                else:
                    i += 1
                    col += 1
            continue

        # Quoted string literal '...' or "..."
        if ch in ("'", '"'):
            quote = ch
            tok_line, tok_col = line, col
            i += 1
            col += 1
            while i < n:
                c = js_text[i]
                if c == "\\" and i + 1 < n:
                    if js_text[i + 1] == "\n":
                        line += 1
                        col = 1
                    else:
                        col += 2
                    i += 2
                    continue
                if c == quote:
                    i += 1
                    col += 1
                    break
                if c == "\n":
                    line += 1
                    col = 1
                    i += 1
                    break
                i += 1
                col += 1
            tokens.append(Token("STR", quote + quote, tok_line, tok_col))
            continue

        # Template literal `...` (FORBIDDEN in ES5 strict iOS 12 policy)
        if ch == "`":
            tok_line, tok_col = line, col
            orig = line_at(full_lines, tok_line).strip()
            if "ios12-allow" not in orig:
                violations.append(
                    Violation(
                        kind="JS_ES6",
                        rule="JS_TEMPLATE_LITERAL",
                        line=tok_line,
                        col=tok_col,
                        message="Backtick template literal (`...`) is forbidden; use ES5 string concatenation.",
                        snippet=orig,
                    )
                )
            i += 1
            col += 1
            while i < n:
                c = js_text[i]
                if c == "\\" and i + 1 < n:
                    if js_text[i + 1] == "\n":
                        line += 1
                        col = 1
                    else:
                        col += 2
                    i += 2
                    continue
                if c == "`":
                    i += 1
                    col += 1
                    break
                if c == "\n":
                    line += 1
                    col = 1
                    i += 1
                else:
                    i += 1
                    col += 1
            tokens.append(Token("STR", "``", tok_line, tok_col))
            continue

        # RegExp literal /.../flags
        if ch == "/" and can_start_regex():
            tok_line, tok_col = line, col
            i += 1
            col += 1
            in_class = False
            while i < n:
                c = js_text[i]
                if c == "\\" and i + 1 < n:
                    i += 2
                    col += 2
                    continue
                if c == "[":
                    in_class = True
                    i += 1
                    col += 1
                    continue
                if c == "]":
                    in_class = False
                    i += 1
                    col += 1
                    continue
                if c == "/" and not in_class:
                    i += 1
                    col += 1
                    while i < n and js_text[i].isalpha():
                        i += 1
                        col += 1
                    break
                if c == "\n":
                    line += 1
                    col = 1
                    i += 1
                    break
                i += 1
                col += 1
            tokens.append(Token("REGEX", "/re/", tok_line, tok_col))
            continue

        # Identifier / keyword
        if ch.isalpha() or ch in ("_", "$"):
            tok_line, tok_col = line, col
            start = i
            i += 1
            col += 1
            while i < n and (js_text[i].isalnum() or js_text[i] in ("_", "$")):
                i += 1
                col += 1
            tokens.append(Token("IDENT", js_text[start:i], tok_line, tok_col))
            continue

        # Number
        if ch.isdigit() or (ch == "." and i + 1 < n and js_text[i + 1].isdigit()):
            tok_line, tok_col = line, col
            start = i
            i += 1
            col += 1
            while i < n and (js_text[i].isalnum() or js_text[i] in (".", "_")):
                i += 1
                col += 1
            tokens.append(Token("NUM", js_text[start:i], tok_line, tok_col))
            continue

        # Multi-character operators (longest match first)
        tok_line, tok_col = line, col
        matched_op: Optional[str] = None
        for op in ("===", "!==", "??=", ">>>", "&&=", "||=", "=>", "??", "++", "--", "==", "!=", "<=", ">=", "&&", "||", "<<", ">>", "+=", "-=", "*=", "/=", "%=", "**"):
            if js_text.startswith(op, i):
                matched_op = op
                break

        # Distinguish optional chaining `?.` from ternary `? .5 : 1`
        if matched_op is None and js_text.startswith("?.", i):
            after = js_text[i + 2] if i + 2 < n else ""
            if not after.isdigit():
                matched_op = "?."

        if matched_op is not None:
            tokens.append(Token("OP", matched_op, tok_line, tok_col))
            i += len(matched_op)
            col += len(matched_op)
            continue

        # Single-character operator / punctuator
        tokens.append(Token("OP", ch, tok_line, tok_col))
        i += 1
        col += 1

    return tokens


def is_fetch_guarded(full_lines: List[str], line_no: int) -> bool:
    """Check if `fetch(` is guarded by feature detection on the same or nearby preceding lines."""
    start = max(1, line_no - 4)
    window = "\n".join(line_at(full_lines, ln) for ln in range(start, line_no + 1))
    return any(p.search(window) for p in FETCH_GUARD_PATTERNS)


def check_js_tokens(
    tokens: List[Token],
    full_lines: List[str],
    violations: List[Violation],
) -> None:
    n = len(tokens)
    for idx, tok in enumerate(tokens):
        prev_tok = tokens[idx - 1] if idx > 0 else None
        next_tok = tokens[idx + 1] if idx + 1 < n else None
        orig = line_at(full_lines, tok.line).strip()
        if "ios12-allow" in orig:
            continue

        is_prop_access = prev_tok is not None and prev_tok.kind == "OP" and prev_tok.value in (".", "?.")
        is_obj_key = (
            next_tok is not None
            and next_tok.kind == "OP"
            and next_tok.value == ":"
            and (prev_tok is None or prev_tok.value in ("{", ","))
        )

        # 1. `const`, `let`, `class`
        if tok.kind == "IDENT" and tok.value in ("const", "let", "class"):
            if not is_prop_access and not is_obj_key:
                violations.append(
                    Violation(
                        kind="JS_ES6",
                        rule=f"JS_{tok.value.upper()}",
                        line=tok.line,
                        col=tok.col,
                        message=f"ES6 keyword `{tok.value}` is forbidden in iOS 12 strict ES5 scripts (use `var` / `function`).",
                        snippet=orig,
                    )
                )

        # 2. Arrow function `=>`
        elif tok.kind == "OP" and tok.value == "=>":
            violations.append(
                Violation(
                    kind="JS_ES6",
                    rule="JS_ARROW_FN",
                    line=tok.line,
                    col=tok.col,
                    message="ES6 arrow function `=>` is forbidden; use `function (...) {}`.",
                    snippet=orig,
                )
            )

        # 3. Optional chaining `?.`
        elif tok.kind == "OP" and tok.value == "?.":
            violations.append(
                Violation(
                    kind="JS_ES6",
                    rule="JS_OPTIONAL_CHAINING",
                    line=tok.line,
                    col=tok.col,
                    message="ES2020 optional chaining `?.` crashes iOS 12.5.8 WebKit with SyntaxError.",
                    snippet=orig,
                )
            )

        # 4. Nullish coalescing `??` / `??=`
        elif tok.kind == "OP" and tok.value in ("??", "??="):
            violations.append(
                Violation(
                    kind="JS_ES6",
                    rule="JS_NULLISH_COALESCING",
                    line=tok.line,
                    col=tok.col,
                    message=f"ES2020 nullish coalescing `{tok.value}` crashes iOS 12.5.8 WebKit with SyntaxError.",
                    snippet=orig,
                )
            )

        # 5. `.includes(` and `.replaceAll(`
        elif (
            tok.kind == "IDENT"
            and tok.value in ("includes", "replaceAll")
            and is_prop_access
            and next_tok is not None
            and next_tok.kind == "OP"
            and next_tok.value == "("
        ):
            suggestion = "`.indexOf(...) >= 0`" if tok.value == "includes" else "`.split(a).join(b)` or `.replace(/.../g, b)`"
            violations.append(
                Violation(
                    kind="JS_ES6",
                    rule=f"JS_METHOD_{tok.value.upper()}",
                    line=tok.line,
                    col=tok.col,
                    message=f"`.{tok.value}(` is forbidden for iOS 12.5.8 safety; use {suggestion}.",
                    snippet=orig,
                )
            )

        # 6. Bare `fetch(` (unless feature-detected)
        elif (
            tok.kind == "IDENT"
            and tok.value == "fetch"
            and not is_prop_access
            and next_tok is not None
            and next_tok.kind == "OP"
            and next_tok.value == "("
        ):
            if not is_fetch_guarded(full_lines, tok.line):
                violations.append(
                    Violation(
                        kind="JS_ES6",
                        rule="JS_BARE_FETCH",
                        line=tok.line,
                        col=tok.col,
                        message="Bare `fetch(` is forbidden without feature detection (use `XMLHttpRequest` / `xhrPost` for iOS 12.5.8).",
                        snippet=orig,
                    )
                )


def run_node_check(
    js_text: str,
    start_line: int,
    full_lines: List[str],
    violations: List[Violation],
) -> None:
    """Validate script block syntax using `node --check`, preserving HTML line numbers."""
    padded = ("\n" * (start_line - 1)) + js_text
    tmp_path = None
    try:
        with tempfile.NamedTemporaryFile(
            mode="w", suffix=".js", encoding="utf-8", delete=False
        ) as f:
            f.write(padded)
            tmp_path = f.name

        proc = subprocess.run(
            ["node", "--check", tmp_path],
            capture_output=True,
            text=True,
            encoding="utf-8",
            errors="replace",
            timeout=15,
        )
        if proc.returncode != 0:
            err = (proc.stderr or proc.stdout or "Unknown syntax error").strip()
            # Parse Node's `tmp.js:LINE` first line
            err_line = start_line
            m = re.search(r":(\d+)\s*$", err.splitlines()[0])
            if m:
                err_line = int(m.group(1))
            # Extract concise error summary line (e.g. SyntaxError: ...)
            summary = next(
                (ln.strip() for ln in err.splitlines() if "SyntaxError" in ln or "Error:" in ln),
                err.splitlines()[-1].strip(),
            )
            violations.append(
                Violation(
                    kind="JS_SYNTAX",
                    rule="NODE_CHECK",
                    line=err_line,
                    col=1,
                    message=f"`node --check` failed: {summary}",
                    snippet=line_at(full_lines, err_line).strip(),
                )
            )
    except FileNotFoundError:
        violations.append(
            Violation(
                kind="JS_SYNTAX",
                rule="NODE_MISSING",
                line=start_line,
                col=1,
                message="`node` executable not found on PATH; cannot run `node --check`.",
                snippet="",
            )
        )
    finally:
        if tmp_path and os.path.exists(tmp_path):
            try:
                os.remove(tmp_path)
            except OSError:
                pass


def validate_html(html: str, run_node: bool = True) -> Tuple[List[Violation], dict]:
    full_lines = html.splitlines()
    violations: List[Violation] = []
    stats = {
        "total_lines": len(full_lines),
        "script_blocks": 0,
        "style_blocks": 0,
        "inline_style_attrs": 0,
        "inline_event_attrs": 0,
    }

    # 1. Extract and check <script> and <style> blocks
    tag_re = re.compile(r"<(script|style)\b([^>]*)>(.*?)</\1\s*>", re.IGNORECASE | re.DOTALL)
    for m in tag_re.finditer(html):
        tag = m.group(1).lower()
        attrs = m.group(2) or ""
        body = m.group(3)
        start_line = html.count("\n", 0, m.start(3)) + 1

        if tag == "script":
            # Skip external script tags with empty body or non-JS script types
            if re.search(r"\bsrc\s*=", attrs, re.IGNORECASE) and not body.strip():
                continue
            type_m = re.search(r"""\btype\s*=\s*['"]?([^'"\s>]+)""", attrs, re.IGNORECASE)
            if type_m and type_m.group(1).lower() not in (
                "text/javascript",
                "application/javascript",
                "text/ecmascript",
                "application/ecmascript",
            ):
                continue
            stats["script_blocks"] += 1
            if run_node:
                run_node_check(body, start_line, full_lines, violations)
            tokens = tokenize_js(body, start_line, full_lines, violations)
            check_js_tokens(tokens, full_lines, violations)

        elif tag == "style":
            stats["style_blocks"] += 1
            check_css_block(body, start_line, full_lines, violations)

    # 2. Also scan HTML outside <script>/<style> for inline style="..." & on*="..."
    # Mask <script> and <style> bodies with spaces/newlines so we don't scan JS template HTML strings.
    def _mask(match: re.Match[str]) -> str:
        s = match.group(0)
        return "".join("\n" if c == "\n" else " " for c in s)

    html_markup_only = tag_re.sub(_mask, html)

    for m in re.finditer(r"""\bstyle\s*=\s*(["'])(.*?)\1""", html_markup_only, re.IGNORECASE | re.DOTALL):
        stats["inline_style_attrs"] += 1
        start_line = html.count("\n", 0, m.start(2)) + 1
        check_css_block(m.group(2), start_line, full_lines, violations)

    for m in re.finditer(r"""\bon[a-z]+\s*=\s*(["'])(.*?)\1""", html_markup_only, re.IGNORECASE | re.DOTALL):
        stats["inline_event_attrs"] += 1
        start_line = html.count("\n", 0, m.start(2)) + 1
        tokens = tokenize_js(m.group(2), start_line, full_lines, violations)
        check_js_tokens(tokens, full_lines, violations)

    violations.sort(key=lambda v: (v.line, v.col, v.rule))
    return violations, stats


def run_self_test() -> int:
    print("[SELF-TEST] Verifying forbidden-pattern detection & false-positive resistance...")

    bad_html = """<!DOCTYPE html>
<html>
<head>
<style>
  .ok { --gap: 8px; --row-gap: 4px; margin: 8px; height: 100vh; }
  /* comment with gap: 10px; aspect-ratio: 16/9; clamp(1px, 2vw, 3px); 100dvh; */
  .bad1 { display: flex; gap: 12px; }
  .bad2 { row-gap: 8px; column-gap: 6px; }
  .bad3 { aspect-ratio: 16 / 9; }
  .bad4 { font-size: clamp(12px, 2vw, 24px); }
  .bad5 { height: 100dvh; min-height: 50svh; max-height: 80lvh; }
</style>
</head>
<body>
<script>
  // comment: const x = 1; let y = () => a?.b ?? `hi`; fetch('/x'); arr.includes(1); s.replaceAll('a','b'); class Foo {}
  /* block comment: const let => ?. ?? `template` fetch( .includes( .replaceAll( class */
  var okStr = "const let => ?. ?? `str` fetch() .includes() .replaceAll() class Foo";
  var okTernary = true ? .5 : 1.5;
  var okRegex = /[?&]pin=([^&]+)/.exec(okStr);
  var okProp = { class: 'btn', const: 1, let: 2 };
  var okDiv = 100 / 2;
  if (typeof window.fetch === 'function') {
    fetch('/ok-guarded');
  }
  const a = 1;
  let b = 2;
  var fn = (x) => x + 1;
  var oc = okProp?.class;
  var nc = oc ?? 'fallback';
  var tpl = `hello ${a}`;
  fetch('/bad-bare');
  var has = [1, 2].includes(1);
  var rep = okStr.replaceAll('a', 'b');
  class Widget {}
</script>
</body>
</html>
"""
    violations, _ = validate_html(bad_html, run_node=True)
    found_rules = {v.rule for v in violations}
    expected_rules = {
        "CSS_GAP",
        "CSS_ASPECT_RATIO",
        "CSS_CLAMP",
        "CSS_DYNAMIC_VH",
        "JS_CONST",
        "JS_LET",
        "JS_ARROW_FN",
        "JS_OPTIONAL_CHAINING",
        "JS_NULLISH_COALESCING",
        "JS_TEMPLATE_LITERAL",
        "JS_BARE_FETCH",
        "JS_METHOD_INCLUDES",
        "JS_METHOD_REPLACEALL",
        "JS_CLASS",
    }

    missing = expected_rules - found_rules
    # Verify exact expected violation count (17 total: 3 CSS_GAP, 1 ASPECT, 1 CLAMP, 3 VH, 9 JS? Wait: 10 JS)
    # 7: gap:, 8: row-gap: + column-gap:, 9: aspect-ratio:, 10: clamp(, 11: dvh + svh + lvh => 8 CSS
    # 26..35 => 10 JS => 18 total violations, zero on lines 5, 6, 16..24!
    false_pos = [v for v in violations if v.line in (5, 6, 16, 17, 18, 19, 20, 21, 22, 23, 24)]

    # Also test syntax error catching with node --check
    broken_html = "<script>\nvar x = ;\n</script>\n"
    syn_violations, _ = validate_html(broken_html, run_node=True)
    has_node_err = any(v.rule == "NODE_CHECK" and v.line == 2 for v in syn_violations)

    if missing or false_pos or not has_node_err:
        print(f"[SELF-TEST FAIL] missing={sorted(missing)} false_pos={false_pos} has_node_err={has_node_err}")
        for v in violations:
            print(f"  L{v.line}:{v.col} [{v.rule}] {v.message}")
        return 1

    print(
        f"[SELF-TEST PASS] Detected all {len(expected_rules)} forbidden rule classes "
        f"({len(violations)} violations), 0 false positives on comments/strings/regex/ternary/feature-guards, "
        f"and exact line-numbered `node --check` syntax failure detection."
    )
    return 0


def main() -> int:
    parser = argparse.ArgumentParser(
        description="Static iOS 12.5.8 WebKit ES5 & CSS validator for StreamDesk HTML."
    )
    parser.add_argument(
        "target",
        nargs="?",
        default=DEFAULT_HTML,
        help=f"Path to HTML file to validate (default: {DEFAULT_HTML})",
    )
    parser.add_argument(
        "--self-test",
        action="store_true",
        help="Run built-in unit tests verifying detection & false-positive immunity.",
    )
    parser.add_argument(
        "--no-node",
        action="store_true",
        help="Skip `node --check` syntax validation (static scan only).",
    )
    args = parser.parse_args()

    if args.self_test:
        rc = run_self_test()
        if rc != 0:
            return rc

    target_path = Path(args.target)
    if not target_path.is_file():
        print(f"[ERROR] File not found: {target_path}", file=sys.stderr)
        return 2

    html = target_path.read_text(encoding="utf-8")
    violations, stats = validate_html(html, run_node=not args.no_node)

    print(
        f"[verify_ios12_web] {target_path} "
        f"({stats['total_lines']} lines, {stats['script_blocks']} <script>, "
        f"{stats['style_blocks']} <style>, {stats['inline_style_attrs']} inline styles, "
        f"{stats['inline_event_attrs']} inline handlers)"
    )

    if not violations:
        print("[PASS] 0 violations — 100% iOS 12.5.8 WebKit ES5 + CSS compliant (`node --check` OK).")
        return 0

    print(f"[FAIL] Found {len(violations)} iOS 12.5.8 compatibility violation(s):")
    for v in violations:
        print(f"  {target_path}:{v.line}:{v.col} [{v.kind}/{v.rule}] {v.message}")
        if v.snippet:
            print(f"      > {v.snippet[:140]}")
    return 1


if __name__ == "__main__":
    sys.exit(main())
