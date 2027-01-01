//! Paged, hardware-filtered adaptive sunlight. The coarse composed lightmap
//! stays authoritative. Fine corrections are completely resolved on the CPU,
//! including the coarse interpolation knots, before GPU upload. A direct page
//! table and one bilinear sample replace the old multi-tap runtime decoder.
use std::collections::{HashMap, HashSet};
use rayon::prelude::*;

const MAGIC: u32 = 0x36414e53; // v6: variable-density filterable virtual tiles
const HEADER: usize = 4;
const GRID: usize = crate::renderer::static_ao::adaptive_density::EDGE_FINE_GRID as usize;
// Original fine samples are half-luxel-centered. The twice-dense *storage*
// grid includes both the original fine knots and the coarse bilinear knots.
// It does NOT increase ray tracing density. The extra border duplicates the
// endpoint to keep hardware taps strictly inside their physical tile.
const INTERVALS: usize = GRID*2;
const SIDE: usize = INTERVALS+3; // 17 samples + 2 gutter texels
const ATLAS_WIDTH: usize = 4096;
const COLUMNS: usize = ATLAS_WIDTH/SIDE;
// The directory's top two bits select one of three nested storage grids.
// These are nominal 2x, 4x and 8x fine density; the endpoint/knot storage
// grids have 4, 8 and 16 intervals. Ray tracing density is unchanged.
const LEVEL_SIDES: [usize;3] = [7,11,SIDE];
const LEVEL_STEPS: [usize;3] = [4,2,1];
// A single encoded step is 1/127 of the correction. Bound reconstruction
// error against the existing v5 reference to one step inside a tile and
// half a step on its edges. Bilinear error extrema occur at the nested
// fine grid knots, so these tests also bound continuous sampling error.
const MAX_INTERIOR_ERROR: i32 = 2; // units of half an encoded step
const MAX_EDGE_ERROR: i32 = 1;
pub(super) const MAX_PAGE_WORDS: usize = ATLAS_WIDTH*4096; // 64 MiB
pub(super) const MAX_TOTAL_WORDS: usize = 128*1024*1024/4;
const MIN_ERROR: u64 = 4;

pub(super) type Cell = (usize,[u8;GRID*GRID]);

pub(super) fn enabled(cached_texel:u32,aa:u8,debug:u8)->bool {
    cached_texel!=0 && aa==3 && debug==0
}

pub(in crate::renderer::lighting) fn texture_extent(len:usize)->[u32;2] {
    if len==0 {return [1,1];}
    [ATLAS_WIDTH as u32,len.div_ceil(ATLAS_WIDTH) as u32]
}
pub(super) fn physical_words(len:usize)->usize {
    if len==0 {0} else {len.div_ceil(ATLAS_WIDTH)*ATLAS_WIDTH}
}
fn directory_rows(w:usize,h:usize)->usize { (HEADER+w*h).div_ceil(ATLAS_WIDTH) }
fn page_words(w:usize,h:usize,tiles:usize)->usize {
    if tiles==0 {return 0;}
    (directory_rows(w,h)+tiles.div_ceil(4*COLUMNS)*SIDE)*ATLAS_WIDTH
}
fn coarse_at(flux:&[f32],w:usize,h:usize,x:f32,y:f32)->f32 {
    let ix=x.floor() as i32; let iy=y.floor() as i32;
    let tx=x-x.floor(); let ty=y-y.floor();
    let get=|x:i32,y:i32| flux[y.clamp(0,h as i32-1) as usize*w+x.clamp(0,w as i32-1) as usize].clamp(0.0,1.0);
    let a=get(ix,iy)*(1.0-tx)+get(ix+1,iy)*tx;
    let b=get(ix,iy+1)*(1.0-tx)+get(ix+1,iy+1)*tx;
    a*(1.0-ty)+b*ty
}
fn fine_coarse(flux:&[f32],w:usize,h:usize,x:f32,y:f32)->f32 {
    coarse_at(flux,w,h,(x+0.5)/GRID as f32-0.5,(y+0.5)/GRID as f32-0.5)
}
fn encode(delta:f32)->u8 { (128+(127.0*delta.clamp(-1.0,1.0)).round() as i32) as u8 }
fn error(flux:&[f32],w:usize,h:usize,index:usize,fine:&[u8;64])->u64 {
    let x=index%w; let y=index/w;
    (0..64).map(|i| {
        let c=fine_coarse(flux,w,h,(x*GRID+i%GRID) as f32,(y*GRID+i/GRID) as f32);
        let d=i32::from(encode(fine[i] as f32/255.0-c))-128;
        (d*d) as u64
    }).sum()
}
// Virtual tile spans the interval from its first fine sample center to the
// next cell's first center. A retained cell may therefore affect the tile to
// its left, above, or upper-left as well. Budget those transition tiles too.
fn footprint(w:usize,index:usize)->[Option<usize>;4] {
    let x=index%w; let y=index/w;
    [Some(index),if x>0 {Some(index-1)} else {None},
        if y>0 {Some(index-w)} else {None},
        if x>0 && y>0 {Some(index-w-1)} else {None}]
}
#[derive(Clone,Copy,Default)]
struct Tap { delta:f32, coarse:f32, support:f32 }
fn mix(a:f32,b:f32,t:f32)->f32 {a+(b-a)*t}
fn bilerp(a:f32,b:f32,c:f32,d:f32,x:f32,y:f32)->f32 {mix(mix(a,b,x),mix(c,d,x),y)}
fn make_tile(flux:&[f32],w:usize,h:usize,index:usize,admitted:&HashMap<usize,[u8;64]>)->[u8;SIDE*SIDE] {
    let x=index%w; let y=index/w;
    let bx=x*GRID; let by=y*GRID;
    let maxx=w*GRID-1; let maxy=h*GRID-1;
    let mut taps=[[Tap::default();GRID+1];GRID+1];
    for sy in 0..=GRID { for sx in 0..=GRID {
        let px=(bx+sx).min(maxx); let py=(by+sy).min(maxy);
        let coarse=fine_coarse(flux,w,h,px as f32,py as f32);
        let cell=(py/GRID)*w+px/GRID;
        let fine=admitted.get(&cell);
        taps[sy][sx]=Tap {coarse,delta:fine.map_or(0.0,|v|v[(py%GRID)*GRID+px%GRID] as f32/255.0-coarse),support:if fine.is_some(){1.0}else{0.0}};
    }}
    let mut interior=[[128u8;INTERVALS+1];INTERVALS+1];
    for sy in 0..=INTERVALS { for sx in 0..=INTERVALS {
        let ix=(sx/2).min(GRID-1); let iy=(sy/2).min(GRID-1);
        let fx=(sx as f32*0.5-ix as f32).clamp(0.0,1.0);
        let fy=(sy as f32*0.5-iy as f32).clamp(0.0,1.0);
        let a=taps[iy][ix]; let b=taps[iy][ix+1]; let c=taps[iy+1][ix]; let d=taps[iy+1][ix+1];
        let mut delta=bilerp(a.delta,b.delta,c.delta,d.delta,fx,fy);
        // I(C)-C(q) is exactly zero except where a fine interpolation
        // footprint straddles a coarse center. Resolve those knots now.
        if sx==GRID-1 || sy==GRID-1 {
            let support=bilerp(a.support,b.support,c.support,d.support,fx,fy);
            if support>0.0 {
                let actual=fine_coarse(flux,w,h,(bx as f32+sx as f32*0.5).min(maxx as f32),(by as f32+sy as f32*0.5).min(maxy as f32));
                delta+=support*(bilerp(a.coarse,b.coarse,c.coarse,d.coarse,fx,fy)-actual);
            }
        }
        interior[sy][sx]=encode(delta);
    }}
    let mut out=[128u8;SIDE*SIDE];
    for sy in 0..SIDE {for sx in 0..SIDE {
        out[sy*SIDE+sx]=interior[sy.saturating_sub(1).min(INTERVALS)][sx.saturating_sub(1).min(INTERVALS)];
    }}
    out
}

