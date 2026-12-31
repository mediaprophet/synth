"""Local, create-only production probes. Each execution creates a fresh evidence run."""
from pathlib import Path
from datetime import datetime
import json, subprocess, hashlib, struct, uuid

ROOT = Path(__file__).resolve().parent
SYNTH = ROOT.parents[2]
RUN = ROOT / ("run-" + datetime.now().strftime("%Y%m%d-%H%M%S") + "-" + uuid.uuid4().hex[:6])
RUN.mkdir()
EXE = SYNTH / "target-gap-review/debug/synth.exe"
HEADER = 'requires [capability("capability.invoke")];\n'
records = []

def produce(name, body, inputs=(), expected=True):
    source = RUN / (name + ".vibe")
    source.write_text(HEADER + body, encoding="utf-8")
    args = [str(EXE), "produce", "--source", str(source), "--out", str(RUN / (name + ".hmc")), "--export-dir", str(RUN / name)]
    for key, kind, path in inputs:
        args.extend(["--input", key, kind, str(path)])
    try:
        p = subprocess.run(args, cwd=SYNTH, capture_output=True, encoding="utf-8", errors="replace", timeout=180)
        result = {"name":name,"expected_success":expected,"returncode":p.returncode,"stdout":p.stdout,"stderr":p.stderr,"command":args}
    except subprocess.TimeoutExpired:
        result = {"name":name,"expected_success":expected,"timeout_seconds":180,"command":args}
    result["outputs"] = {str(p.relative_to(RUN/name)):hashlib.sha256(p.read_bytes()).hexdigest() for p in (RUN/name).rglob("*") if p.is_file()} if (RUN/name).exists() else {}
    records.append(result)
    (RUN / "results.json").write_text(json.dumps(records,indent=2),encoding="utf-8")
    print(name, result.get("returncode", "timeout"), result.get("stderr", "")[:450], flush=True)

mesh = 'let m = capability.invoke("hypermedia.manifold.revolve", {points:[[0.08,-1.0],[0.6,-0.5],[0.95,0.3],[0.55,0.9],[0.08,1.0]],segments:32});\n'
produce("assembly_materials", mesh + '''
let a = capability.invoke("hypermedia.manifold.sweep_assembly_profile", {parts:[
 {key:"body",mesh:m,color:[0.65,0.12,0.08,1.0],roughness:0.3,metallic:0.0},
 {key:"branch",shape:"torus",radius:0.45,minor_radius:0.12,translation:[0.0,1.0,0.0],rotation:[1.57,0.0,0.0],color:[0.12,0.25,0.7,1.0],roughness:0.15}
]});
let s = capability.invoke("hypermedia.surface.compile_bsdf_graph",{closure:"random_walk_sss",preview_size:128,metallic:0.0,base_color:[0.65,0.12,0.08]});
let sp = capability.invoke("hypermedia.radiance.encode_rgba_png",{image:s.preview_rgba});
let asset = {files:[{key:"assembly.10d",resource:a.container_10d},{key:"assembly.png",resource:a.turntable_png},{key:"assembly.svg",resource:a.blueprint_svg},{key:"sss.png",resource:sp},{key:"sss.json",resource:s.bsdf_json}]};
''')
produce("material_binding_refused", mesh + 'let b = capability.invoke("hypermedia.manifold.compile_10d_pbr",{mesh:m,roughness:0.2}); let asset={files:[{key:"m.10d",resource:b}]};', expected=False)
produce("rig_binding_refused", mesh + 'let r = capability.invoke("hypermedia.kinetics.rig_biomechanical_archetype",{mesh:m}); let asset={files:[]};', expected=False)
produce("flora", '''let b=capability.invoke("hypermedia.manifold.compile_botanical_organ_10d",{scale:4,peel_01:0.5});
let asset={files:[{key:"leaf.10d",resource:b.container_10d},{key:"leaf.png",resource:b.turntable_png},{key:"leaf.svg",resource:b.blueprint_svg}]};''')
produce("terrain", '''let t=capability.invoke("hypermedia.geodesy.sculpt_terrain",{tile_resolution:32,base_height_m:350.0,strokes:[{op:"raise",x:16.0,y:16.0,radius:12.0,strength:20.0,falloff:"gaussian"}],width:128,height:128});
let png=capability.invoke("hypermedia.radiance.encode_rgba_png",{image:t.relief_rgba});
let er=capability.invoke("hypermedia.manifold.erode_geomorphic_heightfield",{grid_size:32});
let terrain=capability.invoke("hypermedia.manifold.compile_10d_pbr",{mesh:er.mesh});
let asset={files:[{key:"sculpt-relief.png",resource:png},{key:"separate-erosion.10d",resource:terrain}]};''')
produce("ui", '''let l=capability.invoke("hypermedia.layout.solve_box_tree",{width:640.0,height:360.0,direction:"column",padding:16.0,gap:12.0,grid_columns:2,boxes:[{id:"nav",role:"header",label:"LOCAL ASSET STUDIO",state:"default"},{id:"tools",role:"panel",label:"GEOMETRY",state:"focus"},{id:"view",role:"canvas",label:"MODEL REVIEW",state:"active"},{id:"export",role:"button",label:"PRODUCE HMC",state:"hover"}]});
let t=capability.invoke("hypermedia.layout.bind_theme_scope",{scope:"app",mode:"holosonic-dark",corner_radius:10.0});
let r=capability.invoke("hypermedia.layout.render_ui_sheet",{layout:l,theme:t,scale:1.0});
let p=capability.invoke("hypermedia.radiance.encode_rgba_png",{image:r});
let s=capability.invoke("hypermedia.layout.project_ui_svg",{layout:l,theme:t});
let asset={files:[{key:"ui.png",resource:p},{key:"ui.svg",resource:s}]};''')

