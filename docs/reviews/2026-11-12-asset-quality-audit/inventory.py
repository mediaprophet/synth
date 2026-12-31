"""Produce exhaustive catalogue snapshots, inventories and focused interface checks."""
from pathlib import Path
import json, csv, re, subprocess, hashlib
ROOT=Path(__file__).resolve().parent
S=ROOT.parents[2]; H=Path('C:/github/hypermedia-production'); Q=Path('C:/github/qualiaDB')
def captured(name):
    return json.loads(json.loads((ROOT/name).read_text(encoding='utf-8'))['stdout'])
ops=captured('target-gap-review-operations.json')['operations']
tools=captured('target-gap-review-mcp-tools.json')['tools']
providers=captured('target-gap-review-capabilities.json')
for name,data in [('operations',ops),('mcp-tools',tools),('sdk-providers',providers)]:
    (ROOT/(name+'.json')).write_text(json.dumps(data,indent=2),encoding='utf-8')
with (ROOT/'operation-routes.csv').open('w',encoding='utf-8-sig',newline='') as f:
    w=csv.DictWriter(f,fieldnames=['id','category','owner','arguments','codomain','composable_with','execution_route','retention_rule']);w.writeheader()
    for o in ops:
        w.writerow({k:o[k] for k in ['id','category','owner','arguments']}|{'codomain':o['agentic_utility']['codomain'],'composable_with':'; '.join(o['agentic_utility']['composable_with']),'execution_route':'Synth ProductionSession capability.invoke via CLI produce or synth_produce_present; not generic Poet vibe_invoke','retention_rule':'Export encoded handles explicitly; workspace handles are session local'})
with (ROOT/'mcp-interface-inventory.csv').open('w',encoding='utf-8-sig',newline='') as f:
    w=csv.DictWriter(f,fieldnames=['name','description','properties','required','action_enums','additional_properties']);w.writeheader()
    for t in tools:
        s=t.get('inputSchema',t.get('input_schema',{}));p=s.get('properties',{})
        w.writerow({'name':t['name'],'description':t['description'],'properties':'; '.join(p),'required':'; '.join(s.get('required',[])),'action_enums':json.dumps({k:v['enum'] for k,v in p.items() if 'enum'in v}),'additional_properties':s.get('additionalProperties','unspecified')})
descriptors=(H/'crates/asset-production-vibe/src/ontology/vibe_descriptors.rs').read_text(encoding='utf-8')
indices=[int(x) for x in re.findall(r'MORPHISMS\[(\d+)\]',descriptors)]
catalog=(H/'crates/asset-production-vibe/src/operations_catalog.rs').read_text(encoding='utf-8').split('#[cfg(test)]')[0]
catalog_ids=re.findall(r'\("((?:hypermedia|qualia)\.[^"]+)"',catalog)
aliases={a for o in ops for a in o['aliases']}
current={o['id'] for o in ops}
old=captured('target-operations.json')
oldops=old.get('operations',[]) if isinstance(old,dict) else old
oldids={o['id'] for o in oldops}
compositions=[{'from':o['id'],'to':x} for o in ops for x in o['agentic_utility']['composable_with'] if x not in current and x not in aliases]
summary={'runtime_operations':len(ops),'source_operations':len(catalog_ids),'source_runtime_id_difference':sorted(current.symmetric_difference(catalog_ids)), 'mcp_tools':len(tools),'provider_count':providers.get('provider_count'),'abi_descriptor_count':len(indices),'abi_omitted_operations':[o['id'] for i,o in enumerate(ops) if i not in indices],'stale_binary_operations':len(oldops),'stale_binary_missing':sorted(current-oldids),'unresolved_composable_with':compositions,'repositories':{}}
for path in [S,H,Q,Path('C:/github/etalon')]:
    summary['repositories'][str(path)]={'head':subprocess.check_output(['git','-C',str(path),'rev-parse','HEAD'],text=True).strip(),'status':subprocess.check_output(['git','-C',str(path),'status','--short'],text=True)}
(ROOT/'inventory-summary.json').write_text(json.dumps(summary,indent=2),encoding='utf-8')

source='requires [capability("capability.invoke")]; let p=capability.invoke("hypermedia.locus.construct",{shape:"circle",radius:1.0}); let s=capability.invoke("hypermedia.locus.project_svg",{profile:p}); let asset={files:[{key:"circle.svg",resource:s}]};'
calls=[('dotted_alias','synth.operations',{}),('mesh_schema','computational_geometry',{'op':'mesh_topology','vertex_count':3,'triangles':[[0,1,2]]}),('provider_geometry','geometry_manifests',{'op':'uv_atlas'}),('output_unconfigured','synth_produce_present',{'source':source,'out_hmc':'audit.hmc'}),('atlas_binding','synth_produce_present',{'source':'requires [capability("capability.invoke")]; let p=capability.invoke("hypermedia.locus.construct",{shape:"rectangle"}); let m=capability.invoke("hypermedia.manifold.extrude",{profile:p,path:[[0.0,0.0,0.0],[0.0,0.0,1.0]],caps:true}); let u=capability.invoke("hypermedia.surface.unwrap_slim",{mesh:m,mode:"atlas"}); let b=capability.invoke("hypermedia.manifold.compile_10d_pbr",{mesh:m,source_10d:u.container_10d}); let asset={files:[{key:"atlas.10d",resource:b}]};'})]
msgs=[{'jsonrpc':'2.0','id':'init','method':'initialize','params':{'protocolVersion':'2025-11-25','capabilities':{},'clientInfo':{'name':'quality-audit','version':'1'}}},{'jsonrpc':'2.0','method':'notifications/initialized'}]
msgs += [{'jsonrpc':'2.0','id':i,'method':'tools/call','params':{'name':n,'arguments':a}} for i,n,a in calls]
import os
env=os.environ.copy();env.pop('SYNTH_OUTPUT_ROOT',None)
r=subprocess.run([str(S/'target-gap-review/debug/synth.exe'),'mcp'],input=''.join(json.dumps(m)+'\n' for m in msgs),text=True,encoding='utf-8',capture_output=True,timeout=90,env=env)
responses=[json.loads(l) for l in r.stdout.splitlines() if l.startswith('{')]
(ROOT/'additional-mcp-probes.json').write_text(json.dumps({'requests':msgs,'responses':responses,'stderr':r.stderr,'returncode':r.returncode},indent=2),encoding='utf-8')
print(json.dumps({k:v for k,v in summary.items() if k!='repositories'},indent=2))
for r in responses:
    print(r.get('id'),json.dumps(r.get('error',r.get('result',{}).get('structuredContent')))[:1300])