// Reference samples are the v5 encoded 17x17 interior, with one gutter.
// Nested bilinear approximation is compared at every reference knot.
fn fits_level(tile:&[u8;SIDE*SIDE],level:usize)->bool {
    let step=LEVEL_STEPS[level];
    let denom=(step*step) as i32;
    let get=|x:usize,y:usize| i32::from(tile[(y+1)*SIDE+x+1]);
    for y in 0..=INTERVALS {for x in 0..=INTERVALS {
        let x0=(x/step*step).min(INTERVALS-step);
        let y0=(y/step*step).min(INTERVALS-step);
        let u=(x-x0) as i32; let v=(y-y0) as i32;
        let k=step as i32;
        let reconstructed=get(x0,y0)*(k-u)*(k-v)+get(x0+step,y0)*u*(k-v)
            +get(x0,y0+step)*(k-u)*v+get(x0+step,y0+step)*u*v;
        let edge=x==0 || y==0 || x==INTERVALS || y==INTERVALS;
        let tolerance=if edge {MAX_EDGE_ERROR} else {MAX_INTERIOR_ERROR};
        if 2*(reconstructed-get(x,y)*denom).abs()>tolerance*denom {return false;}
    }}
    true
}
fn choose_level(tile:&[u8;SIDE*SIDE])->usize {
    crate::renderer::static_ao::adaptive_density::storage_level(|level| fits_level(tile, level))
}
fn band_rows(level:usize,count:usize)->usize {
    let side=LEVEL_SIDES[level];
    count.div_ceil(4*(ATLAS_WIDTH/side))*side
}
fn bands_words(directory:usize,counts:[usize;3])->usize {
    (directory+(0..3).map(|l|band_rows(l,counts[l])).sum::<usize>())*ATLAS_WIDTH
}
struct ResolvedTile {index:usize, reference:[u8;SIDE*SIDE], level:usize}

