#!/usr/bin/env python3
# SPDX-FileCopyrightText: 2026 eugenebednik and contributors
# SPDX-License-Identifier: MIT

"""Checks the documents for people against the program.

Run it from anywhere, after a build:

    python3 scripts/check-docs.py

It starts the built program as an MCP client does, asks it for its tools, and fails when:

- docs/tools.md lacks a section for a tool, or has a section for a tool that is gone;
- a tool's section lacks one of its arguments, names one the tool does not have, or gives
  a wrong type or a wrong "required";
- README.md does not name a tool;
- README.md or a page under docs/ names, outside its examples, a tool that does not exist;
- a link in README.md, LICENSING.md or a page under docs/ leads to a file or a heading that
  is not there.

Every failure says which file to change and how. It needs Python 3.8 or newer and nothing
else. It ends with 0 when everything matches, with 1 when something does not, and with 2
when the check could not be made, for example because the program is not built.

A second use, for whoever writes an example into docs/tools.md: call tools in one session
and print each answer laid out as the page shows it.

    python3 scripts/check-docs.py --call telemetry_mock_start '{}' telemetry_connect '{}'

The program is looked for in this order: --bin PATH, the environment variable
SC_BLACKBOX_MCP, target/release, target/debug, then the PATH.
"""

import json
import os
import queue
import re
import shutil
import subprocess
import sys
import threading
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
TOOLS_PAGE = ROOT / "docs" / "tools.md"
README = ROOT / "README.md"
PROGRAM = "sc-blackbox-mcp"
ANSWER_WITHIN_SECONDS = 30

# How docs/tools.md names the type of an argument, by its JSON Schema.
TYPE_WORDS = {
    "string": "text",
    "integer": "whole number",
    "boolean": "true or false",
    ("array", "string"): "list of texts",
    ("array", "integer"): "list of whole numbers",
    ("array", "object"): "list of objects",
}

SAME_ARGUMENTS = re.compile(r"<!--\s*arguments: the same as (\w+)\s*-->")
TOOL_HEADING = re.compile(r"^#{2,4} `([a-z0-9_]+)`\s*$")
ARGUMENT_ROW = re.compile(r"^\| `([a-z0-9_]+)` \|([^|]*)\|")
TOOL_NAME_IN_PROSE = re.compile(r"`((?:sdk|telemetry)_[a-z0-9_]+)`")
FENCE = re.compile(r"^\s*(`{3,}|~{3,})(.*)$")
LINK = re.compile(r"(?<!\!)\[[^\]\n]*\]\(([^)\s]+)\)|<img[^>]*\ssrc=\"([^\"]+)\"|\!\[[^\]\n]*\]\(([^)\s]+)\)")


def stop(message):
    """Ends the run because the check itself could not be made."""
    print(message, file=sys.stderr)
    sys.exit(2)


def find_program(named):
    """The built program's path, or None. A program that was named must be there."""
    for how, path in (("--bin", named), ("SC_BLACKBOX_MCP", os.environ.get("SC_BLACKBOX_MCP"))):
        if path:
            if not Path(path).is_file():
                stop(f"{how} names {path}, and there is no such file.")
            return path
    exe = PROGRAM + (".exe" if os.name == "nt" else "")
    candidates = [
        str(ROOT / "target" / "release" / exe),
        str(ROOT / "target" / "debug" / exe),
        shutil.which(PROGRAM),
    ]
    for candidate in candidates:
        if candidate and Path(candidate).is_file():
            return candidate
    return None


