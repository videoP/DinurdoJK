// Used by both the file: benchmark worker and the two-phase evaluator.
// Arrays are co-registered at sample centers and use the same height units.
globalThis.hmmShapeMetrics = function hmmShapeMetrics(reference, output, w, h, scale = 1) {
  const n = w*h;
  const at = (x,y) => ((y+h)%h)*w + (x+w)%w;
  const result = { edgeRecall:null, edgePrecision:null, diagonalRecall:null,
    flatTiltDegrees:null, edgeSamples:0, diagonalSamples:0, flatSamples:0 };
  const histogram = new Uint32Array(256);
  for (let i=0; i<n; i++) {
    if (!Number.isFinite(output[i])) return result;
    histogram[Math.min(255,Math.max(0,Math.round(reference[i]*255/scale)))]++;
  }
  function quantile(q) {
    let k = q*(n-1);
    for (let i=0; i<256; i++) if ((k-=histogram[i])<0) return i;
    return 255;
  }
  // Fix the threshold from the input alone. Smooth both fields identically
  // before finding local gradient maxima so a wide bevel counts as one edge.
  const threshold = Math.max(2, (quantile(.99)-quantile(.01))*.06)/255;
  function gradients(data) {
    const tmp = new Float32Array(n), blur = new Float32Array(n);
    const dx = new Float32Array(n), dy = new Float32Array(n), mag = new Float32Array(n);
    const edges = new Uint8Array(n);
    for (let i=0; i<n; i++) {
      const x=i%w, left=x?i-1:i+w-1, right=x+1<w?i+1:i-w+1;
      tmp[i]=(data[left]+2*data[i]+data[right])/(4*scale);
    }
    for (let i=0; i<n; i++) blur[i]=(tmp[(i+n-w)%n]+2*tmp[i]+tmp[(i+w)%n])/4;
    for (let i=0; i<n; i++) {
      const x=i%w, left=x?i-1:i+w-1, right=x+1<w?i+1:i-w+1;
      dx[i]=(blur[right]-blur[left])*.5;
      dy[i]=(blur[(i+w)%n]-blur[(i+n-w)%n])*.5;
      mag[i]=Math.sqrt(dx[i]**2+dy[i]**2);
    }
    for (let i=0; i<n; i++) {
      if (mag[i]<threshold) continue;
      const x=i%w, y=(i/w)|0, m=Math.max(Math.abs(dx[i]),Math.abs(dy[i]));
      const u=Math.round(dx[i]/m), v=Math.round(dy[i]/m);
      if (mag[i]>mag[at(x-u,y-v)] && mag[i]>=mag[at(x+u,y+v)]) edges[i]=1;
    }
    return {dx,dy,mag,edges};
  }
  const a=gradients(reference), b=gradients(output);
  const cosine=Math.cos(Math.PI/8);
  // A reversed bevel, a staircase at 45 degrees or a very weak ramp should
  // not match solely because its pixels are near the reference edge.
  function match(src,dst,i) {
    const x=i%w, y=(i/w)|0;
    for (let v=-1; v<=1; v++) for (let u=-1; u<=1; u++) {
      const j=at(x+u,y+v);
      if (!dst.edges[j] || dst.mag[j]<src.mag[i]*.4) continue;
      if (src.dx[i]*dst.dx[j]+src.dy[i]*dst.dy[j]>=cosine*src.mag[i]*dst.mag[j]) return 1;
    }
    return 0;
  }
  let hits=0, diagonals=0, predicted=0, supported=0, tilt=0;
  const relief=.03*(w+h);
  for (let i=0; i<n; i++) {
    if (a.edges[i]) {
      const hit=match(a,b,i);
      result.edgeSamples++;
      hits+=hit;
      if (Math.max(Math.abs(a.dx[i]),Math.abs(a.dy[i]))<cosine*a.mag[i]) {
        result.diagonalSamples++;
        diagonals+=hit;
      }
    }
    if (b.edges[i]) { predicted++; supported+=match(b,a,i); }
    if (a.mag[i]>1/255) continue;
    const x=i%w, y=(i/w)|0;
    let flat=true;
    for (let v=-1; v<=1 && flat; v++) for (let u=-1; u<=1; u++) {
      if (a.mag[at(x+u,y+v)]>1/255) { flat=false; break; }
    }
    if (flat) {
      result.flatSamples++;
      tilt+=Math.atan(Math.max(0,b.mag[i]-a.mag[i])*relief);
    }
  }
  if (result.edgeSamples) result.edgeRecall=hits/result.edgeSamples;
  if (predicted) result.edgePrecision=supported/predicted;
  if (result.diagonalSamples) result.diagonalRecall=diagonals/result.diagonalSamples;
  if (result.flatSamples) result.flatTiltDegrees=tilt*180/Math.PI/result.flatSamples;
  return result;
};