/// Stable, error-prioritized admission with a physical atlas budget. Directory
/// and transition tiles are charged before committing a fine record. The
/// coarse texture always supplies a valid fallback if the cap is reached.
pub(super) fn pack_pages(sizes:&[[u32;2]],flux:&[Vec<f32>],cells:&[Vec<Cell>])->(Vec<Vec<u32>>,usize,usize) {
    pack_with_budget(sizes,flux,cells,MAX_TOTAL_WORDS,MAX_PAGE_WORDS)
}
fn pack_with_budget(sizes:&[[u32;2]],flux:&[Vec<f32>],cells:&[Vec<Cell>],total_limit:usize,page_limit:usize)->(Vec<Vec<u32>>,usize,usize) {
    let mut admitted:Vec<HashMap<usize,[u8;64]>>=(0..sizes.len()).map(|_|HashMap::new()).collect();
    let mut tiles:Vec<HashSet<usize>>=(0..sizes.len()).map(|_|HashSet::new()).collect();
    let mut candidates=Vec::new();
    for (page,((&[w,h],flux),cells)) in sizes.iter().zip(flux).zip(cells).enumerate() {
        let (w,h)=(w as usize,h as usize);
        if w==0 || h==0 || w*h>MAX_PAGE_WORDS || flux.len()<w*h {continue;}
        for (ordinal,(index,fine)) in cells.iter().enumerate() {
            if *index>=w*h {continue;}
            let score=error(flux,w,h,*index,fine);
            if score>=MIN_ERROR {candidates.push((std::cmp::Reverse(score),page,*index,ordinal));}
        }
    }
    candidates.sort_unstable();
    let eligible=candidates.len(); let mut stored=0; let mut total=0;
    for (_,page,index,ordinal) in candidates {
        if admitted[page].contains_key(&index) {continue;}
        let [w,h]=sizes[page].map(|v|v as usize);
        let needed=footprint(w,index);
        let extra=needed.iter().flatten().filter(|i|!tiles[page].contains(*i)).count();
        let old=page_words(w,h,tiles[page].len());
        let next=page_words(w,h,tiles[page].len()+extra);
        if next>page_limit || total-old+next>total_limit {continue;}
        total=total-old+next;
        tiles[page].extend(needed.into_iter().flatten());
        admitted[page].insert(index,cells[page][ordinal].1);
        stored+=1;
    }
    let mut pages=vec![Vec::new();sizes.len()];
    let mut total_tiles=0;
    let mut histogram=[0usize;3];
    let mut actual_words=0usize;
    for (page,words) in pages.iter_mut().enumerate() {
        if tiles[page].is_empty(){continue;}
        let [w,h]=sizes[page].map(|v|v as usize);
        let mut ordered:Vec<_>=tiles[page].drain().collect(); ordered.sort_unstable();
        let count=ordered.len(); total_tiles+=count;
        let rows=directory_rows(w,h);
        let reserved=page_words(w,h,count);
        // Admission reserves the all-8x upper bound. Actual storage is smaller
        // when lower density fits. Separate bands may waste a stripe on small
        // pages; in that case retain the original all-8x layout instead of
        // exceeding the admission budget. Never drop an admitted record here.
        let resolved=&admitted[page]; let flux=&flux[page];
        let mut baked:Vec<_>=ordered.par_iter().map(|&index| {
            let reference=make_tile(flux,w,h,index,resolved);
            let level=choose_level(&reference);
            ResolvedTile {index,reference,level}
        }).collect();
        let mut counts=[0usize;3];
        for tile in &baked {counts[tile.level]+=1;}
        let mut len=bands_words(rows,counts);
        if len>reserved {
            for tile in &mut baked {tile.level=2;}
            counts=[0,0,count]; len=reserved;
        }
        debug_assert!(len<=reserved && len<=page_limit);
        actual_words+=len;
        for l in 0..3 {histogram[l]+=counts[l];}
        baked.sort_unstable_by_key(|tile|(tile.level,tile.index));
        words.resize(len,0);
        words[..HEADER].copy_from_slice(&[MAGIC,w as u32,h as u32,len as u32]);
        // Disjoint horizontal bands share one physical RGBA8 atlas. A single
        // table entry packs x/y, channel, support bits, and density code.
        let mut band_y=rows;
        let mut begin=0;
        for level in 0..3 {
            let side=LEVEL_SIDES[level]; let step=LEVEL_STEPS[level];
            let columns=ATLAS_WIDTH/side;
            let band=&baked[begin..begin+counts[level]];
            let height=band_rows(level,band.len());
            for (ordinal,tile) in band.iter().enumerate() {
                let slot=ordinal/4; let channel=ordinal%4;
                let px=(slot%columns)*side; let py=band_y+(slot/columns)*side;
                let x=tile.index%w; let y=tile.index/w;
                let mut support=0u32;
                for dy in 0..2 {for dx in 0..2 {
                    let neighbor=(y+dy).min(h-1)*w+(x+dx).min(w-1);
                    if resolved.contains_key(&neighbor){support|=1<<(dy*2+dx);}
                }}
                debug_assert!(px+side<=ATLAS_WIDTH && py+side<=4096 && support!=0);
                words[HEADER+tile.index]=px as u32 | ((py as u32)<<12) | ((channel as u32)<<24) | (support<<26) | ((level as u32)<<30);
            }
            words[band_y*ATLAS_WIDTH..(band_y+height)*ATLAS_WIDTH].par_chunks_mut(side*ATLAS_WIDTH).enumerate().for_each(|(row,stripe)| {
                let start=row*columns*4; let end=(start+columns*4).min(band.len());
                for ordinal in start..end {
                    let tile=&band[ordinal].reference;
                    let x=((ordinal-start)/4)*side; let channel=ordinal%4;
                    for sy in 0..side {for sx in 0..side {
                        let rx=1+sx.saturating_sub(1).min(side-3)*step;
                        let ry=1+sy.saturating_sub(1).min(side-3)*step;
                        stripe[sy*ATLAS_WIDTH+x+sx]|=(tile[ry*SIDE+rx] as u32)<<(channel*8);
                    }}
                }
            });
            band_y+=height; begin+=band.len();
        }
        debug_assert_eq!(band_y*ATLAS_WIDTH,len);
    }
    if stored!=0 { rverbose!(2, "[WorldLighting] filtered adaptive sun: {stored} fine cells, {total_tiles} virtual tiles including transitions, {:.2} MiB total (one page lookup + hardware bilinear)",actual_words as f64*4.0/1048576.0);
        rverbose!(2, "[WorldLighting] adaptive sun density: 2x={} 4x={} 8x={} tiles; {:.2} MiB actual / {:.2} MiB all-8x reserved",histogram[0],histogram[1],histogram[2],actual_words as f64*4.0/1048576.0,total as f64*4.0/1048576.0);
    }
    (pages,stored,eligible)
}