class Server:
    """The program, spoken to as an MCP client speaks to it: JSON-RPC lines on its pipes."""

    def __init__(self, program):
        environment = dict(os.environ)
        # Nothing here needs a real game, so its passphrase stays out of the child, and
        # nothing here reaches the network: the daily version check is off.
        environment.pop("SC_BLACKBOX_TELEMETRY_PASSPHRASE", None)
        environment["SC_BLACKBOX_VERSION_CHECK"] = "off"
        self.child = subprocess.Popen(
            [program],
            stdin=subprocess.PIPE,
            stdout=subprocess.PIPE,
            stderr=subprocess.DEVNULL,
            env=environment,
            encoding="utf-8",
        )
        self.lines = queue.Queue()
        threading.Thread(target=self._read, daemon=True).start()
        self.next_id = 0
        self.request(
            "initialize",
            {
                "protocolVersion": "2025-06-18",
                "capabilities": {},
                "clientInfo": {"name": "check-docs", "version": "1"},
            },
        )
        self._send({"jsonrpc": "2.0", "method": "notifications/initialized"})

    def _read(self):
        for line in self.child.stdout:
            self.lines.put(line)
        self.lines.put(None)

    def _send(self, message):
        try:
            self.child.stdin.write(json.dumps(message) + "\n")
            self.child.stdin.flush()
        except OSError:
            stop("The program closed before it could be asked anything.")

    def request(self, method, params=None):
        self.next_id += 1
        message = {"jsonrpc": "2.0", "id": self.next_id, "method": method}
        if params is not None:
            message["params"] = params
        self._send(message)
        deadline = time.monotonic() + ANSWER_WITHIN_SECONDS
        while True:
            try:
                line = self.lines.get(timeout=max(0.1, deadline - time.monotonic()))
            except queue.Empty:
                stop(
                    f"The program did not answer `{method}` within {ANSWER_WITHIN_SECONDS} seconds."
                )
            if line is None:
                stop(f"The program closed before it answered `{method}`.")
            try:
                answer = json.loads(line)
            except ValueError:
                answer = None
            echoed = isinstance(answer, dict) and answer.get("method") == method
            if not isinstance(answer, dict) or echoed:
                stop(
                    "The program does not answer as an MCP server does. "
                    f"Is it {PROGRAM}? It wrote: {line.strip()[:200]}"
                )
            if answer.get("id") == self.next_id and "method" not in answer:
                if "error" in answer:
                    stop(f"The program refused `{method}`: {answer['error']}")
                return answer.get("result") or {}

    def tools(self):
        return self.request("tools/list")["tools"]

    def call(self, tool, arguments):
        result = self.request("tools/call", {"name": tool, "arguments": arguments})
        text = "".join(part.get("text", "") for part in result.get("content", []))
        return text, bool(result.get("isError"))

    def close(self):
        try:
            self.child.stdin.close()
            self.child.wait(timeout=10)
        except Exception:
            self.child.kill()


def lay_out(value, indent=0, lead=0, width=96):
    """JSON as docs/tools.md shows it: on one line where it fits, opened up where not."""
    one_line = json.dumps(value, ensure_ascii=False)
    if not isinstance(value, (dict, list)) or not value or indent + lead + len(one_line) <= width:
        return one_line
    pad = " " * (indent + 2)
    if isinstance(value, dict):
        rows = []
        for key, item in value.items():
            name = json.dumps(key, ensure_ascii=False) + ": "
            rows.append(pad + name + lay_out(item, indent + 2, len(name), width))
        return "{\n" + ",\n".join(rows) + "\n" + " " * indent + "}"
    if all(not isinstance(item, (dict, list)) for item in value):
        # Plain values: several to a line.
        rows, line = [], ""
        for at, item in enumerate(value):
            word = json.dumps(item, ensure_ascii=False) + ("" if at == len(value) - 1 else ",")
            if line and len(pad) + len(line) + 1 + len(word) > width:
                rows.append(pad + line)
                line = word
            else:
                line = word if not line else line + " " + word
        rows.append(pad + line)
        return "[\n" + "\n".join(rows) + "\n" + " " * indent + "]"
    rows = [pad + lay_out(item, indent + 2, 0, width) for item in value]
    return "[\n" + ",\n".join(rows) + "\n" + " " * indent + "]"


def show_calls(server, words):
    """--call: runs the calls in one session and prints each answer."""
    names = {tool["name"] for tool in server.tools()}
    calls = []
    for word in words:
        if word in names:
            calls.append([word, {}])
        elif calls and word.lstrip().startswith("{"):
            calls[-1][1] = json.loads(word)
        elif re.fullmatch(r"sleep=\d+(\.\d+)?", word):
            calls.append([word, None])
        else:
            stop(
                f"`{word}` is neither a tool of the program, nor the JSON arguments of the tool "
                "before it, nor a pause such as sleep=2."
            )
    for tool, arguments in calls:
        if arguments is None:
            time.sleep(float(tool.split("=")[1]))
            continue
        text, failed = server.call(tool, arguments)
        print(f"--- {tool} {json.dumps(arguments, ensure_ascii=False)}" + ("  (refused)" if failed else ""))
        try:
            print(lay_out(json.loads(text)))
        except ValueError:
            print(text)
        print()


def type_words(schema):
    """The words docs/tools.md uses for an argument of this schema."""
    kind = schema.get("type")
    if kind == "array":
        kind = ("array", schema.get("items", {}).get("type"))
    return TYPE_WORDS.get(kind)


