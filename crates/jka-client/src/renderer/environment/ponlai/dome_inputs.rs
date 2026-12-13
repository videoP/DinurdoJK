//! Bind the original dome to the native bake, night, cloud and haze resources.
//! No guessed haze texture or implicit cloud-history endpoint. The caller must
//! supply the actual per-view temporal output and matching haze light volume.
use super::{Atmosphere,cloud_runtime::CloudGpu,night_assets::NightAssets,sky_bake::Products,sky_track::FrameState,raster::Snapshot};
use wgpu::BindingResource as B;
const ID3:[f64;9]=[1.,0.,0.,0.,1.,0.,0.,0.,1.];
pub struct DomeInputs<'a>{
    pub bake:Products<'a>,pub atmo:&'a Atmosphere,pub cloud:&'a CloudGpu,pub night:&'a NightAssets,
    pub view:&'a wgpu::TextureView,pub depth:&'a wgpu::TextureView,pub flash:&'a wgpu::TextureView,
    pub haze:&'a wgpu::TextureView,pub haze_sampler:&'a wgpu::Sampler,
}
impl DomeInputs<'_>{
    /// Known baked/lighting fields for an explicit frozen endpoint. Caller fills
    /// view camera, temporal history, haze, band matrix and current pre-exposure.
    pub fn snapshot(&self,state:&FrameState)->Result<Snapshot,String>{
        let mut s=Snapshot::new("sky-dome")?;state.apply_raster(&mut s)?;
        s.set(1,0,"sky.panoramaReadA",&[self.bake.panorama_read])?;
        s.set(1,0,"sky.panoramaReadB",&[self.bake.panorama_read])?;
        // Upstream explicit publication has identical endpoints on first bake.
        s.set(1,0,"sky.blend",&[0.])?;
        // Deck and meter are 1x1 render targets with identity UV transforms.
        s.set(1,0,"nodeUniform49",&ID3)?;s.set(1,0,"nodeUniform112",&ID3)?;
        // Original MeshBasicNodeMaterial opacity defaults to 1.
        s.set(1,0,"nodeUniform105",&[1.])?;
        Ok(s)
    }
    /// All 27 non-uniform bindings of the original dome's object group. The
    /// two unnamed 1x1 textures are the deck and geometric-mean meter,
    /// as identified by their shader consumers (deckPattern and exp2(alpha)).
    pub fn bindings(&self)->Result<Vec<(u32,u32,B<'_>)>,String>{
        let row=self.atmo.lut_view(4).ok_or("missing Ponlai sky row")?;
        let mie=self.atmo.lut_view(5).ok_or("missing Ponlai Mie sky row")?;
        let clamp=self.cloud.clamp_sampler();let dome=self.cloud.dome_sampler();let n=self.night;
        Ok(vec![
            (1,1,B::Sampler(self.bake.sampler)),(1,2,B::TextureView(self.bake.panorama)),
            (1,3,B::Sampler(self.bake.sampler)),(1,4,B::TextureView(self.bake.panorama)),
            (1,5,B::Sampler(clamp)),(1,6,B::TextureView(self.view)),
            (1,7,B::Sampler(clamp)),(1,8,B::TextureView(self.flash)),
            (1,9,B::Sampler(dome)),(1,10,B::TextureView(&self.cloud.dome.view)),
            (1,11,n.words().as_entire_binding()),(1,12,n.records().as_entire_binding()),
            (1,13,B::Sampler(clamp)),(1,14,B::TextureView(row)),
            (1,15,B::Sampler(clamp)),(1,16,B::TextureView(mie)),
            (1,17,B::TextureView(self.bake.deck)),(1,18,self.cloud.column_buffer().as_entire_binding()),
            (1,19,B::Sampler(self.haze_sampler)),(1,20,B::TextureView(self.haze)),
            (1,21,B::Sampler(clamp)),(1,22,B::TextureView(self.depth)),
            (1,23,B::Sampler(n.sampler())),(1,24,B::TextureView(n.height())),
            (1,25,B::Sampler(n.sampler())),(1,26,B::TextureView(n.colour())),
            (1,27,B::TextureView(self.bake.irradiance)),
        ])
    }
}
