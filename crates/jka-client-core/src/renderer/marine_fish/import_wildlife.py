"""Bake the supplied marine GLBs and Unity texture exports into DinurdoJK wildlife packs.

Run alongside import_reef_fish.py with numpy, scipy, meshoptimizer, Pillow, imageio-ffmpeg and etcpak.
The order in wildlife.csv is append-only within each pack (catchable fish first).
"""
from pathlib import Path
import argparse
import csv
import json
import struct
import zipfile

import etcpak
import numpy as np
from PIL import Image, ImageChops
from scipy.spatial.transform import Rotation
import import_reef_fish as reef


def read_glb(p):
    if p.suffix == '.gltf':
        d, b, size = json.loads(p.read_bytes()), p.with_suffix('.bin').read_bytes(), -28
    else:
        b = p.read_bytes()
        size = struct.unpack_from('<I', b, 12)[0]
        d = json.loads(b[20:20+size])

    def acc(i):
        a = d['accessors'][i]
        v = d['bufferViews'][a['bufferView']]
        offset = 28 + size + v['byteOffset']
        return np.frombuffer(b[offset:offset+v['byteLength']], {5126:'f',5123:'H',5125:'I'}[a['componentType']]).reshape(a['count'],-1)

    return d, acc


def pose(d, acc, clip=None):
    tracks = {}
    count, seconds = 1, 1.
    if clip:
        seconds = max(d['accessors'][s['input']]['max'][0] for s in clip['samplers'])
        count = max(2, round(seconds * 24))
        time = np.arange(count) * seconds / count
        for ch in clip['channels']:
            target = ch['target']
            s = clip['samplers'][ch['sampler']]
            x, y = acc(s['input']).ravel(), acc(s['output'])
            tracks[target['node'],target['path']] = np.stack([np.interp(time,x,v) for v in y.T],1)
    world = []
    parents = {child:i for i,n in enumerate(d['nodes']) for child in n.get('children',[])}
    for i,n in enumerate(d['nodes']):
        def value(key, default):
            return tracks.get((i,key), np.array(n.get(key,default),ndmin=2))
        local = np.tile(np.eye(4),(count,1,1))
        local[:,:3,:3] = Rotation.from_quat(value('rotation',[0,0,0,1])).as_matrix()*value('scale',[1,1,1])[:,None,:]
        local[:,:3,3] = value('translation',[0,0,0])
        world.append(world[parents[i]] @ local if i in parents else local)
    mats = []
    for skin in d.get('skins',[]):
        ibm = acc(skin['inverseBindMatrices']).reshape(-1,4,4).transpose(0,2,1)
        mats.append(np.stack([world[j] for j in skin['joints']],1) @ ibm)
    return np.concatenate(mats,1), seconds


def parts(d, acc):
    result = []
    for node in d['nodes']:
        if 'mesh' not in node:
            continue
        prim = d['meshes'][node['mesh']]['primitives']
        a = prim[0]['attributes']
        pos = acc(a['POSITION'])
        offset = sum(len(s['joints']) for s in d.get('skins',[])[:node.get('skin',0)])
        p = dict(pos=pos, nor=acc(a['NORMAL']), uv=acc(a['TEXCOORD_0']),
                 idx=np.concatenate([acc(pr['indices']).ravel() for pr in prim]).astype('u4'))
        if 'skin' in node:
            p.update(jn=acc(a['JOINTS_0']).astype(int)+offset, w=acc(a['WEIGHTS_0']))
        result.append(p)
    return result


def skinned(ps, m):
    return np.vstack([np.einsum('vj,vjik,vk->vi', p['w'], m[p['jn'],:3,:], np.c_[p['pos'],np.ones(len(p['pos']))]) for p in ps])

