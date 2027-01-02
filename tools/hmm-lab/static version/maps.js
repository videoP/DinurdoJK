// Sent to a blob worker alongside the original benchmark's decoders and meshers.
// Port of the repeating base-level generators in maps.rs and vision_normal.rs.
function installMaps() {
  const f=Math.fround;
  const clamp=x=>Math.min(255,Math.max(0,Math.round(x)));
  const strengths=[
    [70,'grate grating mesh'],[55,'rust'],[20,'marble granite polish'],[35,'sand dirt mud dust ground'],
    [55,'rock cliff cave boulder'],[45,'brick stone block cobble temple'],[45,'concrete cement'],
    [40,'plaster stucco'],[45,'wood plank bark'],[40,'steel chrome silver brass copper gold alum'],
    [35,'computer console screen monitor'],[40,'metal pipe panel imperial tech door vent trim beam girder floor tile plate']
  ];
  const skip='glass crystal window water lava slime fog force field sky flare light lamp glow neon sign decal blood scorch shadow caulk trigger clip hint nodraw system/ common/ sfx/ effects/ gfx/ models/ skies/ /env';
  function vision(input,shader) {
    const match=words=>words.split(' ').some(word=>shader.toLowerCase().includes(word));
    if(match(skip))throw Error('VisionJK skips this shader name');
    const strength=strengths.find(([,words])=>match(words))?.[0]??40;
    let {rgba,width:w,height:h}=input;
    while(Math.max(w,h)>1024){
      const W=Math.max(1,w>>1), H=Math.max(1,h>>1), tmp=new Uint8Array(W*H*4);
      for(let y=0;y<H;y++)for(let x=0;x<W;x++){
        const i=(2*y*w+2*x)*4, dx=w===1?0:4, dy=h===1?0:w*4;
        for(let c=0;c<4;c++)tmp[(y*W+x)*4+c]=(rgba[i+c]+rgba[i+dx+c]+rgba[i+dy+c]+rgba[i+dx+dy+c])>>2;
      }
      rgba=tmp; w=W; h=H;
    }
    const luma=new Float32Array(w*h);
    for(let i=0;i<w*h;i++){
      const k=i*4;
      luma[i]=f(f(f(f(.2126)*rgba[k])+f(f(.7152)*rgba[k+1]))+f(f(.0722)*rgba[k+2]))/255;
    }
    const a=luma.slice(), b=new Float32Array(a.length);
    function box(src,dst,count,length,step,stride) {
      for(let j=0;j<count;j++){
        const start=j*stride;
        let sum=0;
        for(let d=-2;d<=2;d++)sum=f(sum+src[start+((d+2*length)%length)*step]);
        for(let k=0;k<length;k++){
          dst[start+k*step]=sum*f(.2);
          sum=f(sum+f(src[start+((k+3)%length)*step]-src[start+((k+2*length-2)%length)*step]));
        }
      }
    }
    for(let pass=0;pass<3;pass++){box(a,b,h,w,1,w);box(b,a,w,h,w,1);}
    let low=Infinity,high=-Infinity;
    for(let i=0;i<a.length;i++){
      a[i]=f(a[i]*f(.7))+f(luma[i]*f(.3));
      low=Math.min(low,a[i]);high=Math.max(high,a[i]);
    }
    return {w,h,a,low,high,strength};
  }
  function normals(input,method,shader) {
    const {width,height,rgba}=input;
    if(method==='input')return {width,height,pixels:rgba};
    const v=method==='vision'?vision(input,shader):null;
    const w=v?.w??width,h=v?.h??height;
    const out=new Uint8Array(w*h*4);
    const a=v?.a??new Float32Array(w*h);
    if(method==='rend2'){
      a.set(prepare(input,Math.max(w,h),'rend2').samples);
    }else if(method==='directx'){
      for(let k=0;k<a.length;k++){
        const i=k*4;
        a[k]=f(f(f(rgba[i]/255)*f(.2125))+f(f(rgba[i+1]/255)*f(.7154)))+f(f(rgba[i+2]/255)*f(.0721));
      }
    }else if(method==='three'){
      // Three.js r71 ImageUtils.getNormalMap, depth 1. See vendor notices.
      const ring=[[-1,0],[-1,-1],[0,-1],[1,-1],[1,0],[1,1],[0,1],[-1,1]];
      for(let y=0;y<h;y++)for(let x=0;x<w;x++){
        const i=(y*w+x)*4;
        const dz=(u,t)=>rgba[(Math.min(h-1,Math.max(0,y+t))*w+Math.min(w-1,Math.max(0,x+u)))*4]/255-rgba[i]/255;
        let nx=0,ny=0,nz=0,p=dz(-1,0);
        for(let k=0;k<8;k++){
          const [u,t]=ring[k],[r,s]=ring[(k+1)%8],q=dz(r,s);
          const X=t*q-p*s,Y=p*r-u*q,Z=u*s-t*r,len=Math.sqrt(X*X+Y*Y+Z*Z);
          nx+=X/len;ny+=Y/len;nz+=Z/len;p=q;
        }
        out[i]=(nx/8+1)*127.5;out[i+1]=(ny/8+1)*127.5;out[i+2]=nz/8*255;out[i+3]=255;
      }
      return {width:w,height:h,pixels:out};
    }else if(!v)throw Error('Unknown normal generator');
    const dx=(a,b,c,d,e,g)=>f(f(f(f(f(a+2*b)+c)-d)-2*e)-g)/8;
    const scale=v?f(f(v.strength/100)*Math.max(w,h))/64:0;
    for(let y=0;y<h;y++)for(let x=0;x<w;x++){
      const l=(x+w-1)%w,r=(x+1)%w,u=((y+h-1)%h)*w,d=((y+1)%h)*w,j=y*w,i=(j+x)*4;
      const A=a[u+l],B=a[u+x],C=a[u+r],D=a[j+l],E=a[j+x],F=a[j+r],G=a[d+l],H=a[d+x],I=a[d+r];
      let nx,ny,nz=1,alpha=255;
      if(v){
        nx=f(-dx(C,F,I,A,D,G)*scale);ny=f(-dx(G,H,I,A,B,C)*scale);
        if(v.high>v.low)alpha=clamp(f(f(f(E-v.low)/f(v.high-v.low))*255));
      }else if(method==='rend2'){
        nx=A-C+2*D-2*F+G-I;ny=A+2*B+C-G-2*H-I;nz=4*E;alpha=E;
      }else{
        nx=f(f(f(f(A-C)+f(D-F))+f(G-I))/6);
        ny=f(f(f(f(A-G)+f(B-H))+f(C-I))/6);
      }
      const len=f(Math.sqrt(f(f(f(nx*nx)+f(ny*ny))+f(nz*nz))));
      const encode=value=>clamp(f(f(f(value/len)*.5+.5)*255));
      out[i]=len?encode(nx):128;out[i+1]=len?encode(ny):128;out[i+2]=len?encode(nz):255;out[i+3]=alpha;
    }
    return {width:w,height:h,pixels:out,strength:v?.strength};
  }

  // Periodic least-squares integration from scene/hmm/normal.rs. The
  // inverse transform is unnormalized. Use Bluestein for arbitrary sizes.
  function transform(a,inverse) {
    const n=a.length/2,sign=inverse?1:-1;
    if(n&(n-1)){
      let m=1;
      while(m<2*n-1)m*=2;
      const x=new Float64Array(2*m), y=new Float64Array(2*m);
      for(let j=0;j<n;j++){
        const phi=sign*Math.PI*j*j/n,c=Math.cos(phi),s=Math.sin(phi),k=j*2;
        x[k]=a[k]*c-a[k+1]*s;x[k+1]=a[k]*s+a[k+1]*c;
        y[k]=c;y[k+1]=-s;
        if(j){y[2*m-k]=c;y[2*m-k+1]=-s;}
      }
      transform(x,false);transform(y,false);
      for(let i=0;i<2*m;i+=2){
        const re=x[i]*y[i]-x[i+1]*y[i+1];
        x[i+1]=x[i]*y[i+1]+x[i+1]*y[i];x[i]=re;
      }
      transform(x,true);
      for(let j=0;j<n;j++){
        const phi=sign*Math.PI*j*j/n,c=Math.cos(phi),s=Math.sin(phi),k=j*2;
        a[k]=(x[k]*c-x[k+1]*s)/m;a[k+1]=(x[k]*s+x[k+1]*c)/m;
      }
      return;
    }
    for(let i=1,j=0;i<n;i++){
      let bit=n>>1;
      while(j&bit){j^=bit;bit>>=1;}
      j^=bit;
      if(i<j)for(let k=0;k<2;k++){
        const t=a[2*i+k];a[2*i+k]=a[2*j+k];a[2*j+k]=t;
      }
    }
    for(let span=2;span<=n;span*=2)for(let j=0;j<span/2;j++){
      const phi=sign*2*Math.PI*j/span,c=Math.cos(phi),s=Math.sin(phi);
      for(let l=j*2;l<2*n;l+=2*span){
        const r=l+span,re=a[r]*c-a[r+1]*s,im=a[r]*s+a[r+1]*c;
        a[r]=a[l]-re;a[r+1]=a[l+1]-im;a[l]+=re;a[l+1]+=im;
      }
    }
  }
  function integrate(xy,w,h) {
    const n=w*h, X=new Float64Array(n*2),Y=new Float64Array(n*2);
    let valid=0;
    for(let i=0;i<n;i++){
      let x=xy[0][i]/255*2-1,y=xy[1][i]/255*2-1,len=x*x+y*y;
      if(len<=1.05)valid++;
      if(len>.99){const s=Math.sqrt(.99/len);x*=s;y*=s;len=.99;}
      const z=Math.max(.1,Math.sqrt(1-len));
      X[2*i]=-x/z;Y[2*i]=-y/z;
    }
    if(valid*4<n*3)throw Error('Unusable XY normals');
    function fft(a,inverse){
      for(let i=0;i<n;i+=w)transform(a.subarray(2*i,2*(i+w)),inverse);
      const col=new Float64Array(h*2);
      for(let x=0;x<w;x++){
        for(let y=0;y<h;y++){const j=2*(y*w+x);col[2*y]=a[j];col[2*y+1]=a[j+1];}
        transform(col,inverse);
        for(let y=0;y<h;y++){const j=2*(y*w+x);a[j]=col[2*y];a[j+1]=col[2*y+1];}
      }
    }
    fft(X,false);fft(Y,false);
    const omega=(i,n)=>2*Math.PI*(2*i===n?0:2*i<n?i:i-n)/n;
    for(let i=0;i<n;i++){
      const k=i*2,u=omega(i%w,w),v=omega(Math.floor(i/w),h),den=u*u+v*v;
      const re=u*X[k]+v*Y[k],im=u*X[k+1]+v*Y[k+1];
      X[k]=den?im/den:0;X[k+1]=den?-re/den:0;
    }
    fft(X,true);
    let peak=0;
    for(let i=0;i<n;i++)peak=Math.max(peak,Math.abs(X[2*i]/n));
    const samples=new Uint8Array(n), half=Math.max(peak,Math.max(w,h)/128);
    for(let i=0;i<n;i++)samples[i]=peak<.001?128:clamp(128+X[2*i]/n/half*127);
    return samples;
  }
  self.onmessage=async ({data})=>{
    try {
      if(data.generate){
        const input=await decode(data.source);
        if(Math.max(input.width,input.height)>4096)throw Error('Choose an image up to 4096 pixels per axis');
        const map=normals(input,data.generate,data.shader);
        self.postMessage(map,[map.pixels.buffer]);
      }else if(data.channel || data.source){
        let field;
        if(data.source)field=prepare(await decode(data.source),data.size,'rend2');
        else {
          const {pixels:rgba,width,height}=data.map;
          field=prepare({rgba,width,height},data.size,data.channel==='alpha'?'alpha':'red');
          if(data.channel==='normal'){
            const green=prepare({rgba:rgba.subarray(1),width,height},data.size,'red');
            field.samples=integrate([field.samples,green.samples],field.width,field.height);
          }
        }
        const buffer=new ArrayBuffer(8+field.samples.length);
        new Uint32Array(buffer,0,2).set([field.width,field.height]);
        new Uint8Array(buffer,8).set(field.samples);
        self.postMessage({buffer},[buffer]);
      }else{
        const {field,mode,tolerance,budget}=data;
        const input=makeField(field),start=performance.now();
        const mesh=corpusMeshers[mode](input,tolerance*255,budget);
        const buffer=pack(field,mesh,1,performance.now()-start);
        self.postMessage({buffer,route:mesh.description},[buffer]);
      }
    } catch(error) { self.postMessage({error:error.message}); }
  };
}
