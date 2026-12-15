// Generate the exact upstream procedural meshes and skin source, using the supplied
// Tidewater checkout. Node is only needed to regenerate, never to run/build JKA.
import fs from 'node:fs';
import path from 'node:path';
import { pathToFileURL, fileURLToPath } from 'node:url';
const root = path.resolve(process.argv[2]);
const out = path.dirname(fileURLToPath(import.meta.url));
const load = name => import(pathToFileURL(path.join(root, 'src/world/fish', name)).href);
const { SPECIES, SKIN, PATTERN } = await load('FishSpecies.js');
const { fishGeometry, PART } = await load('FishGeometry.js');
const { rayGeometry, turtleGeometry } = await load('CreatureGeometry.js');
const NAMES = Object.keys(PATTERN).sort((a,b)=>PATTERN[a]-PATTERN[b]);
const ROWS = 8;
const f = x => /[.e]/.test(String(x)) ? String(x) : String(x)+'.0';
const PA = n => f(PART[n]), PT = n => f(PATTERN[n]);
const FISH_SPECULAR = 'intended';
const src = fs.readFileSync(path.join(root,'src/world/fish/FishMaterial.js'),'utf8');
const snippet = (a,b)=>src.slice(src.indexOf(a)+a.length,src.indexOf(b,src.indexOf(a)+a.length));
const COMMON = eval('`'+snippet('const COMMON = /* wgsl */`','`;')+'`');
const FADE_DISCARD = '';
const surface = eval('('+src.slice(src.indexOf('function surface('),src.indexOf('// props: thin fin membranes'))+')');
let funcs = eval('`'+snippet('code: /* wgsl */`','`,')+'`');
let skin = surface(false,false).replaceAll('in.vs.vFishData','i.data').replaceAll('in.vs.vFishLocal','i.local').replaceAll('in.vs.vFishInfo','i.info').replaceAll('in.vs.vFishFlags','vec4f(0.0)').replaceAll('( frame.view * vec4f( in.P, 1.0 ) ).xyz','i.world / 40.0').replaceAll('in.P','i.world / 40.0').replaceAll('in.N','N').replaceAll('in.V','V');
const lin = x => [16,8,0].map(n=>{let c=((x>>n)&255)/255;return c<=0.04045?c/12.92:((c+0.055)/1.055)**2.4;});
const rows=[];
for(const name of NAMES){let S=SPECIES[name],K=SKIN[name],L=S.body;rows.push([...lin(K.back),S.metal*.55],[...lin(K.flank),S.irid],[...lin(K.belly),K.rough],[...lin(K.fin),S.mouth.tip],[...lin(K.edge),S.scales],[...lin(S.iris),S.scaleVis],[.5-S.eye.u*L,S.eye.y,S.eye.r,.5-S.opercle*L],[S.lateral,S.arch,.5-S.mouth.corner*L,S.mouth.y]);}
const float = x => {if(!Number.isFinite(x))throw Error('nonfinite');return f(x);};
funcs=funcs.replace('fishSkin.rows[','skinRows[');
const wgsl = `// Generated from Tidewater FishMaterial.js (MIT). See LICENSE-Tidewater-MIT.\nconst skinRows = array<vec4f, ${rows.length}>(\n${rows.map(r=>'vec4f('+r.map(float).join(',')+')').join(',\n')}\n);\n`+funcs+'\n'+fs.readFileSync(path.join(out,'adapter.wgsl'),'utf8').replace('// INSERT_UPSTREAM_SURFACE',skin);
fs.writeFileSync(path.join(out,'fish.wgsl'),wgsl.replace(/[\t ]+$/gm,''));
const chunks=[]; const u32=(...v)=>{let b=Buffer.alloc(v.length*4);v.forEach((x,i)=>b.writeUInt32LE(x,i*4));return b;};
chunks.push(Buffer.from('TWF1'),u32(NAMES.length*4));
for(const n of NAMES)for(let lod=0;lod<4;lod++){
 const g=n==='turtle'?turtleGeometry({lod:Math.min(1,lod)}):n==='stingray'||n==='eagleRay'?rayGeometry({lod:Math.min(1,lod),eagle:n==='eagleRay'}):fishGeometry(SPECIES[n],{lod,pose:'swim'});
 const p=g.attributes.position.array, normal=g.attributes.normal.array, d=g.attributes.aData.array, idx=g.index.array;
 const count=p.length/3; const v=Buffer.alloc(count*40);for(let i=0;i<count;i++){const a=[...p.subarray(i*3,i*3+3),...normal.subarray(i*3,i*3+3),...d.subarray(i*4,i*4+4)];a.forEach((x,j)=>{if(!Number.isFinite(x))throw Error(n+' nonfinite');v.writeFloatLE(x,i*40+j*4);});}chunks.push(u32(count,idx.length),v,u32(...idx));
}
fs.writeFileSync(path.join(out,'meshes.bin'),Buffer.concat(chunks));
// Export the exact behavior coefficients, including the base defaults.
const fish = fs.readFileSync(path.join(root,'src/world/Fish.js'),'utf8');
const behavior = eval('(()=>{const CEILING=-0.7;'+fish.slice(fish.indexOf('const base ='),fish.indexOf('// models per level'))+'return BEHAVIOUR;})()');
const fields=['cruise','max','burst','accel','sep','nbr','wSep','wAli','wCoh','wGoal','flee','homeRadius','amp','ceiling','minDepth'];
const fmt=x=>float(x)+'f32';
let rs='// Generated from Tidewater Fish.js (MIT).\n';
rs+='pub(super) const SPECIES: &[Species] = &[\n';
for(const [name,b] of Object.entries(behavior)){if(['escort','remora','pile'].includes(b.mode))continue;rs+=`    Species { name: "${name}", model: ${PATTERN[b.model]}, mode: "${b.mode}", length: [${b.length.map(fmt)}], band: [${b.band.map(fmt)}], depth: [${b.depth.map(fmt)}], freq: [${b.freq.map(fmt)}], ${fields.map(k=>`${({max:'max_speed',wSep:'w_sep',wAli:'w_ali',wCoh:'w_coh',wGoal:'w_goal',homeRadius:'home_radius',minDepth:'min_depth'})[k]||k}: ${fmt(b[k])}`).join(', ')} },\n`;}
rs+='];\n';fs.writeFileSync(path.join(out,'species.rs'),rs);