pub(in crate::renderer::lighting) fn valid([w,h]:[u32;2],words:&[u32])->bool {
    w>0 && h>0 && (w as usize).saturating_mul(h as usize)<MAX_PAGE_WORDS
        && words.len()>directory_rows(w as usize,h as usize)*ATLAS_WIDTH
        && words.len()%ATLAS_WIDTH==0 && words.len()<=MAX_PAGE_WORDS
        && words.get(..HEADER)==Some(&[MAGIC,w,h,words.len() as u32][..])
}


// RGB irradiance is HDR, unlike scalar celestial visibility. Normalize each
// channel independently for the existing signed residual codec; the page
// header stores its linear scale. One physical tile contains all three colors.
pub(super) const LOCAL_MAGIC:u32=0x31424752;
const LOCAL_HEADER:usize=8;
const LOCAL_WORDS:usize=64*1024*1024/4;
pub(super) type RgbFine=std::collections::BTreeMap<usize,[[f32;3];64]>;

/// Reserve the physical filter footprint before expensive receiver tracing.
/// Use the worst (8x) tile size, exactly as pack_local_page's admission test.
/// Each page receives a conservative share of the aggregate RGB budget.
pub(super) struct LocalFineBudget {
    width: usize,
    rows: usize,
    words: usize,
    tiles: HashSet<usize>,
}
impl LocalFineBudget {
    pub(super) fn new([w,h]:[u32;2],pages:usize)->Self {
        let width=w as usize;
        Self {width,rows:(LOCAL_HEADER+width*h as usize).div_ceil(ATLAS_WIDTH),
            words:(LOCAL_WORDS/pages.max(1)).min(MAX_PAGE_WORDS),tiles:HashSet::new()}
    }
    pub(super) fn admit(&mut self,index:usize)->bool {
        let footprint=footprint(self.width,index);
        let extra=footprint.iter().flatten().filter(|i|!self.tiles.contains(*i)).count();
        let rows=self.rows+(self.tiles.len()+extra).div_ceil(COLUMNS)*SIDE;
        if rows*ATLAS_WIDTH>self.words {return false;}
        self.tiles.extend(footprint.into_iter().flatten());
        true
    }
}


// Accumulate only the correction from each fixture. Other fixtures still use
// their own coarse bilinear contribution at these positions. This is linear
// even when several differently colored lamps overlap the same shadow edge.
pub(super) fn add_local_fine(size:[u32;2],layer:&[f32],color:[f32;3],mut fine:Vec<(usize,[f32;64])>,out:&mut RgbFine,cap:usize) {
    let [w,h]=size.map(|v|v as usize);
    fine.par_iter_mut().with_min_len(64).for_each(|(index,values)| {
        for (j,value) in values.iter_mut().enumerate() {
            let x=(*index%w*GRID+j%GRID) as f32;
            let y=(*index/w*GRID+j/GRID) as f32;
            // No unit clamp: local irradiance can be greater than one.
            *value-=local_coarse(layer,w,h,x,y);
        }
    });
    for (index,values) in fine {
        if !out.contains_key(&index) && out.len()>=cap {continue;}
        let dest=out.entry(index).or_insert([[0.0;3];64]);
        for (dest,value) in dest.iter_mut().zip(values) {for c in 0..3 {dest[c]+=value*color[c];}}
    }
}
fn local_coarse(flux:&[f32],w:usize,h:usize,x:f32,y:f32)->f32 {
    let x=(x+0.5)/GRID as f32-0.5; let y=(y+0.5)/GRID as f32-0.5;
    let ix=x.floor() as i32; let iy=y.floor() as i32;
    let get=|x:i32,y:i32| flux[y.clamp(0,h as i32-1) as usize*w+x.clamp(0,w as i32-1) as usize].max(0.0);
    bilerp(get(ix,iy),get(ix+1,iy),get(ix,iy+1),get(ix+1,iy+1),x-x.floor(),y-y.floor())
}