# Source school meshes are rigid. Bind them once at import so both fishing and
# the instanced shader can use the same skin format, including fights and flaps.
def school(ps, mode):
    swimming = mode not in ('bed','drift')
    count = 9 if swimming else 1
    for p in ps:
        u = np.clip(.5-p['pos'][:,2],0,1)*(count-1)
        i = np.floor(u).astype(int)
        p['jn'] = np.stack([i,np.minimum(i+1,count-1),i,i],1)
        p['w'] = np.stack([1-(u-i),u-i,u*0,u*0],1)
    for rate, amp in [(1.0,.095),(1.4,.14)] if swimming else [(1.,0)]:
        frames = 36 if swimming else 1
        m = np.tile(np.eye(4),(frames,count,1,1))
        t = np.arange(frames)[:,None] * (np.pi*2/frames)
        u = np.linspace(0,1,count)
        x = amp*u**2*np.sin(t-u*4)
        if swimming:
            angle = -np.arctan(np.gradient(x,1/(count-1),axis=1))
            m[:,:,:3,:3] = Rotation.from_euler('y',angle.ravel()).as_matrix().reshape(frames,count,3,3)
            m[:,:,0,3] = x - m[:,:,0,2]*(.5-u)
            m[:,:,2,3] = (1-m[:,:,2,2])*(.5-u)
        yield m,1.5/rate,int(rate>1)*3


def role(name):
    s = name.lower()
    if any(x in s for x in ('180','attack','kill','eaten','hunt','dying','reset','side_fwd','lure','inspect','breach')):
        return None
    if not any(x in s for x in ('swim','sprint','idle','startle','rest','flee','glide')):
        return None
    s = s[s.index('swim'):] if 'swim' in s else s.split('01_')[-1]
    if 'lft' in s or 'left' in s: return 1
    if 'right' in s or 'fwdrt' in s or '_rt' in s: return 2
    if any(x in s for x in ('sprint','flee','startle')): return 3
    if 'dwn' in s or 'down' in s: return 4
    if 'up' in s: return 5
    if 'idle' in s or 'rest' in s: return 6
    return 0


