"""Check local report links and capture evidence digests without modifying sources."""
from pathlib import Path
import re, json, hashlib, xml.etree.ElementTree as ET

root = Path(__file__).resolve().parent
errors, sources = [], {}
for name in ('REPORT.md', 'IMPLEMENTATION_PLAN.md'):
    document = root / name
    for target in re.findall(r'\]\((C:/[^)]+)\)', document.read_text(encoding='utf-8')):
        match = re.match(r'^(.*?)(?::(\d+))?$', target)
        path = Path(match[1])
        if not path.exists():
            errors.append({'document':name, 'missing':target})
            continue
        if path.is_file():
            if match[2] and int(match[2]) > len(path.read_text(encoding='utf-8').splitlines()):
                errors.append({'document':name, 'invalid_line':target})
            sources[str(path)] = hashlib.sha256(path.read_bytes()).hexdigest()

run = Path((root / 'latest-asset-run.txt').read_text(encoding='utf-8').strip())
vectors = {}
for relative in ('assembly_materials/assembly.svg', 'flora/leaf.svg', 'ui/ui.svg'):
    element = ET.parse(run / relative).getroot()
    vectors[relative] = {'root':element.tag, 'attributes':element.attrib,
        'text':[''.join(e.itertext()) for e in element.iter() if e.tag.endswith('}text')]}
for path in run.rglob('*'):
    if path.is_file():
        sources[str(path)] = hashlib.sha256(path.read_bytes()).hexdigest()

(root / 'evidence-sha256.json').write_text(json.dumps(sources, indent=2), encoding='utf-8')
(root / 'vector-inspection.json').write_text(json.dumps(vectors, indent=2), encoding='utf-8')
print(json.dumps({'link_errors':errors, 'hashed_files':len(sources), 'vectors':vectors}, indent=2))
raise SystemExit(bool(errors))