# GLBs differ only in attributes which the lower-level importer supports.
def glb(label, uv, color):
    positions = [-1.,-1.,0., 1.,-1.,0., 1.,1.,0., -1.,1.,0.]
    normals = [0.,0.,1.]*4
    chunks=[struct.pack('<12f',*positions),struct.pack('<12f',*normals),struct.pack('<8f',*uv),struct.pack('<6H',0,1,2,0,2,3)]
    views=[]; data=b''
    for chunk in chunks:
        views.append({'buffer':0,'byteOffset':len(data),'byteLength':len(chunk)})
        data+=chunk
    obj={'asset':{'version':'2.0'},'buffers':[{'byteLength':len(data)}],'bufferViews':views,
         'accessors':[{'bufferView':0,'componentType':5126,'count':4,'type':'VEC3','min':[-1,-1,0],'max':[1,1,0]}, {'bufferView':1,'componentType':5126,'count':4,'type':'VEC3'}, {'bufferView':2,'componentType':5126,'count':4,'type':'VEC2'}, {'bufferView':3,'componentType':5123,'count':6,'type':'SCALAR'}],
         'materials':[{'pbrMetallicRoughness':{'baseColorFactor':color,'roughnessFactor':0.3,'metallicFactor':0.0}}],
         'meshes':[{'primitives':[{'attributes':{'POSITION':0,'NORMAL':1,'TEXCOORD_0':2},'indices':3,'material':0}]}],
         'nodes':[{'mesh':0}],'scenes':[{'nodes':[0]}],'scene':0}
    j=json.dumps(obj,separators=(',',':')).encode(); j+=b' '*((-len(j))%4); data+=b'\0'*((-len(data))%4)
    binary=struct.pack('<III',0x46546c67,2,12+8+len(j)+8+len(data))+struct.pack('<II',len(j),0x4e4f534a)+j+struct.pack('<II',len(data),0x004e4942)+data
    path=RUN/(label+'.glb'); path.write_bytes(binary); return path
for label,uv,color in [('red',[0,0,1,0,1,1,0,1],[1,0,0,1]),('blue',[1,1,0,1,0,0,1,0],[0,0,1,1])]:
    path=glb(label,uv,color)
    produce('import_'+label, 'let m=capability.invoke("hypermedia.manifold.import_mesh",{input:"fixture.glb",format:"glb"}); let b=capability.invoke("hypermedia.manifold.compile_10d_pbr",{mesh:m}); let asset={files:[{key:"import.10d",resource:b}]};', [('fixture.glb','glb',path)])

for label in ('replay_a','replay_b'):
    produce(label,mesh+'let b=capability.invoke("hypermedia.manifold.compile_10d_pbr",{mesh:m}); let asset={files:[{key:"mesh.10d",resource:b}]};')
checks={'attribute_outputs_identical':(RUN/'import_red/import.10d').read_bytes()==(RUN/'import_blue/import.10d').read_bytes(), 'repeat_hmc_identical':(RUN/'replay_a.hmc').read_bytes()==(RUN/'replay_b.hmc').read_bytes()}
(RUN/'checks.json').write_text(json.dumps(checks,indent=2),encoding='utf-8')
(ROOT/'latest-asset-run.txt').write_text(str(RUN),encoding='utf-8')
print(json.dumps({'run':str(RUN),'checks':checks}))