def motion(d, acc, ps, mode, name):
    if not d.get('skins') or name == 'BogaFish':
        # The only skinned boga is posed as prey. Use the free-swimming school mesh instead.
        vertices = np.vstack([p['pos'] for p in ps])
        centre = (vertices.min(0)+vertices.max(0))*.5
        for p in ps:
            p['pos'] = ((p['pos']-centre)/np.ptp(vertices,axis=0).max()).astype('f')
        yield from school(ps,mode)
        return
    clips = d.get('animations') or [None]
    for i,clip in enumerate(clips):
        kind = role(clip['name']) if i else 0
        if kind is None: continue
        m, duration = pose(d,acc,clip)
        if i == 0:
            v = skinned(ps,m[0])
            centre = (v.max(0)+v.min(0))*.5
            length = np.ptp(v,axis=0).max() if mode in ('drift','bed') else np.ptp(v[:,2])
            # Bake the model-space unit conversion into the vertices to keep
            # half-float transforms well conditioned, including the tiny jelly.
            scale = np.linalg.norm(m[0,:,:3,0],axis=1).mean()/length
            # Weighted per-bone sums give the centroid at any frame without
            # re-skinning every vertex, even for long sprint clips.
            contributions = np.zeros((m.shape[1],4))
            for p in ps:
                positions = np.c_[p['pos'],np.ones(len(p['pos']))]
                np.add.at(contributions,p['jn'],positions[:,None,:]*p['w'][:,:,None])
            contributions /= len(v)
            origin = v.mean(0)
        # Remove large root excursions independently of loop duration, leaving
        # small swimming oscillations intact. Steering supplies world travel.
        travel = np.einsum('fjik,jk->fi',m[:,:,:3,:],contributions)-origin
        excess = np.maximum(0,1-.035*length/np.maximum(np.linalg.norm(travel,axis=1),1e-8))
        m[:,:,:3,3] -= centre + (travel*excess[:,None])[:,None,:]
        m[:,:,:3,:] /= length
        m[:,:,:3,:3] /= scale
        # Exclude clips authored for a different rest pose or paired interaction.
        if i and (abs(m[:,:,:3,3]).max()>4 or not np.isfinite(m).all()): continue
        if len(m)>4:
            seam = min(len(m)//5,10)
            w = np.linspace(0,1,seam+1)[1:,None,None,None]
            m[-seam:] += (m[:1]-m[-1:])*w*w*(3-2*w)
        yield m,duration,kind
    for p in ps:
        p['pos'] = (p['pos']*scale).astype('f')


def geometry(d, acc, mode, name):
    ps = parts(d,acc)
    clips = [(m[:,:,:3].astype('<f2'),seconds,kind) for m,seconds,kind in motion(d,acc,ps,mode,name)]
    levels = []
    for parts_lod in reef.build_lods(0,ps):
        vertices, indices, offset = [], [], 0
        for p in parts_lod:
            v,ix = reef.pack_vertices(p,1.,0)
            vertices.append(v)
            indices.append(ix+offset)
            offset += len(v)
        assert offset<65535
        levels.append((np.concatenate(vertices),np.concatenate(indices).astype('<u2')))
    return levels, clips


def binary(fish):
    # WLF1: fixed rig and LOD tables, variable clip table, then vertices,
    # u16 triangle indices and frame-major 3x4 binary16 skin matrices.
    rigs, tracks, vs, ix, ms = [], [], [], [], []
    nv = ni = nm = 0
    for levels, clips in fish:
        rigs.extend([clips[0][0].shape[1],len(tracks),len(clips)])
        for m,duration,kind in clips:
            assert duration>0 and np.isfinite(m).all()
            tracks.append(struct.pack('<IIfI',nm,len(m),duration,kind))
            ms.append(m.tobytes())
            nm += len(m)*m.shape[1]
        for v,i in levels:
            rigs.extend([nv,ni,len(i)])
            vs.append(v.tobytes())
            ix.append(i.tobytes())
            nv += len(v)
            ni += len(i)
    return (struct.pack('<4s5I',b'WLF1',len(fish),len(tracks),nv,ni,nm)
            + np.array(rigs,'<u4').tobytes()+b''.join(tracks)+b''.join(vs)
            + b''.join(ix)+b'\0'*(ni%2*2)+b''.join(ms))


def encode(im,normal=False):
    out = []
    while True:
        w = max(4,im.width)
        raw = im.resize((w,w)).tobytes() if im.width<4 else im.tobytes()
        out.append((etcpak.compress_bc5 if normal else etcpak.compress_bc3)(raw,w,w))
        if im.width==1: break
        im = im.resize((im.width//2,)*2,Image.Resampling.BOX)
    return b''.join(out)


def maps(root, tex, d, name):
    material = d['materials'][0]['extras']
    slots = material['unityTextures']
    def image(key,size):
        with Image.open(root/tex[slots[key]]) as im:
            return im.convert('RGBA').resize((size,size),Image.Resampling.LANCZOS)
    color = image('_Diffuse' if '_Diffuse' in slots else '_MainTex',1024)
    normal = image('_Normal' if '_Normal' in slots else '_Normals',512)
    r,g,b,a = normal.split()
    # Unity RG/AG unpacking works for both BC5 and DXT5nm. The nominal
    # white channel in a compressed map need not be exactly 255.
    normal = Image.merge('RGBA',(ImageChops.multiply(r,a),g,b,r))
    key = material['unityObject'].replace('sharedassets','s').replace('resources','res').replace('.assets#','-')
    saved = json.loads(next((root/'Materials').glob('*__'+key+'.json')).read_bytes())['m_SavedProperties']
    colors = dict(saved['m_Colors'])
    floats = dict(saved['m_Floats'])
    glow = np.zeros((512,512,4),'u1')
    glow[:,:,3] = 255
    # The green channel in the MER maps is the emission mask. MR maps
    # have no such channel. The jelly and shark use dedicated textures.
    if name in ('MoonJellyfish','BogaFish','SwellShark'):
        channel = {'MoonJellyfish':'_EmissionTex','BogaFish':'_Emission','SwellShark':'_GlowPattern'}[name]
        mask = np.asarray(image(channel,512))[:,:,0].astype(float)
        if name=='MoonJellyfish':
            mask *= .35+.65*np.asarray(image('_EmissionMask',512))[:,:,0]/255.
    else:
        channel = '_METR' if '_METR' in slots else '_Metallic'
        mask = np.asarray(image(channel,512))[:,:,1] if channel in slots and '_MER' in tex[slots[channel]] else None
    tint = colors.get('_EmissiveTint') or colors.get('_EmissionColor')
    if name=='SwellShark':
        tint = dict(r=.04,g=.9,b=.25)  # visible fluorescence even with the source glow toggle off
    if mask is not None and tint:
        gain = floats.get('_EmissiveIntensity',floats.get('_EmissionPower',1))
        rgb = mask[:,:,None]*np.array([tint[k] for k in 'rgb'])*min(3,max(.65,gain))
        if name=='CombJelly':
            rgb += mask[:,:,None]*np.asarray(image('_FrillGradient',512))[:,:,:3]/255.
        glow[:,:,:3] = np.clip(rgb,0,255).astype('u1')
    if name in ('MoonJellyfish','CombJelly','AtollaJelly'):
        opacity = image('_TextureSample0',512).getchannel(0) if name=='CombJelly' else color.getchannel(3).resize((512,512))
        glow[:,:,3] = np.clip(90+np.array(opacity)*.45,0,255)
        color.putalpha(255)
    return encode(color),encode(normal,True),encode(Image.fromarray(glow))

def main():
    import subprocess
    import imageio_ffmpeg
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument('root',type=Path)
    parser.add_argument('output',type=Path)
    args = parser.parse_args()
    root = args.root
    roster = list(csv.DictReader(Path(__file__).with_name('wildlife.csv').read_text(encoding='utf-8-sig').splitlines()))
    tex = {x['To key']:x['Texture file'] for x in csv.DictReader((root/'Materials.csv').read_text(encoding='utf-8-sig').splitlines())}
    models = {p.stem:p for group in ['Science log','Additional'] for p in (root/'Models'/group).glob('*.glb')}
    models['BogaFish'] = root/'Meshes/BogaFish_Body__res-1326.gltf'
    assert {r['entry'] for r in roster} <= models.keys()
    with zipfile.ZipFile(args.output,'w',zipfile.ZIP_DEFLATED,compresslevel=6) as z:
        for group,rows in [('pelagic',roster[:37]),('fauna',roster[37:])]:
            geo, layers = [], []
            for row in rows:
                name = row['entry']
                d,acc = read_glb(models[name])
                geo.append(geometry(d,acc,row['mode'],name))
                layers.append(maps(root,tex,d,name))
                print(name, len(geo[-1][1]),flush=True)
            z.writestr(f'models/fish/{group}.bin',binary(geo))
            for ix,label in enumerate(['albedo','normal','glow']):
                dds = reef.dds(1024 if ix==0 else 512,[l[ix] for l in layers],
                               'bc5' if ix==1 else 'bc3',[78,83,77][ix])
                z.writestr(f'textures/fish/{group}_{label}.dds',dds)
        z.write(root/'Effects/Ink/FX_Smoke_D.png', 'textures/fish/ink.png', compress_type=zipfile.ZIP_STORED)
        for p in sorted((root/'Sounds').glob('*.wav')):
            data = subprocess.check_output([imageio_ffmpeg.get_ffmpeg_exe(),'-loglevel','error',
                '-i',str(p),'-vn','-c:a','libvorbis','-q:a','4','-f','ogg','pipe:1'])
            z.writestr('sound/marine/'+p.stem.lower()+'.ogg',data)
    print(args.output,args.output.stat().st_size)


if __name__=='__main__':
    main()

