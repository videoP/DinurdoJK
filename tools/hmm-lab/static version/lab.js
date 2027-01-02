'use strict';
if (!benchmarkPage) {
const { algorithms, classic, client, meshName, methods, packed }=globalThis.HmmCompare;
const native=!!document.documentElement.dataset.native;
const $ = id => document.getElementById(id);
const number = id => Number($(id).value);
const api = native ? client() : { ...client(), ...HmmBrowser.client() };
const descriptions = {
  diffuse: 'Original color texture',
  rend2: 'Rend2 · Leveled height and Sobel gradients',
  vision: 'VisionJK · Smoothed luminance with material strength',
  directx: 'DirectXTex · Luminance, wrapped differences, amplitude 1',
  three: 'Three.js r71 · Red channel, clamped edges, eight face normals',
  nh: 'PBR companion · XY normals and packed height',
  n: 'PBR companion · Height recovered from XY normals',
  red: 'Single-channel displacement',
};
const generators = ['rend2','vision','directx','three'];
const wallShader='textures/quicktrip/qt_wall_insets';
const azimuth = id => number(id) * Math.PI / 180;
const percent = x => x == null ? '—' : (x*100).toFixed(2)+'%';
const slope = row => row.meanSlopeDegrees == null ? '—' : row.meanSlopeDegrees.toFixed(2)+'°';
const tilt = row => row.flatTiltDegrees == null ? '—' : row.flatTiltDegrees.toFixed(2)+'°';
const name = m => m.shader.replace(/^textures\//,'');
const authored = m => m.nh || m.n;
const starterNames=globalThis.HmmCatalog?.starters || ['textures/desert/crate2_lid',wallShader];
let starterOnly=true, visible=[];
const thumbnailUrls=[];
let materials, material, phase=1, more=false, job, viewer, result;
const cards = new Map();

function status(message='', error=false) {
  $('status').textContent = message;
  $('status').classList.toggle('error',error);
}
function element(type, text, className) {
  const node=document.createElement(type);
  if (text) node.textContent=text;
  if (className) node.className=className;
  return node;
}
async function work(task) {
  job?.abort();
  const current = job = new AbortController();
  try {
    await task(current.signal);
  } catch (error) {
    if (!current.signal.aborted) status(error.message,true);
  }
}

function options() {
  return [...['nh','n','red'].filter(k => material[k]), ...(material.diffuse ? generators : [])];
}
function channels() {
  const source=$('source').value;
  const choices = source==='red' ? [new Option('Height · red','red')] :
    [new Option('Integrate XY · client','normal')];
  if (packed.includes(source)) choices.unshift(new Option('Packed height · alpha','alpha'));
  if (source==='rend2') choices.push(new Option('Original JS · diffuse','classic'));
  $('channel').replaceChildren(...choices);
}
function highlight(){
  const gallery=$('gallery'), index=visible.indexOf(material);
  for(const [i,button] of [...gallery.children].entries())button.setAttribute('aria-pressed',i===index);
  const button=gallery.children[index];
  if(!button)return;
  const box=gallery.getBoundingClientRect(), selected=button.getBoundingClientRect();
  if(selected.left<box.left || selected.right>box.right)
    gallery.scrollLeft+=selected.left-box.left-(box.width-selected.width)/2;
  if(selected.top<box.top || selected.bottom>box.bottom)
    gallery.scrollTop+=selected.top-box.top-(box.height-selected.height)/2;
}
function selectMaterial(next,wallPreset=false) {
  material=next;
  highlight();
  const previous=$('source').value;
  $('meta').textContent=[material.category, material.shader,
    ...['nh','n'].filter(k=>material[k]).map(k=>typeof material[k]==='string' ? material[k].split('/').pop() : material[k].name)].join('  /  ');
  $('source').replaceChildren(...options().map(k => new Option(methods[k],k)));
  if (options().includes(previous)) $('source').value=previous;
  if (wallPreset) $('source').value='rend2';
  channels();
  if (wallPreset) $('channel').value='classic';
  const refs=['nh','n'].filter(k=>material[k]);
  $('refSource').replaceChildren(...refs.map(k=>new Option(methods[k],k)));
  $('refChoice').hidden=refs.length<2;
  $('referenceFile').disabled=!material.diffuse;
  cards.clear();
  $('cards').replaceChildren();
  show(phase);
}
function thumbnail(item){
  const button=element('button',null,'tile');
  const source=item.thumb||item.diffuse||item.nh||item.n||item.red;
  const label=name(item).split('/').pop();
  const kind=item.nh?(item.n?'NH + N':'NH'):item.n?'N':'';
  button.title=name(item)+' · '+item.category+(kind?' · '+kind:'');
  button.setAttribute('aria-label',button.title);
  if(typeof source==='string'||(source instanceof File&&!/\.tga$/i.test(source.name))){
    const img=element('img');
    img.alt='';
    img.loading='lazy';
    img.decoding='async';
    if(typeof source==='string')img.src=source;
    else {
      img.src=URL.createObjectURL(source);
      thumbnailUrls.push(img.src);
    }
    button.append(img);
  } else button.append(element('span','Local','localThumb'));
  if(kind)button.append(element('small',kind));
  button.append(element('span',label,'tileName'));
  button.onclick=()=>selectMaterial(item);
  return button;
}
function grid(expanded){
  $('gallery').classList.toggle('expanded',expanded);
  $('expand').setAttribute('aria-expanded',expanded);
  $('expand').textContent=expanded?'Compact view':'Show grid';
  highlight();
}
function filter(prefer,wallPreset=false) {
  const starters=starterNames.map(key=>materials.find(m=>m.shader===key)).filter(Boolean);
  if(!starters.length)starterOnly=false;
  $('starter').disabled=!starters.length;
  $('starter').textContent='Starter set · '+starters.length;
  $('allMaterials').textContent='All materials · '+materials.length;
  $('starter').setAttribute('aria-pressed',starterOnly);
  $('allMaterials').setAttribute('aria-pressed',!starterOnly);
  const collection=starterOnly?starters:materials;
  const category=$('category').value;
  visible=collection.filter(m=>!category || m.category===category);
  if(!visible.length){$('category').value='';visible=collection;}
  const paired=visible.filter(authored);
  if(!paired.length)$('paired').checked=false;
  $('paired').disabled=!paired.length;
  if($('paired').checked)visible=paired;
  $('materialCount').textContent=visible.length+(visible.length===1?' texture':' textures')+' · '+paired.length+' with authored normals';
  $('mapCount').textContent='NH · normal + height     N · normal';
  for(const url of thumbnailUrls)URL.revokeObjectURL(url);
  thumbnailUrls.length=0;
  $('gallery').replaceChildren(...visible.map(thumbnail));
  $('prev').disabled=$('next').disabled=visible.length<2;
  const next=visible.includes(materials[prefer])?materials[prefer]:visible[0];
  selectMaterial(next,wallPreset);
}
function step(delta) {
  selectMaterial(visible[(visible.indexOf(material)+delta+visible.length)%visible.length]);
}

function paint(canvas, map, key) {
  const { width:w, height:h, pixels }=map;
  canvas.width=w;
  canvas.height=h;
  const ctx=canvas.getContext('2d');
  const image=ctx.createImageData(w,h);
  const out=image.data;
  out.set(pixels);
  const lit=$('light').checked && key!=='diffuse' && key!=='red';
  const lx=Math.cos(azimuth('angle')), ly=Math.sin(azimuth('angle'));
  for (let i=0; i<out.length; i+=4) {
    // Rebuild Z from XY as in the client, independent of packed blue/alpha.
    if (lit) {
      const x=out[i]/127.5-1, y=out[i+1]/127.5-1;
      const z=Math.sqrt(Math.max(0,1-x*x-y*y));
      out[i]=out[i+1]=out[i+2]=30+205*Math.max(0,(x*lx+y*ly+0.55*z)/Math.hypot(1,0.55));
    } else if (key==='red') out[i+1]=out[i+2]=out[i];
    out[i+3]=255;
  }
  ctx.putImageData(image,0,0);
}
function enlarge(canvas) {
  const large=$('large');
  large.width=canvas.width;
  large.height=canvas.height;
  large.style.width=Math.max(640,canvas.width)+'px';
  large.getContext('2d').drawImage(canvas,0,0);
  $('zoom').showModal();
}
function repaint() {
  for (const [key,{canvas,map}] of cards) paint(canvas,map,key);
}
// Compare at the coarsest shared grid, capped for interactive inspection.
// Area-average XY before rebuilding Z, as for client normal integration.
// No alpha, blue packing, relighting, or separate contrast normalization.
function directions(map,w,h) {
  const data=new Float32Array(w*h*3);
  const {width,height,pixels}=map;
  for(let y=0;y<h;y++)for(let x=0;x<w;x++){
    const x0=Math.floor(x*width/w), x1=Math.floor((x+1)*width/w);
    const y0=Math.floor(y*height/h), y1=Math.floor((y+1)*height/h);
    let sx=0,sy=0;
    for(let v=y0;v<y1;v++)for(let u=x0;u<x1;u++){
      const i=(v*width+u)*4;
      sx+=pixels[i];sy+=pixels[i+1];
    }
    const scale=(x1-x0)*(y1-y0)*127.5;
    const nx=sx/scale-1,ny=sy/scale-1,xy=nx*nx+ny*ny;
    const norm=Math.sqrt(Math.max(1,xy)),i=3*(y*w+x);
    data[i]=nx/norm;data[i+1]=ny/norm;data[i+2]=Math.sqrt(Math.max(0,1-xy));
  }
  return data;
}
function compareNormals(){
  const ref=cards.get($('refSource').value);
  const note=$('comparisonNote');
  if(!ref){
    note.textContent=authored(material)?'Could not decode the authored reference.':'No authored reference for this texture. Try the crate lid or select “With authored normals”.';
    return;
  }
  const outputs=generators.map(k=>cards.get(k)).filter(Boolean);
  if(!outputs.length){note.textContent='Use this reference directly in phase 2.';return;}
  const maps=[ref,...outputs].map(c=>c.map);
  const w=Math.min(256,...maps.map(m=>m.width)), h=Math.min(256,...maps.map(m=>m.height));
  const target=directions(ref.map,w,h);
  const measured=outputs.map(card=>{
    const data=directions(card.map,w,h);
    let sum=0;
    for(let i=0;i<target.length;i+=3){
      const dot=target[i]*data[i]+target[i+1]*data[i+1]+target[i+2]*data[i+2];
      sum+=Math.acos(Math.max(-1,Math.min(1,dot)));
    }
    return {card,error:(sum*180/(Math.PI*w*h)).toFixed(2)};
  });
  const best=Math.min(...measured.map(r=>Number(r.error)));
  for(const {card,error} of measured){
    const winner=measured.length>1 && Number(error)===best;
    card.score.textContent=error+'° mean error'+(winner?' · Closest':'');
    card.score.classList.toggle('best',winner);
  }
  note.textContent='Lower mean angular error is closer to the authored normals. Compared at '+w+' × '+h+' using XY directions with Z rebuilt. Height in alpha is excluded. Click any map to enlarge.';
}
async function normals(signal) {
  status('Loading maps…');
  cards.clear();
  $('cards').replaceChildren();
  $('comparisonNote').textContent='';
  const reference=$('refSource').value;
  const order=[material.diffuse?'diffuse':null,reference,
    ...(material.diffuse?(more?generators:generators.slice(0,2)):[]),material.red?'red':null].filter(Boolean);
  $('other').hidden=!material.diffuse;
  for (const key of order) {
    const card=element('article');
    const isRef=key===reference;
    if(isRef)card.classList.add('reference');
    card.append(element('h3',isRef?'Authored reference':methods[key]));
    $('cards').append(card);
    try {
      const map=await api.map(material,key,signal);
      signal.throwIfAborted();
      const canvas=element('canvas',null,'map');
      paint(canvas,map,key);
      const score=element('div',isRef?methods[key]:key==='diffuse'?'Source texture':'','score');
      cards.set(key,{canvas,map,score});
      canvas.onclick=()=>enlarge(canvas);
      const action=element('div',null,'action');
      action.append(element('small',map.width+' × '+map.height+(map.strength ? ' · strength '+map.strength/100 : '')));
      if (key!=='diffuse') {
        const choose=element('button','Use in phase 2 →');
        choose.onclick=()=>{
          $('source').value=key;
          channels();
          show(2);
        };
        action.append(choose);
      }
      card.append(canvas,score,element('div',descriptions[key],'description'),action);
    } catch (error) {
      signal.throwIfAborted();
      card.append(element('div',error.message,'description error'));
    }
  }
  compareNormals();
  status();
}

function settings() {
  const mode=id=>$(id).value.startsWith('js') ? $(id).value : number(id);
  return { shader:material.shader, category:material.category, method:$('source').value,
    channel:$('channel').value, size:number('size'), tolerance:number('tolerance'),
    budget:number('budget'), algorithms:[mode('a'),mode('b')] };
}
function view() {
  $('gainValue').value=$('gain').value+'×';
  viewer?.update($('wire').checked,number('gain'),azimuth('sun'));
}
function heightImage(canvas,values,scale) {
  const { width, height }=result.field;
  canvas.width=width;
  canvas.height=height;
  const ctx=canvas.getContext('2d');
  const image=ctx.createImageData(width,height);
  for(let i=0; i<values.length; i++) {
    const k=i*4, value=Math.round(values[i]*scale);
    if(Number.isFinite(value)) {
      image.data[k]=image.data[k+1]=image.data[k+2]=value;
    } else {
      image.data[k]=255;
      image.data[k+1]=220;
    }
    image.data[k+3]=255;
  }
  ctx.putImageData(image,0,0);
  canvas.onclick=()=>enlarge(canvas);
}
let loadingPreview;
async function displayPair() {
  const [a,b]=result.meshes;
  const equal=(x,y)=>x.length===y.length && x.every((v,i)=>v===y[i]);
  $('same').hidden=!(equal(a.indices,b.indices) && equal(a.vertices,b.vertices));
  stats('statsA',a.summary);
  stats('statsB',b.summary);
  heightImage($('inputHeight'),result.field.samples,1);
  for(const [side,mesh] of [['A',a],['B',b]]) {
    heightImage($('height'+side),mesh.surface,255);
    $('caption'+side).textContent=mesh.summary.name+' · '+mesh.summary.triangles+' triangles';
  }
  plot();
  const displayed=result;
  try {
    loadingPreview ??= preview([$('left'),$('right')]);
    viewer=await loadingPreview;
  } catch (error) {
    status('3D unavailable ? '+error.message,true);
    return;
  }
  if (result!==displayed) return;
  viewer.set(result.meshes);
  view();
}
function stats(id,row) {
  const block=element('div',null,'summary');
  block.append(element('em',row.triangles.toLocaleString()+' triangles'),
    element('span','Height RMS '+percent(row.rms)),element('span','Slope '+slope(row)),
    element('span','Edge recall '+percent(row.edgeRecall)),
    element('span','Diagonal recall '+percent(row.diagonalRecall)),
    element('span','Edge precision '+percent(row.edgePrecision)),
    element('span','Flat tilt '+tilt(row)),
    element('small',row.route+' · '+row.source+' source → '+row.projected+' clipped → '+row.triangles+' final'),
    element('small','Tolerance '+row.tolerance+' · limit '+row.budget));
  if (row.rms==null) block.append(element('small',
    'Check mesh · '+row.missing+' uncovered samples, '+row.conflicts+' conflicts, '+row.degenerates+' degenerate faces','error'));
  $(id).replaceChildren(block);
}
function append(mesh,side) {
  const row=mesh.summary;
  const tr=element('tr');
  const cell=element('td');
  const choose=element('button',(side?'B · ':'A · ')+row.name,'trial');
  // At most four trials per side, retained only with this comparison.
  choose.onclick=()=>{
    result.meshes[side]=mesh;
    displayPair();
    $('pair').scrollIntoView({block:'center'});
  };
  cell.append(choose);
  tr.append(cell);
  for (const value of [row.tolerance,row.budget,row.source,row.triangles,percent(row.rms),
    percent(row.edgeRecall),percent(row.diagonalRecall),percent(row.edgePrecision),tilt(row),
    percent(row.peak),slope(row),row.buildMs.toFixed(2)+' ms',row.route]) tr.append(element('td',String(value)));
  $('rows').append(tr);
  result.rows.push({side,...row});
}
function invalidate() {
  job?.abort();
  result=null;
  $('rows').replaceChildren();
  $('inspection').hidden=true;
  $('pair').classList.add('pending');
  $('fieldInfo').textContent='';
  status('Apply the new settings with Compare.');
}
async function compare(signal) {
  if (!['tolerance','budget'].every(id=>$(id).reportValidity())) return;
  const config=settings();
  result=null;
  $('rows').replaceChildren();
  $('fieldInfo').textContent='';
  $('inspection').hidden=true;
  $('pair').hidden=false;
  $('pair').classList.add('pending');
  status('Preparing shared height field…');
  let field;
  if (config.channel==='classic') {
    field=await api.classicField(material,config.size,signal);
  } else {
    const map=cards.get(config.method)?.map || await api.map(material,config.method,signal);
    field=await api.field(map,config.channel,config.size,signal);
  }
  signal.throwIfAborted();
  const route = config.channel==='classic' ? 'Original JS Rend2' :
    config.channel==='normal' ? 'Client XY integration' :
    config.channel==='red' ? 'Red channel' : 'Packed alpha';
  $('fieldInfo').textContent=route+' · '+field.width+' × '+field.height+' shared samples'+
    (config.method==='vision' ? ' · VisionJK displacement is experimental' : '');
  const meshes=[];
  for (const id of config.algorithms) {
    status('Building '+meshName(id)+'…');
    meshes.push(await api.mesh(field,id,config.tolerance,config.budget,signal));
    signal.throwIfAborted();
  }
  result={config,field,meshes,rows:[]};
  meshes.forEach(append);
  $('inspection').hidden=false;
  $('pair').classList.remove('pending');
  $('sweep').disabled=false;
  status();
  displayPair();
}
async function sweep(signal) {
  const {config,field}=result;
  $('sweep').disabled=true;
  const { budget, tolerance }=config;
  const trials=[[Math.min(1,tolerance*2),budget],[tolerance,Math.max(2,Math.floor(budget/2))],
    [tolerance,Math.max(2,Math.floor(budget/4))]];
  for (const [t,cap] of trials) {
    for (const [side,id] of config.algorithms.entries()) {
      if (result.rows.some(r=>r.side===side && r.budget===cap && r.tolerance===t)) continue;
      status('Trying '+meshName(id)+' · '+cap+' limit…');
      const mesh=await api.mesh(field,id,t,cap,signal);
      signal.throwIfAborted();
      append(mesh,side);
    }
  }
  status('Select a method in the table to inspect that trial.');
}

function plot() {
  if (!result) return;
  const {field:{width:w,height:h,samples},meshes}=result;
  const vertical=$('axis').selectedIndex===1;
  const n=vertical?h:w;
  const cut=Math.round(number('slice')/100*((vertical?w:h)-1));
  const at=i=>vertical ? i*w+cut : cut*w+i;
  const field=$('field'), plot=$('plot');
  field.width=w;
  field.height=h;
  const ctx=field.getContext('2d');
  ctx.drawImage($('inputHeight'),0,0);
  ctx.fillStyle='#ffbc7b';
  if (vertical) ctx.fillRect(cut,0,Math.ceil(w/200),h);
  else ctx.fillRect(0,cut,w,Math.ceil(h/200));
  plot.width=Math.max(1,plot.clientWidth*devicePixelRatio);
  plot.height=Math.max(1,plot.clientHeight*devicePixelRatio);
  const pen=plot.getContext('2d');
  pen.scale(devicePixelRatio,devicePixelRatio);
  const width=plot.clientWidth,height=plot.clientHeight;
  pen.fillStyle='#233242';
  for (let y=1;y<4;y++) pen.fillRect(0,height*y/4,width,1);
  function line(color,values,scale) {
    pen.beginPath();
    for (let i=0;i<n;i++) pen.lineTo(i*width/(n-1),2+(1-values[at(i)]/scale)*(height-4));
    pen.lineWidth=1.6;
    pen.strokeStyle=color;
    pen.stroke();
  }
  line('#eef4ff',samples,255);
  line('#69e5c3',meshes[0].surface,1);
  pen.setLineDash([6,3]);
  line('#ffbc7b',meshes[1].surface,1);
}

function show(next) {
  phase=next;
  $('first').setAttribute('aria-pressed',phase===1);
  $('second').setAttribute('aria-pressed',phase===2);
  $('normals').hidden=phase!==1;
  $('meshes').hidden=phase!==2;
  work(phase===1 ? normals : compare);
}
async function start() {
  materials=await api.corpus();
  function categories(){
    $('category').replaceChildren(new Option('All categories',''));
    for (const category of new Set(materials.map(m=>m.category))) $('category').add(new Option(category));
  }
  categories();
  for (const id of ['a','b']) {
    if(native) for (const [title,ids] of [['Client · starting points',[0,2,4]],['Other client modes',[1,3,5]]]) {
      const group=element('optgroup');
      group.label=title;
      for (const index of ids) group.append(new Option(index+' · '+algorithms[index],index));
      $(id).append(group);
    }
    const group=element('optgroup');
    group.label='Original static lab · JavaScript';
    $(id).prepend(new Option('JS 12 · '+classic[12],'js12'));
    classic.slice(0,12).forEach((label,index)=>group.append(new Option('JS '+index+' · '+label,'js'+index)));
    $(id).append(group);
  }
  const crate='textures/desert/crate2_lid';
  $('a').value='js7';
  $('b').value='js12';
  $('wall').onclick=()=>{
    $('category').value='';
    $('paired').checked=false;
    $('a').value='js7';
    $('b').value='js12';
    $('size').value=256;
    $('tolerance').value=0.16;
    $('budget').value=64;
    phase=2;
    filter(materials.findIndex(m=>m.shader===wallShader),true);
  };
  $('category').onchange=$('paired').onchange=()=>filter(materials.indexOf(material));
  $('starter').onclick=$('allMaterials').onclick=e=>{
    starterOnly=e.currentTarget.id==='starter';
    $('category').value='';
    $('paired').checked=false;
    filter(materials.indexOf(material));
    grid(!starterOnly);
  };
  $('expand').onclick=()=>grid(!$('gallery').classList.contains('expanded'));
  $('prev').onclick=()=>step(-1);
  $('next').onclick=()=>step(1);
  $('first').onclick=()=>show(1);
  $('second').onclick=()=>show(2);
  $('light').onchange=repaint;
  $('refSource').onchange=()=>work(normals);
  $('corpusPicker').hidden=native || location.protocol!=='file:';
  $('packPicker').hidden=native;
  $('referenceFile').onchange=()=>{
    const file=$('referenceFile').files[0];
    if(!file)return;
    const kind=/_nh\.[^.]+$/i.test(file.name)?'nh':'n';
    material[kind]=file;
    $('referenceFile').value='';
    $('upload').open=false;
    phase=1;
    filter(materials.indexOf(material));
    if($('refSource').value!==kind){
      $('refSource').value=kind;
      work(normals);
    }
  };
  for(const id of ['folderInput','packInput'])$(id).onchange=async()=>{
    const files=[...$(id).files];
    if(!files.length)return;
    $(id).value='';
    $('upload').open=false;
    const shader=material.shader;
    try{
      if(id==='folderInput'){
        materials=await HmmBrowser.folder(files);
      }
      else await HmmBrowser.packs(files,materials);
      categories();
      $('paired').checked=false;
      filter(materials.findIndex(m=>m.shader===shader));
    }catch(error){status(error.message,true);}
  };
  $('angle').oninput=()=>{ $('light').checked=true; repaint(); };
  $('other').onclick=()=>{
    more=!more;
    $('other').textContent=more?'Core generators':'More generators';
    work(normals);
  };
  $('file').onchange=()=>{
    const file=$('file').files[0];
    if (!file) return;
    const item={shader:file.name.replace(/\.[^.]+$/,''),category:'Local file',[$('kind').value]:file};
    if (materials.at(-1).category==='Local file') materials.pop();
    materials.push(item);
    starterOnly=false;
    categories();
    $('upload').open=false;
    $('file').value='';
    $('paired').checked=false;
    $('category').value='';
    filter(materials.length-1);
  };
  $('source').onchange=()=>{ channels(); work(compare); };
  for (const id of ['a','b','channel','size']) $(id).onchange=()=>work(compare);
  for (const id of ['budget','tolerance']) $(id).oninput=invalidate;
  $('build').onclick=()=>work(compare);
  $('sweep').onclick=()=>work(async signal=>{
    try { await sweep(signal); }
    catch (error) { if (!signal.aborted) $('sweep').disabled=false; throw error; }
  });
  $('export').onclick=()=>{
    const displayed=result.meshes.map(m=>m.summary);
    const blob=new Blob([JSON.stringify({config:result.config,displayed,rows:result.rows},null,2)],{type:'application/json'});
    const link=element('a');
    link.href=URL.createObjectURL(blob);
    link.download=material.shader.split('/').pop()+'-hmm.json';
    link.click();
    setTimeout(()=>URL.revokeObjectURL(link.href),1000);
  };
  $('axis').onchange=$('slice').oninput=plot;
  $('field').onclick=e=>{
    const v=$('axis').selectedIndex===1;
    $('slice').value=100*(v ? e.offsetX/$('field').clientWidth : e.offsetY/$('field').clientHeight);
    plot();
  };
  window.addEventListener('resize',plot);
  $('wire').onchange=$('gain').oninput=$('sun').oninput=view;
  $('reset').onclick=()=>viewer?.reset();
  $('top').onclick=()=>viewer?.reset(true);
  const initial=materials.findIndex(m=>m.shader===crate && authored(m));
  filter(initial<0?materials.findIndex(authored):initial);
}
start().catch(e=>status(e.message,true));

}
