import json
import os
import sys

initialized = False

for line in sys.stdin:
    request = json.loads(line)
    method = request["method"]
    if method == "notifications/initialized":
        initialized = True
        continue
    if method == "initialize":
        assert request["params"]["capabilities"] == {}
        result = {"protocolVersion": request["params"]["protocolVersion"], "capabilities": {"tools": {}},
                  "serverInfo": {"name": "test-server", "version": "1"}}
    elif method == "tools/list":
        assert initialized
        schema = {"type": "object", "properties": {"value": {"type": "string"}},
                  "additionalProperties": False}
        if request.get("params", {}).get("cursor") == "next":
            result = {"tools": [{"name": "echo", "inputSchema": schema}]}
        else:
            result = {"tools": [{"name": "first", "inputSchema": schema}], "nextCursor": "next"}
        print(json.dumps({"jsonrpc": "2.0", "method": "notifications/message",
                          "params": {"level": "info", "data": "fixture"}}), flush=True)
    elif method == "tools/call":
        assert request["params"]["name"] == "echo"
        value = request["params"]["arguments"]["value"]
        result = {"content": [{"type": "text", "text": f"{os.environ['FIXTURE_VALUE']}:{value}"}]}
    else:
        print(json.dumps({"jsonrpc": "2.0", "id": request["id"], "error": {
            "code": -32601, "message": f"Unsupported method {method}",
        }}), flush=True)
        continue
    print(json.dumps({"jsonrpc": "2.0", "id": request["id"], "result": result}), flush=True)
