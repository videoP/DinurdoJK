//! Independent compact celestial-flux residual atlas. Only edge cells with
//! meaningful error are stored; the coarse lightmap remains authoritative.
//! One texture per source page, with a two-level directory and 8x8 fine records.
//! Not a hardware sparse image: allocation is proportional to retained words.
const MAGIC: u32 = 0x34414e53; // v4: residual + exact coarse interpolation stencil
const HEADER: usize = 4;
const BLOCK: usize = 8;
const GRID: usize = 8;
const RESIDUAL_WORDS: usize = GRID * GRID / 4;
const WORDS: usize = RESIDUAL_WORDS + 9;
pub(super) const MAX_PAGE_WORDS: usize = 2048 * 2048;
pub(super) const MAX_TOTAL_WORDS: usize = 64 * 1024 * 1024 / 4;
const MIN_ERROR: u64 = 4; // Ignore negligible summed squared byte error.

pub(super) type Cell = (usize, [u8; GRID*GRID]);

pub(super) fn enabled(cached_texel: u32, aa: u8, debug: u8) -> bool {
    cached_texel != 0 && aa == 3 && debug == 0
}

// Compact atlas shape calculation; independent of coarse page extent.
pub(in crate::renderer::lighting) fn texture_extent(len: usize) -> [u32;2] {
    let width = len.clamp(1,2048);
    [width as u32, len.max(1).div_ceil(width) as u32]
}
pub(super) fn physical_words(len: usize) -> usize {
    if len==0 { return 0; }
    let [w,h]=texture_extent(len);
    w as usize * h as usize
}
fn directory_len(w:usize,h:usize)->usize { HEADER + w.div_ceil(BLOCK)*h.div_ceil(BLOCK) }

fn coarse_at(flux: &[f32], w: usize, h: usize, x: f32, y: f32) -> f32 {
    let ix=x.floor() as i32; let iy=y.floor() as i32;
    let tx=x-x.floor(); let ty=y-y.floor();
    let get=|x:i32,y:i32| flux[y.clamp(0,h as i32-1) as usize*w+x.clamp(0,w as i32-1) as usize].clamp(0.0,1.0);
    let a=get(ix,iy)*(1.0-tx)+get(ix+1,iy)*tx;
    let b=get(ix,iy+1)*(1.0-tx)+get(ix+1,iy+1)*tx;
    a*(1.0-ty)+b*ty
}

fn residual(flux:&[f32], w:usize,h:usize,index:usize,fine:&[u8;64])->([u32;WORDS],u64) {
    let x=index%w; let y=index/w;
    let mut out=[0u32;WORDS]; let mut error=0u64;
    for sy in 0..GRID { for sx in 0..GRID {
        let i=sy*GRID+sx;
        let px=x as f32+(sx as f32+0.5)/GRID as f32-0.5;
        let py=y as f32+(sy as f32+0.5)/GRID as f32-0.5;
        let delta=fine[i] as f32/255.0-coarse_at(flux,w,h,px,py);
        let quantized=(127.0*delta.clamp(-1.0,1.0)).round() as i32;
        error+=(quantized*quantized) as u64;
        out[i/4]|=((128+quantized) as u32)<<((i%4)*8);
    }}
    // The fine lattice straddles a coarse texel center every eight samples.
    // Bilinear interpolation of residuals alone leaves a coarse-grid kink.
    // Preserve the exact local coarse basis (nine f32 words) to undo it.
    for j in 0..9 {
        let nx=(x as i32+j as i32%3-1).clamp(0,w as i32-1) as usize;
        let ny=(y as i32+j as i32/3-1).clamp(0,h as i32-1) as usize;
        out[RESIDUAL_WORDS+j]=flux[ny*w+nx].clamp(0.0,1.0).to_bits();
    }
    (out,error)
}