def lines_of(text):
    """Each line of a Markdown text, with whether it belongs to a fenced example.

    A fence is closed only by a fence of the same character that is at least as long, so
    an example may itself show a shorter fence.
    """
    opened = None
    for line in text.splitlines():
        fence = FENCE.match(line)
        if opened is None:
            if fence:
                opened = (fence.group(1)[0], len(fence.group(1)))
            yield line, fence is not None
            continue
        closes = (
            fence is not None
            and fence.group(1)[0] == opened[0]
            and len(fence.group(1)) >= opened[1]
            and not fence.group(2).strip()
        )
        if closes:
            opened = None
        yield line, True


def sections_of(page_text):
    """The page's sections by tool name: {tool: [lines]} for every heading that is a tool name."""
    sections, current = {}, None
    for line, fenced in lines_of(page_text):
        heading = None if fenced else TOOL_HEADING.match(line)
        if heading:
            current = heading.group(1)
            sections.setdefault(current, [])
        elif not fenced and re.match(r"^#{1,4} ", line):
            current = None
        elif current is not None:
            sections[current].append((line, fenced))
    return sections


def check_tools_page(tools, problems):
    """docs/tools.md against the program's tools and their arguments."""
    where = TOOLS_PAGE.relative_to(ROOT)
    if not TOOLS_PAGE.is_file():
        problems.append(f"{where} is missing. It must have one section for each tool.")
        return 0
    sections = sections_of(TOOLS_PAGE.read_text(encoding="utf-8"))
    by_name = {tool["name"]: tool for tool in tools}
    for name in by_name:
        if name not in sections:
            problems.append(
                f"{where} has no section for the tool `{name}`. Add one, headed ### `{name}`, "
                "with its arguments and one example from a real call."
            )
    for name in sections:
        if name not in by_name:
            problems.append(
                f"{where} has a section for `{name}`, and the program has no such tool. "
                "Remove the section, or rename it to the tool's new name."
            )
    arguments_checked = 0
    for name, tool in by_name.items():
        if name not in sections:
            continue
        properties = tool.get("inputSchema", {}).get("properties", {})
        required = set(tool.get("inputSchema", {}).get("required") or [])
        lines = [line for line, fenced in sections[name] if not fenced]
        same_as = next((m.group(1) for line in lines for m in [SAME_ARGUMENTS.search(line)] if m), None)
        if same_as:
            other = by_name.get(same_as, {}).get("inputSchema", {}).get("properties", {})
            if set(other) != set(properties):
                problems.append(
                    f"{where}, `{name}`: the page says its arguments are the same as those of "
                    f"`{same_as}`, and they are not. List the arguments of `{name}` in a table "
                    "of its own."
                )
            arguments_checked += len(properties)
            continue
        rows = {}
        for line in lines:
            row = ARGUMENT_ROW.match(line)
            if row:
                rows[row.group(1)] = row.group(2).strip()
        for argument, schema in properties.items():
            if argument not in rows:
                problems.append(
                    f"{where}, `{name}`: the argument `{argument}` is not in the table. "
                    f"Add a row that starts with | `{argument}` |."
                )
                continue
            arguments_checked += 1
            cell = rows[argument]
            words = type_words(schema)
            if words and not cell.startswith(words):
                problems.append(
                    f"{where}, `{name}`, `{argument}`: the second column must start with "
                    f"\"{words}\" (the program's type), and it says \"{cell}\"."
                )
            says_required = "required" in cell
            if says_required != (argument in required):
                problems.append(
                    f"{where}, `{name}`, `{argument}`: the program "
                    + ("requires it, so the second column must say \"required\"." if argument in required
                       else "does not require it, so the second column must not say \"required\".")
                )
        for argument in rows:
            if argument not in properties:
                problems.append(
                    f"{where}, `{name}`: the table has a row for `{argument}`, and the tool has no "
                    "such argument. Remove the row, or rename it."
                )
    return arguments_checked


def pages_for_people():
    """README.md, LICENSING.md and every page under docs/."""
    pages = [page for page in (README, ROOT / "LICENSING.md") if page.is_file()]
    docs = ROOT / "docs"
    if docs.is_dir():
        pages.extend(sorted(docs.rglob("*.md")))
    return pages


def prose_of(text):
    """The text outside fenced examples."""
    return "\n".join(line for line, fenced in lines_of(text) if not fenced)


