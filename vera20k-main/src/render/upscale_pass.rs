//! The match frame in the window.
//!
//! A match lays out its frame (battlefield, sidebar, messages, cursor) in
//! frame pixels: the window size divided by the Options zoom, in the window's
//! shape or the original 4:3 (`ZoomGeometry`). The battlefield and the frame's
//! interface are drawn at the frame's pixels scaled by the internal quality
//! factor into the composition: the world camera's zoom is the wheel zoom
//! times the factor, and the UI camera draws composition pixels 1:1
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
    /// Depth for the match composition, the frame at its pixels times the
    /// internal quality factor.
    // Kept with its view for GPU resource ownership.
    _composition_depth_texture: wgpu::Texture,
    composition_depth: wgpu::TextureView,
    composition: (u32, u32),
    geometry: ZoomGeometry,
}

impl UpscalePass {
    /// Create a pass for `geometry`'s frame in the window it was computed
    /// for, with the match composition at `composition` pixels.
    pub fn new(gpu: &GpuContext, geometry: ZoomGeometry, composition: (u32, u32)) -> Self {
        let surface = ScaledSurface::new(
            gpu.device(),
            "Zoom",
            gpu.surface_format(),
            (geometry.src_width, geometry.src_height),
            None,
        );
        let (_composition_depth_texture, composition_depth) =
            create_depth_target(gpu.device(), "Match composition", composition);
        let pass = Self {
            surface,
            _composition_depth_texture,
            composition_depth,
            composition,
            geometry,
        };
        pass.place(gpu);
        pass
    }

    pub fn geometry(&self) -> ZoomGeometry {
        self.geometry
    }

    /// Follow a new window size, zoom or quality factor.
    pub fn set_geometry(
        &mut self,
        gpu: &GpuContext,
        geometry: ZoomGeometry,
        composition: (u32, u32),
    ) {
        if geometry == self.geometry && composition == self.composition {
            return;
        }
        if (geometry.src_width, geometry.src_height)
            != (self.geometry.src_width, self.geometry.src_height)
        {
            self.surface
                .resize(gpu.device(), (geometry.src_width, geometry.src_height));
        }
        if composition != self.composition {
            (self._composition_depth_texture, self.composition_depth) =
                create_depth_target(gpu.device(), "Match composition", composition);
        }
        self.geometry = geometry;
        self.composition = composition;
        self.place(gpu);
    }

    /// The shells' source texture, at frame pixels.
    pub fn color_texture(&self) -> &wgpu::Texture {
        self.surface.color_texture()
    }

    /// Depth for the match composition: the frame at its pixels times the
    /// quality factor.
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
        // The window outside the frame is black.
        let mut pass = clear_pass(encoder, target_view, "Zoom Pass");
        let (x, y) = self.geometry.origin;
        let (width, height) = self.geometry.frame_size();
        self.surface.draw(&mut pass, None, [x, y, width, height]);
    }

    /// Put `source`, a match composition (frame pixels times the quality
    /// factor), into the window-sized `destination` at the frame's origin,
    /// scaled by the zoom, with black outside it.
    pub fn present(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        destination: &wgpu::Texture,
    ) {
        let (x, y) = self.geometry.origin;
        let size = self.geometry.frame_size();
        self.draw_source(
            device,
            queue,
            encoder,
            source,
            &destination.create_view(&Default::default()),
            (x, y),
            size,
        );
    }

    /// Put `source` into the top-left `corner` of `destination`, as a
    /// retained cursor-free composition restored under a shell painting that
    /// corner of the frame.
    pub fn present_corner(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        destination: &wgpu::Texture,
        corner: (u32, u32),
    ) {
        self.draw_source(
            device,
            queue,
            encoder,
            source,
            &destination.create_view(&Default::default()),
            (0, 0),
            corner,
        );
    }

    /// Draw `source` over `size` at `origin` of `target_view`, with black
    /// outside it. The placement follows the source's actual size, so a
    /// composition below the frame's pixels lands in the same frame rect.
    fn draw_source(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        source: &wgpu::Texture,
        target_view: &wgpu::TextureView,
        (x, y): (u32, u32),
        (width, height): (u32, u32),
    ) {
        let (source_width, source_height) = (source.width().max(1), source.height().max(1));
        let scale = width as f32 / source_width as f32;
        let sharp = width % source_width == 0
            && height % source_height == 0
            && width / source_width == height / source_height;
        let bind_group = self.surface.bind_group_placed(
            device,
            queue,
            source,
            (x as f32, y as f32),
            scale,
            sharp,
        );
        let mut pass = clear_pass(encoder, target_view, "Zoom Pass");
        self.surface
            .draw(&mut pass, Some(&bind_group), [x, y, width, height]);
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

/// A frame rect at `scale` composition pixels per frame pixel, cut to
/// `target` (the app's `RendererState::frame_to_composition`).
pub fn scale_frame_rect(
    scale: f32,
    (target_width, target_height): (u32, u32),
    (x, y, width, height): (u32, u32, u32, u32),
) -> [u32; 4] {
    let edge = |v: u32, limit: u32| ((v as f32 * scale).round() as u32).min(limit);
    let left = edge(x, target_width);
    let top = edge(y, target_height);
    let right = edge(x.saturating_add(width), target_width);
    let bottom = edge(y.saturating_add(height), target_height);
    [left, top, right - left, bottom - top]
}
