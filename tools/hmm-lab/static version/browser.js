'use strict';
globalThis.HmmBrowser=(()=>{
  let url;
  const text=id=>document.getElementById(id).textContent;
  const workerUrl=()=>url??=URL.createObjectURL(new Blob([
    text('mesher-source'),'\n(',installMaps.toString(),')();'
  ],{type:'text/javascript'}));
  const request=globalThis.HmmCompare.classicRequest;
  const entries=new Map();
  async function embedded(id,name,compressed) {
    const bytes=Uint8Array.from(atob(text('preset-'+id)),c=>c.charCodeAt(0));
    const image=compressed?await new Response(new Blob([bytes]).stream().pipeThrough(new DecompressionStream('gzip'))).blob():bytes;
    return new File([image],name);
  }
  function manifest(data,files) {
    if(data.version!==1 || !data.materials?.length)throw Error('Invalid corpus manifest');
    return data.materials.map(({key,category,inputs})=>{
      const diffuse=files ? files.get(inputs.diffuse) : inputs.diffuse;
      if(!diffuse)throw Error('Missing '+inputs.diffuse);
      return {shader:key.slice(key.indexOf('/')+1),category,diffuse};
    });
  }
  function attach(list) {
    for(const material of list){
      for(const kind of ['nh','n']){
        const file=entries.get(material.shader.toLowerCase()+'_'+kind);
        if(file)material[kind]=file;
      }
    }
    return list;
  }
  async function folder(files){
    const manifestFile=files.find(f=>f.webkitRelativePath.endsWith('JKA_HMM_Corpus/hmm-corpus.json'));
    if(!manifestFile)throw Error('Select JKA_HMM_Corpus or its containing folder');
    const root=manifestFile.webkitRelativePath.slice(0,-'JKA_HMM_Corpus/hmm-corpus.json'.length);
    const paths=new Map(files.map(f=>[f.webkitRelativePath.slice(root.length),f]));
    return attach(manifest(JSON.parse(await manifestFile.text()),paths));
  }

  // Index only the central directory. File slices load a selected companion
  // on demand, even for a multi-gigabyte game pack.
  async function packs(files,list){
    const added=new Map();
    for(const pack of files.sort((a,b)=>a.name.localeCompare(b.name))){
      const tail=new DataView(await pack.slice(Math.max(0,pack.size-65557)).arrayBuffer());
      let pos=tail.byteLength-22;
      while(pos>=0 && (tail.getUint32(pos,true)!==0x06054b50 ||
        pos+22+tail.getUint16(pos+20,true)!==tail.byteLength))pos--;
      if(pos<0)throw Error('Invalid PK3 · '+pack.name);
      const size=tail.getUint32(pos+12,true),offset=tail.getUint32(pos+16,true);
      if(size>32*1024*1024 || offset+size>pack.size)throw Error('Unsupported ZIP directory');
      const dir=new DataView(await pack.slice(offset,offset+size).arrayBuffer());
      const decoder=new TextDecoder();
      for(let i=0;i<size;){
        if(dir.getUint32(i,true)!==0x02014b50)throw Error('Invalid PK3 directory');
        const len=dir.getUint16(i+28,true), name=decoder.decode(new Uint8Array(dir.buffer,i+46,len));
        const key=name.replaceAll('\\','/').toLowerCase().match(/^(textures\/.+_nh?)\.(png|jpe?g|tga)$/);
        const bytes=dir.getUint32(i+24,true), method=dir.getUint16(i+10,true);
        if(key && bytes<=32*1024*1024 && [0,8].includes(method) && !(dir.getUint16(i+8,true)&1)){
          added.set(key[1],{name,pack,bytes,method,offset:dir.getUint32(i+42,true),size:dir.getUint32(i+20,true)});
        }
        i+=46+len+dir.getUint16(i+30,true)+dir.getUint16(i+32,true);
      }
    }
    if(!added.size)throw Error('No normal maps found in the selected packs');
    for(const [key,value] of added)entries.set(key,value);
    attach(list);
  }
  // A file: document can display relative images, but cannot fetch their
  // bytes for a worker. Read only the selected lossless byte wrapper.
  function offlineBlob(file,signal){
    signal.throwIfAborted();
    return new Promise((resolve,reject)=>{
      const script=document.createElement('script');
      function finish(){
        script.remove();
        signal.removeEventListener('abort',abort);
      }
      function abort(){finish();reject(signal.reason);}
      script.onload=()=>{
        finish();
        try {
          const bytes=Uint8Array.fromBase64 ? Uint8Array.fromBase64(script.payload)
            : Uint8Array.from(atob(script.payload),c=>c.charCodeAt(0));
          resolve(new Blob([bytes]));
        } catch(error){reject(error);}
      };
      script.onerror=()=>{finish();reject(Error('Missing '+file.script+' · keep the offline folder with the page'));};
      signal.addEventListener('abort',abort,{once:true});
      script.src=file.script;
      document.head.append(script);
    });
  }
  async function input(file,signal) {
    if(typeof file==='string'){
      const r=await fetch(file,{signal});
      if(!r.ok)throw Error('Missing '+file);
      return {name:file,blob:await r.blob()};
    }
    if(!file.pack&&!file.script)return {name:file.name,blob:file};
    const {pack,offset,size,bytes,method,name}=file;
    let blob;
    if(file.script){
      blob=await offlineBlob(file,signal);
    }else{
      const header=new DataView(await pack.slice(offset,offset+30).arrayBuffer());
      if(header.getUint32(0,true)!==0x04034b50)throw Error('Bad PK3 entry');
      const start=offset+30+header.getUint16(26,true)+header.getUint16(28,true);
      blob=pack.slice(start,start+size);
    }
    if(method===8){
      const reader=blob.stream().pipeThrough(new DecompressionStream('deflate-raw')).getReader();
      const chunks=[];
      let total=0;
      try{
        while(true){
          signal.throwIfAborted();
          const {value,done}=await reader.read();
          if(done)break;
          total+=value.byteLength;
          if(total>bytes)throw Error('Invalid PK3 size');
          chunks.push(value);
        }
      }finally{await reader.cancel();}
      blob=new Blob(chunks);
    }
    if(blob.size!==bytes)throw Error('Incomplete PK3 entry');
    return {name,blob};
  }
  function client(){
    // Reuse the active diffuse across the four generators. Changing
    // material or replacing its file drops the previous blob.
    let currentFile, currentInput;
    async function diffuse(file,signal){
      if(file!==currentFile){
        const source=await input(file,signal);
        signal.throwIfAborted();
        currentFile=file;
        currentInput=source;
      }
      return currentInput;
    }
    return {
      async corpus(){
        const crate='textures/desert/crate2_lid';
        entries.set(crate+'_nh',await embedded('crate','crate2_lid_nh.tga',true));
        const catalog=globalThis.HmmCatalog?.materials;
        for(const item of catalog||[])for(const kind of ['n','nh']){
          if(item[kind])entries.set(item.shader+'_'+kind,item[kind]);
        }
        if(location.protocol!=='file:'){
          const r=await fetch('JKA_HMM_Corpus/hmm-corpus.json');
          if(r.ok)return attach(manifest(await r.json()));
        }
        const presets=[
          {shader:crate,category:'Mechanical / crates',diffuse:await embedded('diffuse','crate2_lid.jpg',false)},
          {shader:'textures/quicktrip/qt_wall_insets',category:'Metal / panels',diffuse:await embedded('ribs','qt_wall_insets.jpg',true)}
        ];
        return attach(catalog?catalog.map(item=>({...item,
          diffuse:item.diffuse||presets.find(p=>p.shader===item.shader).diffuse
        })):presets);
      },
      async map(material,method,signal){
        const source=material[method] && method!=='diffuse'
          ?await input(material[method],signal):await diffuse(material.diffuse,signal);
        return request({generate:material[method]?'input':method,source,shader:material.shader},signal);
      },
      async classicField(material,size,signal){
        const source=await diffuse(material.diffuse,signal);
        const {buffer}=await request({source,size},signal);
        const [width,height]=new Uint32Array(buffer,0,2);
        return {buffer,width,height,samples:new Uint8Array(buffer,8)};
      },
      async field(map,channel,size,signal){
        const {buffer}=await request({map,channel,size},signal);
        const [width,height]=new Uint32Array(buffer,0,2);
        return {buffer,width,height,samples:new Uint8Array(buffer,8)};
      }
    };
  }
  return {client,workerUrl,folder,packs};
})();
