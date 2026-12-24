#!/usr/bin/env python3
"""Stand-in for the Claude Code CLI in tests: speaks the stream-json protocol on stdin/stdout, never uses the network.
Words in the prompt choose what happens: question, plan, crash, slow, error, cancel, odd, big, perm (default: a normal answer)."""
import json, os, sys, time

def out(o): sys.stdout.write(json.dumps(o) + "\n"); sys.stdout.flush()
def ev(e): out({"type": "stream_event", "event": e})
log = os.environ.get("FAKE_CLAUDE_LOG")
def note(x):
    if log:
        with open(log, "a", encoding="utf-8") as f: f.write(json.dumps(x) + "\n")
note({"argv": sys.argv[1:], "cwd": os.getcwd()})
rid = 0
def read():
    l = sys.stdin.readline()
    if not l: sys.exit(0)
    m = json.loads(l); note(m)
    if m["type"] == "control_request":
        s = m["request"]["subtype"]
        r = {"models": [{"value": "default", "displayName": "Default (recommended)", "description": "Best"}, {"value": "opus", "displayName": "Opus"}],
             "commands": [{"name": "compact", "description": "Summarize"}, {"name": "review", "description": "Review the changes"}]} if s == "initialize" else {}
        out({"type": "control_response", "response": {"subtype": "success", "request_id": m["request_id"], "response": r}})
    return m
def ask(tool, inp, **more):
    global rid; rid += 1; i = f"req{rid}"
    out({"type": "control_request", "request_id": i, "request": {"subtype": "can_use_tool", "tool_name": tool, "input": inp, **more}})
    while True:
        m = read()
        if m["type"] == "control_response" and m["response"]["request_id"] == i: return m["response"].get("response", {})
        if m["type"] == "control_request" and m["request"]["subtype"] == "interrupt": return None
def say(i, text):
    ev({"type": "message_start", "message": {"id": i}}); ev({"type": "content_block_start", "content_block": {"type": "text"}})
    for k in range(0, len(text), 40): ev({"type": "content_block_delta", "delta": {"type": "text_delta", "text": text[k:k + 40]}})
    ev({"type": "content_block_stop"})
    out({"type": "assistant", "message": {"id": i, "content": [{"type": "text", "text": text}], "usage": {"input_tokens": 1200, "cache_read_input_tokens": 10400, "output_tokens": 240}}})
def tool(i, name, inp, result=None, err=False):
    out({"type": "assistant", "message": {"id": "m" + i, "content": [{"type": "tool_use", "id": i, "name": name, "input": inp}]}})
    if result is not None: out({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": i, "content": result, "is_error": err}]}})
n = 0
def turn(text):
    global n; n += 1; p = str(n)
    out({"type": "system", "subtype": "init", "session_id": "0a0a0a0a-0000-4000-8000-000000000009"})
    if "crash" in text: sys.stderr.write("fatal: out of paper\n"); sys.stderr.flush(); os._exit(3)
    if "error" in text: return out({"type": "result", "subtype": "error_during_execution", "is_error": True, "result": "Something broke"})
    if "odd" in text:
        out({"type": "control_request", "request_id": "odd1", "request": {"subtype": "hook_callback"}}); read()
    elif "cancel" in text:
        out({"type": "control_request", "request_id": "c1", "request": {"subtype": "can_use_tool", "tool_name": "Bash", "input": {"command": "ls"}}})
        out({"type": "control_cancel_request", "request_id": "c1"})
    elif "slow" in text:
        ev({"type": "message_start", "message": {"id": "s" + p}}); ev({"type": "content_block_start", "content_block": {"type": "text"}}); ev({"type": "content_block_delta", "delta": {"type": "text_delta", "text": "Working"}})
        while True:
            m = read()
            if m["type"] == "control_request" and m["request"]["subtype"] == "interrupt": break
    elif "question" in text:
        r = ask("AskUserQuestion", {"questions": [{"header": "Table style", "question": "Which table style should I use?", "options": [{"label": "booktabs", "description": "Horizontal rules only"}, {"label": "Grid", "description": "Lines around every cell"}]}]})
        say("q" + p, "You said: " + json.dumps((r or {}).get("updatedInput", {}).get("answers", r)))
    elif "plan" in text:
        ask("ExitPlanMode", {"plan": "## Plan\n\n1. Shorten the abstract\n2. Add units to `tab:periods`\n3. Compile and check the log"})
    elif "big" in text:
        for k in range(400): say(f"b{p}-{k}", f"Paragraph {k} with **bold** and `code`.\n\n- a\n- b\n\n```\nline {k}\n```\n")
    else:
        ev({"type": "message_start", "message": {"id": "t" + p}}); ev({"type": "content_block_start", "content_block": {"type": "thinking"}})
        ev({"type": "content_block_delta", "delta": {"type": "thinking_delta", "thinking": "The abstract is in main.tex."}}); ev({"type": "content_block_stop"})
        f = os.getcwd() + "/main.tex"
        say("a" + p, "I will make the abstract **shorter**. First I look at the file:")
        tool("r" + p, "Read", {"file_path": f}, "     1\t\\documentclass{article}")
        tool("e" + p, "Edit", {"file_path": f, "old_string": "  We measure the period and the damping of a simple pendulum and compare\n  both with the linear model.", "new_string": "  We compare the period and the damping of a pendulum with the linear model."}, "ok")
        say("d" + p, "Done. What changed:\n\n- one sentence instead of two\n- the number `\\SI{2}{\\percent}` stays\n\n```latex\nWe compare the period and the damping of a pendulum with the linear model.\n```\n\nShall I run a check?")
        if "perm" in text:
            c = {"command": "latexmk -pdf -interaction=nonstopmode main.tex", "description": "Compile the document"}
            tool("b" + p, "Bash", c); r = ask("Bash", c, permission_suggestions=[{"type": "addRules", "rules": [{"toolName": "Bash", "ruleContent": "latexmk:*"}], "behavior": "allow", "destination": "session"}])
            ok = bool(r) and r.get("behavior") == "allow"
            out({"type": "user", "message": {"content": [{"type": "tool_result", "tool_use_id": "b" + p, "content": "Output written on main.pdf" if ok else (r or {}).get("message", "stopped"), "is_error": not ok}]}})
    out({"type": "rate_limit_event", "rate_limit_info": {"unifiedWindows": {"five_hour": {"utilization": 0.42}}}})
    out({"type": "result", "subtype": "success", "is_error": False, "result": "", "permission_denials": []})
while True:
    m = read()
    if m["type"] == "user":
        c = m["message"]["content"]; turn(c if isinstance(c, str) else " ".join(x.get("text", "") for x in c))