pub(super) fn pack_local_pages(sizes:&[[u32;2]],totals:&[Vec<f32>],fine:Vec<RgbFine>)->Vec<Vec<u32>> {
    let mut budget=LOCAL_WORDS;
    let mut pages=Vec::with_capacity(sizes.len());
    for ((&size,rgb),fine) in sizes.iter().zip(totals).zip(fine) {
        let page=pack_local_page(size,rgb,fine,budget.min(MAX_PAGE_WORDS));
        budget-=page.len(); pages.push(page);
    }
    rverbose!(1, "[WorldLighting] adaptive local RGB detail: {:.2} MiB",(LOCAL_WORDS-budget) as f64*4.0/1048576.0);
    pages
}
fn pack_local_page([w,h]:[u32;2],rgb:&[f32],fine:RgbFine,budget:usize)->Vec<u32> {
    let (w,h)=(w as usize,h as usize); let n=w*h;
    if n==0 || rgb.len()!=3*n || fine.is_empty() {return Vec::new();}
    // Store signed *corrections*, not 8-bit absolute HDR irradiance. A
    // bright texel elsewhere must not quantize a dim lamp's entire edge away.
    let mut scales=[1e-6f32;3];
    for (&i,values) in &fine {if i<n {for v in values {for c in 0..3 {scales[c]=scales[c].max(v[c].abs());}}}}
    // The additional interpolation-knot correction is bounded by 1/8 of
    // the neighboring coarse range (two axes, spacing 1/8 luxel). Use the
    // largest local range, rather than the atlas's brightest RGB texel.
    let mut knot_bound=[0.0f32;3];
    for &i in fine.keys() {if i>=n {continue;} let x=i%w;let y=i/w;
        for c in 0..3 {let mut lo=f32::INFINITY;let mut hi=0.0f32;
            for yy in y.saturating_sub(2)..=(y+2).min(h-1) {for xx in x.saturating_sub(2)..=(x+2).min(w-1) {
                let v=rgb[c*n+yy*w+xx].max(0.0);lo=lo.min(v);hi=hi.max(v);
            }}
            knot_bound[c]=knot_bound[c].max((hi-lo)*0.125);
        }
    }
    for c in 0..3 {scales[c]+=knot_bound[c];}
    let mut candidates=Vec::new();
    let input_cells=fine.len();
    for (&i,values) in &fine {if i>=n {continue;}
        let score=values.iter().flat_map(|v|(0..3).map(move |c| {
            let d=i32::from(encode(v[c]/scales[c]))-128;(d*d) as u64
        })).sum::<u64>();
        if score>=MIN_ERROR {candidates.push((std::cmp::Reverse(score),i));}
    }
    candidates.sort_unstable_by_key(|v|(v.0,v.1));
    let error_cells=candidates.len();
    let rows=(LOCAL_HEADER+n).div_ceil(ATLAS_WIDTH);
    let mut admitted=HashSet::new();
    let mut tiles=HashSet::new();
    let words_for=|count:usize| (rows+count.div_ceil(COLUMNS)*SIDE)*ATLAS_WIDTH;
    for (_,i) in candidates {
        let needed=footprint(w,i);
        let extra=needed.iter().flatten().filter(|j|!tiles.contains(*j)).count();
        if words_for(tiles.len()+extra)>budget {continue;}
        tiles.extend(needed.into_iter().flatten());
        admitted.insert(i);
    }
    if tiles.is_empty(){return Vec::new();}
    rverbose!(2, "[WorldLighting] local detail cells: {}/{} retained, {} above error threshold, {} filter tiles, RGB correction scales {:?}",admitted.len(),input_cells,error_cells,tiles.len(),scales);
    let reserved=words_for(tiles.len());
    let mut baked:Vec<_>=tiles.into_par_iter().map(|i| {
        let refs:[[u8;SIDE*SIDE];3]=std::array::from_fn(|c|make_local_tile(&rgb[c*n..(c+1)*n],w,h,i,&fine,&admitted,c,scales[c]));
        let level=refs.iter().map(choose_level).max().unwrap_or(2);
        (i,refs,level)
    }).collect();
    let mut counts=[0usize;3]; for t in &baked {counts[t.2]+=1;}
    let band=|l:usize,count:usize|count.div_ceil(ATLAS_WIDTH/LEVEL_SIDES[l])*LEVEL_SIDES[l];
    let mut len=(rows+(0..3).map(|l|band(l,counts[l])).sum::<usize>())*ATLAS_WIDTH;
    if len>reserved {for t in &mut baked {t.2=2;} counts=[0,0,baked.len()];len=reserved;}
    baked.sort_unstable_by_key(|t|(t.2,t.0));
    let mut words=vec![0u32;len];
    words[..LOCAL_HEADER].copy_from_slice(&[LOCAL_MAGIC,w as u32,h as u32,len as u32,scales[0].to_bits(),scales[1].to_bits(),scales[2].to_bits(),0]);
    let mut y=rows; let mut begin=0;
    for l in 0..3 {
        let side=LEVEL_SIDES[l];let step=LEVEL_STEPS[l];let columns=ATLAS_WIDTH/side;
        for (ordinal,(i,refs,_)) in baked[begin..begin+counts[l]].iter().enumerate() {
            let px=ordinal%columns*side;let py=y+ordinal/columns*side;
            words[LOCAL_HEADER+*i]=px as u32 | ((py as u32)<<12) | (1<<26) | ((l as u32)<<30);
            for sy in 0..side {for sx in 0..side {
                let rx=1+sx.saturating_sub(1).min(side-3)*step;let ry=1+sy.saturating_sub(1).min(side-3)*step;
                let j=ry*SIDE+rx;
                words[(py+sy)*ATLAS_WIDTH+px+sx]=u32::from(refs[0][j]) | (u32::from(refs[1][j])<<8) | (u32::from(refs[2][j])<<16);
            }}
        }
        y+=band(l,counts[l]);begin+=counts[l];
    }
    words
}
// Same nested knots and guard border as the celestial tile, but keep
// linear HDR corrections as floats until the final signed-byte encoding.
fn make_local_tile(flux:&[f32],w:usize,h:usize,index:usize,fine:&RgbFine,admitted:&HashSet<usize>,channel:usize,scale:f32)->[u8;SIDE*SIDE] {
    let bx=index%w*GRID;let by=index/w*GRID;
    let maxx=w*GRID-1;let maxy=h*GRID-1;
    let mut taps=[[Tap::default();GRID+1];GRID+1];
    for sy in 0..=GRID {for sx in 0..=GRID {
        let px=(bx+sx).min(maxx);let py=(by+sy).min(maxy);
        let cell=(py/GRID)*w+px/GRID;
        let v=if admitted.contains(&cell) {fine.get(&cell)}else{None};
        taps[sy][sx]=Tap{coarse:local_coarse(flux,w,h,px as f32,py as f32),delta:v.map_or(0.0,|v|v[(py%GRID)*GRID+px%GRID][channel]),support:if v.is_some(){1.0}else{0.0}};
    }}
    let mut interior=[[128u8;INTERVALS+1];INTERVALS+1];
    for sy in 0..=INTERVALS {for sx in 0..=INTERVALS {
        let ix=(sx/2).min(GRID-1);let iy=(sy/2).min(GRID-1);
        let fx=(sx as f32*0.5-ix as f32).clamp(0.0,1.0);let fy=(sy as f32*0.5-iy as f32).clamp(0.0,1.0);
        let a=taps[iy][ix];let b=taps[iy][ix+1];let c=taps[iy+1][ix];let d=taps[iy+1][ix+1];
        let mut delta=bilerp(a.delta,b.delta,c.delta,d.delta,fx,fy);
        if sx==GRID-1 || sy==GRID-1 {
            let support=bilerp(a.support,b.support,c.support,d.support,fx,fy);
            if support>0.0 {let actual=local_coarse(flux,w,h,(bx as f32+sx as f32*0.5).min(maxx as f32),(by as f32+sy as f32*0.5).min(maxy as f32));
                delta+=support*(bilerp(a.coarse,b.coarse,c.coarse,d.coarse,fx,fy)-actual);}
        }
        interior[sy][sx]=encode(delta/scale);
    }}
    std::array::from_fn(|i|interior[(i/SIDE).saturating_sub(1).min(INTERVALS)][(i%SIDE).saturating_sub(1).min(INTERVALS)])
}
pub(in crate::renderer::lighting) fn valid_local([w,h]:[u32;2],words:&[u32])->bool {
    w>0 && h>0 && words.len()<=LOCAL_WORDS && words.len()%ATLAS_WIDTH==0
        && words.len()>(LOCAL_HEADER+(w as usize).saturating_mul(h as usize)).div_ceil(ATLAS_WIDTH)*ATLAS_WIDTH
        && words.get(..4)==Some(&[LOCAL_MAGIC,w,h,words.len() as u32][..])
        && words[4..7].iter().all(|&v| {let f=f32::from_bits(v);f.is_finite() && f>0.0})
}
// GPU layout. The CPU/disk payloads keep one directory entry per lightmap
// texel; almost all are empty, so the upload compacts them to two levels: one
// word per 8x8 block of texels (0 = no tile in it, else the word address of
// the block's 64 entries). Header: [0] first row of the celestial tiles,
// [3] address of the RGB block table (0 = no RGB tiles), [4..7] RGB scales,
// [7] first row of the RGB tiles. The celestial block table follows the header.
// An entry's Y is relative to its own tile rows, which keeps it in 12 bits.
const GPU_HEADER:usize=16;
const BLOCK:usize=8;
fn compact_directory(entries:&[u32],w:usize,h:usize,rows:usize,out:&mut Vec<u32>) {
    let columns=w.div_ceil(BLOCK);
    let table=out.len();
    out.resize(table+columns*h.div_ceil(BLOCK),0);
    for (i,&entry) in entries.iter().enumerate() {
        if entry==0 {continue;}
        let (x,y)=(i%w,i/w);
        let slot=table+y/BLOCK*columns+x/BLOCK;
        if out[slot]==0 {
            out[slot]=out.len() as u32;
            out.resize(out.len()+BLOCK*BLOCK,0);
        }
        let leaf=out[slot] as usize;
        out[leaf+y%BLOCK*BLOCK+x%BLOCK]=entry-((rows as u32)<<12);
    }
}
pub(in crate::renderer::lighting) fn combine_detail(size:[u32;2],sun:&[u32],local:&[u32],limit:u32)->(Vec<u32>,bool,bool) {
    let has_sun=valid(size,sun);
    let has_local=valid_local(size,local);
    let (w,h)=(size[0] as usize,size[1] as usize); let n=w*h;
    let sun_rows=directory_rows(w,h);
    let local_rows=(LOCAL_HEADER+n).div_ceil(ATLAS_WIDTH);
    let sun_tiles=if has_sun {&sun[sun_rows*ATLAS_WIDTH..]} else {&[][..]};
    let build=|include_local:bool| {
        let mut words=vec![0u32;GPU_HEADER];
        // Without celestial tiles this is an all-zero block table.
        compact_directory(if has_sun {&sun[HEADER..HEADER+n]} else {&[][..]},w,h,sun_rows,&mut words);
        if include_local {
            words[3]=words.len() as u32;
            words[4..7].copy_from_slice(&local[4..7]);
            compact_directory(&local[LOCAL_HEADER..LOCAL_HEADER+n],w,h,local_rows,&mut words);
        }
        words.resize(words.len().next_multiple_of(ATLAS_WIDTH),0);
        words[0]=(words.len()/ATLAS_WIDTH) as u32;
        words.extend_from_slice(sun_tiles);
        if include_local {
            words[7]=(words.len()/ATLAS_WIDTH) as u32;
            words.extend_from_slice(&local[local_rows*ATLAS_WIDTH..]);
        }
        words
    };
    if has_local {
        let words=build(true);
        if words.len()<=ATLAS_WIDTH*limit.min(8192) as usize {return (words,has_sun,true);}
    }
    if has_sun {(build(false),true,false)} else {(Vec::new(),false,false)}
}