def check_tool_names(tools, problems):
    """README.md names every tool, and no page names a tool that does not exist."""
    names = {tool["name"] for tool in tools}
    if README.is_file():
        readme = README.read_text(encoding="utf-8")
        for name in sorted(names):
            if f"`{name}`" not in readme:
                problems.append(f"README.md does not name the tool `{name}`. Add it to the table of tools.")
    else:
        problems.append("README.md is missing.")
    for page in pages_for_people():
        if page == TOOLS_PAGE:
            # Checked section by section above. Its tables also name values of arguments,
            # such as `sdk_sample`, which are no tools.
            continue
        where = page.relative_to(ROOT)
        for found in sorted(set(TOOL_NAME_IN_PROSE.findall(prose_of(page.read_text(encoding="utf-8"))))):
            if found not in names:
                problems.append(
                    f"{where} names `{found}`, and the program has no such tool. Correct the name, "
                    "or take the back quotes away if it is not meant as a tool."
                )


def anchor_of(heading):
    """The anchor GitHub gives a heading."""
    text = re.sub(r"\[([^\]]*)\]\([^)]*\)", r"\1", heading)
    text = text.replace("`", "").strip().lower()
    text = re.sub(r"[^\w\- ]", "", text)
    return text.replace(" ", "-")


def anchors_in(page):
    """Every anchor a Markdown page has."""
    anchors, counts = set(), {}
    for line, fenced in lines_of(page.read_text(encoding="utf-8")):
        heading = None if fenced else re.match(r"^#{1,6} +(.*?)\s*#*\s*$", line)
        if heading:
            anchor = anchor_of(heading.group(1))
            seen = counts.get(anchor, 0)
            counts[anchor] = seen + 1
            anchors.add(anchor if seen == 0 else f"{anchor}-{seen}")
        for named in re.findall(r"<a (?:name|id)=\"([^\"]+)\"", line):
            anchors.add(named)
    return anchors


def check_links(problems):
    """Every link of a page for people that stays inside this repository leads somewhere."""
    checked = 0
    for page in pages_for_people():
        where = page.relative_to(ROOT)
        for match in LINK.finditer(prose_of(page.read_text(encoding="utf-8"))):
            target = next(group for group in match.groups() if group)
            if re.match(r"^[a-z][a-z0-9+.-]*:", target):
                continue
            checked += 1
            path_part, _, anchor = target.partition("#")
            file = page if not path_part else (page.parent / path_part).resolve()
            if not file.exists():
                problems.append(
                    f"{where} links to `{target}`, and there is no such file. Correct the link, "
                    "or add the file."
                )
                continue
            if anchor and file.suffix == ".md" and anchor not in anchors_in(file):
                problems.append(
                    f"{where} links to `{target}`, and {file.relative_to(ROOT)} has no heading "
                    f"that gives the anchor `#{anchor}`. Correct the part after #."
                )
    return checked


def main():
    arguments = sys.argv[1:]
    if "-h" in arguments or "--help" in arguments:
        print(__doc__.strip())
        return 0
    named = None
    if "--bin" in arguments:
        at = arguments.index("--bin")
        if at + 1 >= len(arguments):
            print("--bin needs the path of the program after it.", file=sys.stderr)
            return 2
        named = arguments[at + 1]
        del arguments[at : at + 2]
    program = find_program(named)
    if program is None:
        print(
            f"The program {PROGRAM} was not found, so its tools cannot be asked for.\n"
            "Build it first: cargo build\n"
            "Or name it: python3 scripts/check-docs.py --bin PATH",
            file=sys.stderr,
        )
        return 2
    server = Server(program)
    try:
        if arguments and arguments[0] == "--call":
            show_calls(server, arguments[1:])
            return 0
        if arguments:
            print(f"`{arguments[0]}` is not understood. Run it with --help.", file=sys.stderr)
            return 2
        tools = server.tools()
    finally:
        server.close()

    problems = []
    arguments_checked = check_tools_page(tools, problems)
    check_tool_names(tools, problems)
    links_checked = check_links(problems)
    if problems:
        print(f"The documents do not match the program ({program}):\n", file=sys.stderr)
        for problem in problems:
            print(f"- {problem}", file=sys.stderr)
        print(f"\n{len(problems)} to fix. Then run this script again.", file=sys.stderr)
        return 1
    print(
        f"docs/tools.md has a section for each of the {len(tools)} tools, with all "
        f"{arguments_checked} arguments.\n"
        f"README.md names every tool, and no page names a tool that does not exist.\n"
        f"All {links_checked} links inside the repository lead to a file and a heading that exist."
    )
    return 0


if __name__ == "__main__":
    sys.exit(main())
