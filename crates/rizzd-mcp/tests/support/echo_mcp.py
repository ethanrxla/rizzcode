"""A minimal stdio MCP server for rizzd's hub tests. Locked with the tests.

Tools: `lookup` (readOnlyHint) echoes its `q` argument; `mutate` (no hints)
returns an error result.
"""
import json
import sys


def reply(id_, result=None, error=None):
    msg = {"jsonrpc": "2.0", "id": id_}
    if error is not None:
        msg["error"] = error
    else:
        msg["result"] = result
    sys.stdout.write(json.dumps(msg) + "\n")
    sys.stdout.flush()


TOOLS = [
    {
        "name": "lookup",
        "description": "Look a word up.",
        "inputSchema": {"type": "object", "properties": {"q": {"type": "string"}}, "required": ["q"]},
        "annotations": {"readOnlyHint": True},
    },
    {
        "name": "mutate",
        "description": "Change something.",
        "inputSchema": {"type": "object", "properties": {}},
    },
]

for line in sys.stdin:
    line = line.strip()
    if not line:
        continue
    msg = json.loads(line)
    method = msg.get("method")
    id_ = msg.get("id")
    if id_ is None:
        continue
    if method == "initialize":
        reply(id_, {
            "protocolVersion": msg["params"]["protocolVersion"],
            "capabilities": {"tools": {}},
            "serverInfo": {"name": "echo", "version": "1.0.0"},
        })
    elif method == "tools/list":
        reply(id_, {"tools": TOOLS})
    elif method == "tools/call":
        name = msg["params"]["name"]
        args = msg["params"].get("arguments") or {}
        if name == "lookup":
            reply(id_, {"content": [{"type": "text", "text": "found " + args.get("q", "")}],
                        "structuredContent": {"q": args.get("q", "")}, "isError": False})
        elif name == "mutate":
            reply(id_, {"content": [{"type": "text", "text": "read-only filesystem"}], "isError": True})
        else:
            reply(id_, error={"code": -32602, "message": "unknown tool"})
    elif method == "ping":
        reply(id_, {})
    else:
        reply(id_, error={"code": -32601, "message": "method not found"})