/// Admit globally by squared reconstruction error, stable ties by page/cell.
/// Account for physical row padding, directory, and block table overhead.
/// Existing blocks and the first page allocation consume budget only once.
pub(super) fn pack_pages(sizes:&[[u32;2]], flux:&[Vec<f32>], cells:&[Vec<Cell>]) -> (Vec<Vec<u32>>,usize,usize) {
    pack_with_budget(sizes,flux,cells,MAX_TOTAL_WORDS,MAX_PAGE_WORDS)
}
fn pack_with_budget(sizes:&[[u32;2]], flux:&[Vec<f32>], cells:&[Vec<Cell>], total_limit:usize,page_limit:usize) -> (Vec<Vec<u32>>,usize,usize) {
    let mut pages=vec![Vec::<u32>::new();sizes.len()];
    let mut candidates=Vec::new();
    for (page,((&[w,h],flux),cells)) in sizes.iter().zip(flux).zip(cells).enumerate() {
        let (w,h)=(w as usize,h as usize);
        if w==0 || h==0 || flux.len()<w*h {continue;}
        for (ordinal,(index,fine)) in cells.iter().enumerate() {
            if *index>=w*h {continue;}
            let (_,score)=residual(flux,w,h,*index,fine);
            if score>=MIN_ERROR { candidates.push((std::cmp::Reverse(score),page,*index,ordinal)); }
        }
    }
    candidates.sort_unstable();
    let eligible=candidates.len(); let mut stored=0; let mut total=0usize;
    for (_,page,index,ordinal) in candidates {
        let [w,h]=sizes[page].map(|v|v as usize);
        let x=index%w; let y=index/w;
        let words=&mut pages[page];
        let dir=HEADER+(y/BLOCK)*w.div_ceil(BLOCK)+x/BLOCK;
        let base=if words.is_empty() {directory_len(w,h)} else {words.len()};
        let table=words.get(dir).copied().unwrap_or(0) as usize;
        let local=(y%BLOCK)*BLOCK+x%BLOCK;
        if table!=0 && words[table+local]!=0 {continue;}
        let next_len=base+WORDS+if table==0 {BLOCK*BLOCK}else{0};
        let next_physical=physical_words(next_len);
        let next_total=total-physical_words(words.len())+next_physical;
        if next_physical>page_limit || next_total>total_limit {continue;}
        if words.is_empty() { words.resize(base,0); }
        if table==0 {
            words[dir]=words.len() as u32;
            words.resize(words.len()+BLOCK*BLOCK,0);
        }
        let slot=words[dir] as usize+local;
        words[slot]=words.len() as u32;
        let (record,_)=residual(&flux[page],w,h,index,&cells[page][ordinal].1);
        words.extend(record);
        total=next_total; stored+=1;
    }
    for (words,&[w,h]) in pages.iter_mut().zip(sizes) {
        if !words.is_empty() {
            let len=words.len() as u32;
            words[..HEADER].copy_from_slice(&[MAGIC,w,h,len]);
        }
    }
    (pages,stored,eligible)
}

pub(in crate::renderer::lighting) fn valid([w,h]:[u32;2], words:&[u32])->bool {
    w>0 && h>0 && words.len()>directory_len(w as usize,h as usize)
        && physical_words(words.len())<=MAX_PAGE_WORDS
        && words.get(..HEADER)==Some(&[MAGIC,w,h,words.len() as u32][..])
}

#[cfg(test)]
mod tests {
    use super::*;
    fn read(words:&[u32],w:usize,x:usize,y:usize,sx:usize,sy:usize)->f32 {
        if words.is_empty() {return 0.0;}
        let b=words[HEADER+(y/8)*w.div_ceil(8)+x/8] as usize;
        if b==0 {return 0.0;} let c=words[b+(y%8)*8+x%8] as usize;
        if c==0{return 0.0;} let i=sy*8+sx;
        (((words[c+i/4]>>((i%4)*8))&255) as f32-128.0)/127.0
    }
    #[test] fn packed_residual_preserves_subtexel_shadow() {
        let size=[64,64]; let flux=vec![0.5;4096];
        let mut fine=[0;64]; for y in 0..8 { for x in 4..8 { fine[y*8+x]=255; }}
        let (pages,n,_)=pack_pages(&[size],&[flux],&[vec![(18*64+17,fine)]]);
        let words=&pages[0]; assert!(valid(size,words)); assert_eq!(n,1);
        assert!((0.5+read(words,64,17,18,0,0)).abs()<0.005);
        assert!((0.5+read(words,64,17,18,7,7)-1.0).abs()<0.005);
        assert_eq!(read(words,64,16,18,0,0),0.0);
    }
    #[test] fn error_priority_across_pages_and_budget() {
        let sizes=[[8,8],[8,8]]; let flux=[vec![0.;64],vec![0.;64]];
        let cells=[vec![(0,[40;64])],vec![(0,[255;64])]];
        let (pages,n,eligible)=pack_with_budget(&sizes,&flux,&cells,94,94);
        assert_eq!((n,eligible),(1,2)); assert!(pages[0].is_empty());
        assert_eq!(read(&pages[1],8,0,0,0,0),1.0);
        assert!(valid([8,8],&pages[1]));
    }
    #[test] fn independent_capacity_and_flat_skip() {
        let cells=(0..64).map(|i|(i,[255;64])).collect();
        let (pages,n,_)=pack_pages(&[[8,8]],&[vec![0.;64]],&[cells]);
        assert_eq!(n,64); assert_eq!(pages[0].len(),5+64+64*WORDS);
        let (pages,n,_)=pack_pages(&[[8,8]],&[vec![0.;64]],&[vec![(0,[0;64])]]);
        assert_eq!(n,0); assert!(pages[0].is_empty());
        assert_eq!(texture_extent(2049),[2048,2]);
    }
    #[test] fn actual_lookup_shader_validates() {
        let full=include_str!("lightmap_sun.wgsl");
        let start=full.find("fn adaptive_sun_word(").unwrap();
        let end=full.find("fn refine_composed_sun(").unwrap();
        let text=format!("@group(0) @binding(0) var static_sun_detail: texture_2d<f32>;\n{}\n@fragment fn fs(@location(0) uv:vec2<f32>)->@location(0) vec4<f32> {{return vec4(adaptive_sun_delta(uv));}}",&full[start..end]);
        let module=wgpu::naga::front::wgsl::parse_str(&text).unwrap();
        wgpu::naga::valid::Validator::new(wgpu::naga::valid::ValidationFlags::all(),wgpu::naga::valid::Capabilities::all()).validate(&module).unwrap();
    }
}
