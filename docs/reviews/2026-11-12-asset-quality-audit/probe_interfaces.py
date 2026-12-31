"""Read-only inventory and isolated stdio MCP probes; no live server is touched."""
from pathlib import Path
import hashlib, json, subprocess, re

ROOT = Path(__file__).resolve().parent
SYNTH = ROOT.parents[2]

def save(name, value):
    (ROOT / name).write_text(json.dumps(value, indent=2, ensure_ascii=False), encoding="utf-8")

def run(argv, **kwargs):
    p = subprocess.run([str(a) for a in argv], capture_output=True, encoding="utf-8", errors="replace", timeout=90, cwd=SYNTH, **kwargs)
    return {"returncode": p.returncode, "stdout": p.stdout, "stderr": p.stderr}

inventory = {}
for target in ("target", "target-prod", "target-gap-review"):
    exe = SYNTH / target / "debug/synth.exe"
    entry = {"path": str(exe), "sha256": hashlib.sha256(exe.read_bytes()).hexdigest()}
    for cmd in ("operations", "mcp-tools", "capabilities"):
        r = run([exe, cmd])
        save(f"{target}-{cmd}.json", r)
        try:
            data = json.loads(r["stdout"])
            entry[cmd] = {k: data[k] for k in ("count", "total_tools", "synth_tools", "qualia_engine_tools", "admitted_morphisms") if k in data}
            if cmd == "mcp-tools":
                entry[cmd]["names"] = [t["name"] for t in data["tools"]]
        except ValueError:
            entry[cmd] = {"error": r["stderr"]}
    inventory[target] = entry
save("binary-inventory.json", inventory)

source = '''requires [capability("capability.invoke")];
let m = capability.invoke("hypermedia.manifold.revolve", {points:[[0.05,0.0],[1.0,0.0],[0.8,1.0],[0.05,1.2]],segments:24});
let b = capability.invoke("hypermedia.manifold.compile_10d", {mesh:m});
let asset = {files:[{key:"probe.10d",resource:b}]};'''
calls = [
    ("catalog_hypermedia", "vibe_catalog", {"prefix":"hypermedia.","limit":500}),
    ("invoke_hypermedia", "vibe_invoke", {"id":"hypermedia.locus.construct","args":{"shape":"circle","radius":1.0,"segments":16}}),
    ("eval_hypermedia", "vibe_eval", {"source":source}),
    ("produce_hypermedia", "synth_produce_present", {"source":source}),
    ("produce_inputs", "synth_produce_present", {"source":source,"inputs":[]}),
    ("anatomy_catalog", "living_world_anatomy", {"op":"catalog","scale":5}),
    ("cosmic_profile", "cosmic_coordinates", {"op":"celestial_profile","body":"earth"}),
    ("cosmic_total_z_3", "cosmic_coordinates", {"op":"healpix","x":1,"y":2,"total_z":3,"nside":64}),
    ("cosmic_total_z_900", "cosmic_coordinates", {"op":"healpix","x":1,"y":2,"total_z":900,"nside":64}),
    ("cosmic_z_900", "cosmic_coordinates", {"op":"healpix","x":1,"y":2,"z":900,"nside":64}),
]
messages = [{"jsonrpc":"2.0","id":"init","method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"local-quality-audit","version":"1"}}}, {"jsonrpc":"2.0","method":"notifications/initialized"}]
for ident, name, args in calls:
    messages.append({"jsonrpc":"2.0","id":ident,"method":"tools/call","params":{"name":name,"arguments":args}})
result = run([SYNTH / "target-gap-review/debug/synth.exe", "mcp"], input="".join(json.dumps(m)+"\n" for m in messages))
save("mcp-probes-raw.json", {"requests":messages,"execution":result})
responses = [json.loads(line) for line in result["stdout"].splitlines() if line.startswith("{")]
save("mcp-probes.json", responses)
print(json.dumps({"binaries":{k:{c:{kk:vv for kk,vv in v[c].items() if kk != 'names'} for c in ("operations","mcp-tools")} for k,v in inventory.items()},"responses":[{"id":r.get("id"),"error":r.get("error"),"isError":r.get("result",{}).get("isError"),"data":r.get("result",{}).get("structuredContent")} for r in responses]}, indent=2))
