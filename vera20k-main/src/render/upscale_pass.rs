//! The match frame in the window.
//!
//! A match lays out its frame (battlefield, sidebar, messages, cursor) in
//! frame pixels: the window size divided by the Options zoom, in the window's
//! shape or the original 4:3 (`ZoomGeometry`). The battlefield and the frame's
//! interface are drawn at the frame's own pixels into a composition that is
//! the frame's source size: the world camera's zoom is the wheel zoom, and
//! the UI camera draws frame pixels 1:1
//! (`BatchRenderer::update_match_camera`). This pass holds that composition's
//! depth ([`UpscalePass::depth_view`]) and scales the finished composition
//! into the window's frame rect, centred between black bars
//! ([`UpscalePass::present`]): a whole zoom (200%, 300%) copies each source
//! pixel as a block and stays sharp; a step between (150%) blends the two
//! source pixels a window pixel straddles by how much of it each covers, so
//! only the seams soften. With the original 4:3 shape the frame is the
//! largest 4:3 rectangle that fits, so the pass runs even at 100%. The
//! front-end menus never come here: they fit the window on their own.
//!
//! The active-game shells (the pause menu and the like) paint at frame
//! pixels into the pass's source target too, and the pass scales that to the
//! window ([`UpscalePass::draw`]).
//!
//! Depends on: `render/gpu.rs` (GpuContext), `render/scaled_copy.rs` (the copy)
//! and the Zoom setting's geometry (`ui::main_menu_dialogs::options::ZoomGeometry`).

use super::gpu::GpuContext;
use super::scaled_copy::{ScaledSurface, create_depth_target};
use crate::ui::main_menu_dialogs::options::ZoomGeometry;

/// GPU resources for the zoom pass.
pub struct UpscalePass {
    /// The shells' frame, at frame pixels, scaled into the window.
    surface: ScaledSurface,
    /// Depth for the match composition, the frame at its own pixels.
    // Kept with its view for GPU resource ownership.
    _composition_depth_texture: wgpu::Texture,
    composition_depth: wgpu::TextureView,
    geometry: ZoomGeometry,
}

impl UpscalePass {
    /// Create a pass for `geometry`'s frame in the window it was computed
    /// for.
    pub fn new(gpu: &GpuContext, geometry: ZoomGeometry) -> Self {
        let surface = ScaledSurface::new(
            gpu.device(),
            "Zoom",
            gpu.surface_format(),
            (geometry.src_width, geometry.src_height),
            None,
        );
        let (_composition_depth_texture, composition_depth) = create_depth_target(
            gpu.device(),
            "Match composition",
            (geometry.src_width, geometry.src_height),
        );
        let pass = Self {
            surface,
            _composition_depth_texture,
            composition_depth,
            geometry,
        };
        pass.place(gpu);
        pass
    }

    pub fn geometry(&self) -> ZoomGeometry {
        self.geometry
    }

    /// Follow a new window size or zoom.
    pub fn set_geometry(&mut self, gpu: &GpuContext, geometry: ZoomGeometry) {
        if geometry == self.geometry {
            return;
        }
        self.surface
            .resize(gpu.device(), (geometry.src_width, geometry.src_height));
        if (geometry.src_width, geometry.src_height)
            != (self.geometry.src_width, self.geometry.src_height)
        {
            (self._composition_depth_texture, self.composition_depth) = create_depth_target(
                gpu.device(),
                "Match composition",
                (geometry.src_width, geometry.src_height),
            );
        }
        self.geometry = geometry;
        self.place(gpu);
    }

    /// The shells' source texture, at frame pixels.
    pub fn color_texture(&self) -> &wgpu::Texture {
        self.surface.color_texture()
    }

    /// Depth for the match composition: the frame at its own pixels.
    pub fn depth_view(&self) -> &wgpu::TextureView {
        &self.composition_depth
    }

    /// Source render width.
    pub fn src_width(&self) -> u32 {
        self.geometry.src_width
    }

    /// Source render height.
    pub fn src_height(&self) -> u32 {
        self.geometry.src_height
    }

    /// Zoom the shells' source texture into `target_view`, a window-sized
    /// target.
    pub fn draw(&self, encoder: &mut wgpu::CommandEncoder, target_view: &wgpu::TextureView) {
        self.draw_from(encoder, target_view, None);
    }

    /// Zoom a retained frame-pixel `source` (a match frame's or an
    /// active-game shell's cursor-free composition) the same way. Used only
    /// for a requested screenshot or a modal over it; ordinary frames keep
    /// the persistent bind group.
    pub(crate) fn draw_texture(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        target_view: &wgpu::TextureView,
    ) {
        let bind_group = self.surface.bind_group_for(device, source);
        self.draw_from(encoder, target_view, Some(&bind_group));
    }

    /// Put `source`, a match composition at the frame's pixels, into the
    /// window-sized `destination` at the frame's origin, scaled by the zoom,
    /// with black outside it.
    pub(crate) fn present(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        destination: &wgpu::Texture,
    ) {
        self.draw_texture(
            device,
            encoder,
            source,
            &destination.create_view(&Default::default()),
        );
    }

    fn draw_from(
        &self,
        encoder: &mut wgpu::CommandEncoder,
        target_view: &wgpu::TextureView,
        source: Option<&wgpu::BindGroup>,
    ) {
        // The window outside the frame is black.
        let mut pass = clear_pass(encoder, target_view, "Zoom Pass");
        let (x, y) = self.geometry.origin;
        let (width, height) = self.geometry.frame_size();
        self.surface.draw(&mut pass, source, [x, y, width, height]);
    }

    fn place(&self, gpu: &GpuContext) {
        let geometry = self.geometry;
        self.surface.place(
            gpu.queue(),
            (geometry.origin.0 as f32, geometry.origin.1 as f32),
            geometry.scale(),
            geometry.is_sharp(),
        );
    }
}

/// A pass over `view` that clears it to black.
fn clear_pass<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
    label: &'static str,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some(label),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            resolve_target: None,
            depth_slice: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        multiview_mask: None,
    })
}