#[cfg(test)]
mod tests {
    use super::*;
    /// Every texel finds the same tile through the GPU's two-level table as
    /// through the CPU page's flat directory.
    fn assert_same_tiles([w,h]:[u32;2],page:&[u32],header:usize,gpu:&[u32],table:usize,row:usize) {
        let (w,h)=(w as usize,h as usize);
        for y in 0..h {for x in 0..w {
            let entry=page[header+y*w+x];
            let leaf=gpu[table+y/BLOCK*w.div_ceil(BLOCK)+x/BLOCK] as usize;
            let found=if leaf==0 {0} else {gpu[leaf+y%BLOCK*BLOCK+x%BLOCK]};
            assert_eq!(entry==0,found==0,"{x} {y}");
            if entry==0 {continue;}
            assert_eq!(entry&0xff000fff,found&0xff000fff);
            let side=LEVEL_SIDES[(entry>>30) as usize];
            let (px,from,to)=((entry&4095) as usize,((entry>>12)&4095) as usize,((found>>12)&4095) as usize+row);
            for sy in 0..side {
                let (a,b)=((from+sy)*ATLAS_WIDTH+px,(to+sy)*ATLAS_WIDTH+px);
                assert_eq!(page[a..a+side],gpu[b..b+side]);
            }
        }}
    }
    #[test]
    fn gpu_directory_finds_every_tile_across_blocks() {
        let size=[21u32,19]; let n=21*19;
        let flux=vec![0.0;n];
        let cells=(0..n).step_by(7).map(|i|(i,[(80+i%170) as u8;64])).collect();
        let (pages,_,_)=pack_pages(&[size],&[flux],&[cells]);
        let (gpu,has_sun,has_local)=combine_detail(size,&pages[0],&[],4096);
        assert!(has_sun&&!has_local); assert_eq!(gpu[3],0);
        assert_same_tiles(size,&pages[0],HEADER,&gpu,GPU_HEADER,gpu[0] as usize);
    }
    fn lookup(words:&[u32],w:usize,h:usize,x:f32,y:f32)->f32 {
        if words.is_empty(){return 0.0;}
        let x=x.clamp(0.0,(w*8-1) as f32); let y=y.clamp(0.0,(h*8-1) as f32);
        let cx=x as usize/8; let cy=y as usize/8;
        let entry=words[HEADER+cy*w+cx]; if entry==0{return 0.0;}
        let px=(entry&4095) as usize; let py=((entry>>12)&4095) as usize; let channel=(entry>>24)&3;
        let scale=(1u32<<(entry>>30)) as f32*0.5;
        let lx=1.0+(x-cx as f32*8.0)*scale; let ly=1.0+(y-cy as f32*8.0)*scale;
        let ix=lx.floor() as usize; let iy=ly.floor() as usize;
        let get=|i,j| (((words[(py+j)*ATLAS_WIDTH+px+i]>>(channel*8))&255) as f32-128.0)/127.0;
        bilerp(get(ix,iy),get(ix+1,iy),get(ix,iy+1),get(ix+1,iy+1),lx.fract(),ly.fract())
    }
    #[test] fn local_fine_budget_reserves_transition_tiles() {
        let mut b=LocalFineBudget::new([32,32],1);
        b.words=(b.rows+SIDE)*ATLAS_WIDTH;
        assert!(b.admit(33));
        assert_eq!(b.tiles.len(),4);
        assert!(b.admit(33));
        assert_eq!(b.tiles.len(),4);
        b.words=b.rows*ATLAS_WIDTH;
        assert!(!b.admit(200));
        assert_eq!(b.tiles.len(),4);
    }
    #[test] fn local_rgb_hdr_detail_and_shared_texture() {
        let size=[3,3]; let n=9;
        let mut rgb=vec![0.0;3*n];
        rgb[..n].fill(2.0); rgb[n..2*n].fill(0.25);
        let mut fine=RgbFine::new();
        fine.insert(4,[[2.0,0.25,0.0];64]); // actual RGB is [4,0.5,0]
        let local=pack_local_page(size,&rgb,fine,LOCAL_WORDS);
        assert!(valid_local(size,&local));
        let entry=local[LOCAL_HEADER+4]; assert_ne!(entry,0);
        let x=(entry&4095) as usize+1; let y=((entry>>12)&4095) as usize+1;
        let pixel=local[y*ATLAS_WIDTH+x];
        for c in 0..3 {
            let scale=f32::from_bits(local[4+c]);
            let delta=(((pixel>>(8*c))&255) as f32-128.0)/127.0*scale;
            let expected=[2.0,0.25,0.0][c];
            assert!((delta-expected).abs()<=scale*0.02);
        }
        let (sun,_,_)=pack_pages(&[size],&[vec![0.0;n]],&[vec![(4,[255;64])]]);
        let (both,has_sun,has_local)=combine_detail(size,&sun[0],&local,4096);
        assert!(has_sun&&has_local); assert_eq!(both[4..7],local[4..7]);
        assert_same_tiles(size,&sun[0],HEADER,&both,GPU_HEADER,both[0] as usize);
        assert_same_tiles(size,&local,LOCAL_HEADER,&both,both[3] as usize,both[7] as usize);
        let (lamp_only,has_sun,has_local)=combine_detail(size,&[],&local,4096);
        assert!(!has_sun&&has_local); assert_eq!(lamp_only[GPU_HEADER],0);
        assert_same_tiles(size,&local,LOCAL_HEADER,&lamp_only,lamp_only[3] as usize,lamp_only[7] as usize);
    }
    #[test] fn exact_full_support_and_coarse_knot() {
        let size=[3,3]; let flux=vec![0.,1.,0.,1.,0.,1.,0.,1.,0.];
        let cells=(0..9).map(|i|(i,[128;64])).collect();
        let (pages,n,_)=pack_pages(&[size],&[flux.clone()],&[cells]);
        assert_eq!(n,9); assert!(valid(size,&pages[0]));
        for sy in 0..=46 {for sx in 0..=46 {
            let x=sx as f32*0.5; let y=sy as f32*0.5;
            let result=fine_coarse(&flux,3,3,x,y)+lookup(&pages[0],3,3,x,y);
            assert!((result-128.0/255.0).abs()<0.013,"{x} {y}: {result}");
        }}
    }
    #[test] fn transition_and_missing_tiles() {
        let (pages,n,_)=pack_pages(&[[4,4]],&[vec![0.0;16]],&[vec![(5,[255;64])]]);
        assert_eq!(n,1); let p=&pages[0];
        assert!((lookup(p,4,4,7.5,7.5)-0.25).abs()<0.005);
        assert!((lookup(p,4,4,7.5,8.0)-0.5).abs()<0.005);
        assert!((lookup(p,4,4,8.0,8.0)-1.0).abs()<0.005);
        assert_eq!(lookup(p,4,4,6.0,8.0),0.0);
        assert_eq!(lookup(p,4,4,24.0,24.0),0.0);
    }
    #[test] fn budget_includes_directory_and_transitions() {
        let sizes=[[8,8],[8,8]]; let flux=[vec![0.;64],vec![0.;64]];
        let cells=[vec![(0,[40;64])],vec![(9,[255;64])]];
        let cap=page_words(8,8,4);
        let (pages,n,eligible)=pack_with_budget(&sizes,&flux,&cells,cap,cap);
        assert_eq!((n,eligible),(1,2)); assert!(pages[0].is_empty());
        assert!(physical_words(pages[1].len())<=cap);
        assert!(valid([8,8],&pages[1]));
    }
    #[test] fn flat_skip() {
        let (pages,n,_)=pack_pages(&[[8,8]],&[vec![0.;64]],&[vec![(0,[0;64])]]);
        assert_eq!(n,0); assert!(pages[0].is_empty());
    }
    #[test] fn density_selection() {
        let make=|sample:fn(usize,usize)->u8| {
            let mut t=[128;SIDE*SIDE];
            for y in 0..SIDE {for x in 0..SIDE {
                t[y*SIDE+x]=sample(x.saturating_sub(1).min(INTERVALS),y.saturating_sub(1).min(INTERVALS));
            }} t
        };
        assert_eq!(choose_level(&make(|x,y| (64+x*2+y) as u8)),0);
        assert_eq!(choose_level(&make(|x,_| if x<=2 {(128+x*8) as u8} else {(144-(x-2)*2) as u8})),1);
        assert_eq!(choose_level(&make(|x,_| if x<3 {64} else {192})),2);
    }
    #[test] fn mixed_density_layout_and_error_bound() {
        // Enough tiles to allocate different bands without stripe overhead
        // defeating compression. Uniform interiors and discontinuous
        // neighboring cells produce a mix of simple and high-detail tiles.
        let w=96usize; let h=96usize;
        let flux=vec![0.0;w*h];
        let cells:Vec<_>=(0..w*h).map(|i|(i,if i%w<48 {[128;64]} else {
            let mut v=[0;64]; for y in 0..8 {for x in 0..8 {v[y*8+x]=if x<3 {64}else{192};}} v
        })).collect();
        let reference:HashMap<_,_>=cells.iter().copied().collect();
        let (pages,n,_)=pack_pages(&[[w as u32,h as u32]],&[flux.clone()],&[cells]);
        assert_eq!(n,w*h);
        let p=&pages[0]; assert!(p.len()<page_words(w,h,w*h));
        let mut counts=[0usize;3];
        for i in 0..w*h {counts[(p[HEADER+i]>>30) as usize]+=1;}
        assert!(counts[0]>0 && counts[2]>0);
        for i in [0,46,47,48,49,w*50+48,w*h-1] {
            let t=make_tile(&flux,w,h,i,&reference);
            for y in 0..=16 {for x in 0..=16 {
                let px=(i%w*8) as f32+x as f32*0.5;
                let py=(i/w*8) as f32+y as f32*0.5;
                if px>(w*8-1) as f32 || py>(h*8-1) as f32 {continue;}
                let expect=(t[(y+1)*SIDE+x+1] as f32-128.0)/127.0;
                assert!((lookup(p,w,h,px,py)-expect).abs()<=1.01/127.0);
            }}
        }
    }
}
