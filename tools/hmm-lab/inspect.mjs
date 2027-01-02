// Run against serve.py. Emit one compact JSON record per material and method.
import { parseArgs } from 'node:util';
import { readFileSync } from 'node:fs';
import { algorithms, classic, client, methods, packed } from './compare.mjs';

// The same local computation as the browser worker, without starting a browser,
// loading Three.js or running parallel jobs. Only load code from this checkout.
async function localMesher() {
  const html=readFileSync(new URL('./static version/index.html',import.meta.url),'utf8');
  const code=html.split('<script type="text/plain" id="mesher-source">')[1].split('</script>')[0];
  const source=code+'\nexport { makeField, corpusMeshers, pack };';
  const { makeField, corpusMeshers, pack }=await import('data:text/javascript;base64,'+Buffer.from(source).toString('base64'));
  return ({ field, mode, tolerance, budget })=>{
    const input=makeField(field);
    const start=performance.now();
    const mesh=corpusMeshers[mode](input,tolerance*255,budget);
    return { buffer:pack(field,mesh,1,performance.now()-start), route:mesh.description };
  };
}

const { values, positionals } = parseArgs({
  allowPositionals: true,
  options: {
    source: { type:'string', default:'authored' },
    xy: { type:'boolean' },
    modes: { type:'string', default:'0,4' },
    size: { type:'string', default:'256' },
    budget: { type:'string', default:'2048' },
    tolerance: { type:'string', default:'0.16' },
    port: { type:'string', default:'8765' },
  },
});
const modes=values.modes.split(',').map(token=>{
  if (/^js\d+$/.test(token) && classic[Number(token.slice(2))]) return token;
  if (/^\d+$/.test(token) && algorithms[Number(token)]) return Number(token);
  throw Error('Use comma-separated client modes 0–5 or JS modes js0–js12');
});
const local=modes.some(mode=>typeof mode==='string') ? await localMesher() : undefined;
const api = client('http://127.0.0.1:'+Number(values.port),local);
const list = await api.corpus();
if (!['authored','n','nh','rend2','vision','three','directx'].includes(values.source)) {
  throw Error('Unknown normal source');
}
const names = positionals.length ? positionals : ['desert/crate2_lid','desert/t_rockwall1'];
for (const name of names) {
  const material = list.find(m=>m.shader===name || m.shader==='textures/'+name);
  try {
    if (!material) throw Error('Unknown material');
    const source = values.source!=='authored' ? values.source : material.nh ? 'nh' : 'n';
    if ((source==='n'||source==='nh') && !material[source]) throw Error('Missing '+methods[source]);
    const channel = !values.xy && packed.includes(source) ? 'alpha' : 'normal';
    const map = await api.map(material,source);
    const field = await api.field(map,channel,Number(values.size));
    const info = { shader:material.shader, category:material.category, source, channel,
      width:field.width, height:field.height };
    for (const mode of modes) {
      try {
        const mesh = await api.mesh(field,mode,Number(values.tolerance),Number(values.budget));
        console.log(JSON.stringify({ ...info, ...mesh.summary }));
      } catch (error) {
        console.error(JSON.stringify({ ...info, mode, error:error.message }));
        process.exitCode=1;
      }
    }
  } catch (error) {
    console.error(JSON.stringify({ name, error:error.message }));
    process.exitCode=1;
  }
}
