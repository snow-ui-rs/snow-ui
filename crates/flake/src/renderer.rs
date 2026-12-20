use std::ops::Range;

use wgpu::util::DeviceExt;

use crate::text_render::TextRenderResources;
use crate::{Color, PaintFrame, Rect, RoundedRectNode, WidgetId};

mod geometry;
use geometry::{intersects, push_rect, push_shadow, push_shape, scissor_rect};

const SHADER: &str = include_str!("renderer/shapes.wgsl");
const PRESENT_SHADER: &str = include_str!("renderer/present.wgsl");
const VERTEX_ATTRIBUTES: [wgpu::VertexAttribute; 9] = wgpu::vertex_attr_array![
    0 => Float32x2,
    1 => Float32x4,
    2 => Float32x2,
    3 => Float32x2,
    4 => Float32,
    5 => Float32,
    6 => Float32x4,
    7 => Float32,
    8 => Float32
];

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenderError {
    InvalidViewport,
    TooManyVertices,
    TextPrepare(String),
    TextRender(String),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RenderViewport {
    pub physical_size: [u32; 2],
    pub scale_factor: f32,
}

struct RegionDraw {
    scissor: [u32; 4],
    background_vertices: Range<u32>,
    content_vertices: Range<u32>,
}

#[derive(Clone, Copy)]
enum ShapeRef<'a> {
    Rect(&'a crate::FillRect),
    RoundedRect(&'a RoundedRectNode),
}

impl ShapeRef<'_> {
    fn id(self) -> WidgetId {
        match self {
            Self::Rect(node) => node.id,
            Self::RoundedRect(node) => node.id,
        }
    }

    fn z_index(self) -> i32 {
        match self {
            Self::Rect(node) => node.z_index,
            Self::RoundedRect(node) => node.z_index,
        }
    }
}

/// Basic wgpu renderer for retained rectangle, rounded-rectangle, and text frames.
pub struct WgpuRenderer {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    background_pipeline: wgpu::RenderPipeline,
    present_pipeline: wgpu::RenderPipeline,
    present_bind_group_layout: wgpu::BindGroupLayout,
    text: Option<TextRenderResources>,
}

impl WgpuRenderer {
    pub fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("snow-ui-flake rectangle shader"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let pipeline = create_pipeline(
            device,
            &shader,
            format,
            "snow-ui-flake rectangle pipeline",
            Some(wgpu::BlendState::ALPHA_BLENDING),
        );
        let background_pipeline = create_pipeline(
            device,
            &shader,
            format,
            "snow-ui-flake damage background pipeline",
            None,
        );
        let present_shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("snow-ui-flake present shader"),
            source: wgpu::ShaderSource::Wgsl(PRESENT_SHADER.into()),
        });
        let present_bind_group_layout =
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("snow-ui-flake present bind group layout"),
                entries: &[wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                }],
            });
        let present_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("snow-ui-flake present pipeline layout"),
                bind_group_layouts: &[&present_bind_group_layout],
                immediate_size: 0,
            });
        let present_pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("snow-ui-flake present pipeline"),
            layout: Some(&present_pipeline_layout),
            vertex: wgpu::VertexState {
                module: &present_shader,
                entry_point: Some("vs_main"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            fragment: Some(wgpu::FragmentState {
                module: &present_shader,
                entry_point: Some("fs_main"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview_mask: None,
            cache: None,
        });
        Self {
            format,
            pipeline,
            background_pipeline,
            present_pipeline,
            present_bind_group_layout,
            text: None,
        }
    }

    /// Encode a frame into a command buffer for the supplied render target.
    ///
    /// `viewport_size` is the target size in physical pixels. Paint coordinates
    /// are logical pixels and are scaled by `scale_factor` for scissor testing.
    pub fn encode_frame(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        frame: &PaintFrame,
        render_viewport: RenderViewport,
        background: Color,
    ) -> Result<wgpu::CommandBuffer, RenderError> {
        let viewport_size = render_viewport.physical_size;
        let scale_factor = render_viewport.scale_factor;
        if viewport_size[0] == 0
            || viewport_size[1] == 0
            || !scale_factor.is_finite()
            || scale_factor <= 0.0
        {
            return Err(RenderError::InvalidViewport);
        }
        if !frame.full && frame.damage.is_empty() {
            let encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("snow-ui-flake empty paint frame"),
            });
            return Ok(encoder.finish());
        }

        let viewport = Rect {
            x: 0.0,
            y: 0.0,
            width: viewport_size[0] as f32 / scale_factor,
            height: viewport_size[1] as f32 / scale_factor,
        };
        if !frame.text.is_empty() {
            if self.text.is_none() {
                self.text = Some(TextRenderResources::new(device, queue, self.format));
            }
            let text = self.text.as_mut().expect("text resources were initialized");
            text.prepare(device, queue, &frame.text, viewport_size, scale_factor)
                .map_err(RenderError::TextPrepare)?;
        }
        let full_damage = [viewport];
        let damage_regions = if frame.full {
            &full_damage[..]
        } else {
            &frame.damage[..]
        };
        let mut shapes: Vec<_> = frame
            .commands
            .iter()
            .map(ShapeRef::Rect)
            .chain(frame.rounded_rects.iter().map(ShapeRef::RoundedRect))
            .collect();
        shapes.sort_by_key(|shape| (shape.z_index(), shape.id()));

        let mut vertices: Vec<[f32; 18]> = Vec::new();
        let mut regions = Vec::new();

        for damage in damage_regions {
            let Some(scissor) = scissor_rect(*damage, viewport_size, scale_factor) else {
                continue;
            };
            let background_start =
                u32::try_from(vertices.len()).map_err(|_| RenderError::TooManyVertices)?;
            if !frame.full {
                push_rect(&mut vertices, viewport, viewport, background);
            }
            let background_end =
                u32::try_from(vertices.len()).map_err(|_| RenderError::TooManyVertices)?;
            let content_start = background_end;
            for shape in &shapes {
                match shape {
                    ShapeRef::Rect(command) if intersects(command.bounds, *damage) => {
                        push_shape(
                            &mut vertices,
                            command.bounds,
                            viewport,
                            command.color,
                            0.0,
                            None,
                            None,
                        );
                    }
                    ShapeRef::RoundedRect(command)
                        if intersects(command.visual_bounds(), *damage) =>
                    {
                        if let Some(shadow) = command.shadow {
                            push_shadow(&mut vertices, command, shadow, viewport);
                        }
                        if intersects(command.bounds, *damage) {
                            push_shape(
                                &mut vertices,
                                command.bounds,
                                viewport,
                                command.color,
                                command.corner_radius,
                                command.border,
                                command.bevel,
                            );
                        }
                    }
                    _ => {}
                }
            }
            let end = u32::try_from(vertices.len()).map_err(|_| RenderError::TooManyVertices)?;
            regions.push(RegionDraw {
                scissor,
                background_vertices: background_start..background_end,
                content_vertices: content_start..end,
            });
        }

        let buffer = if vertices.is_empty() {
            None
        } else {
            Some(
                device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
                    label: Some("snow-ui-flake rectangle vertices"),
                    contents: bytemuck::cast_slice(&vertices),
                    usage: wgpu::BufferUsages::VERTEX,
                }),
            )
        };
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("snow-ui-flake paint frame"),
        });
        if regions.is_empty() && !frame.full {
            return Ok(encoder.finish());
        }

        let color_attachments = [Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: if frame.full {
                    wgpu::LoadOp::Clear(to_wgpu_color(background))
                } else {
                    wgpu::LoadOp::Load
                },
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snow-ui-flake paint pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        for region in &regions {
            pass.set_scissor_rect(
                region.scissor[0],
                region.scissor[1],
                region.scissor[2],
                region.scissor[3],
            );
            if let Some(buffer) = &buffer {
                pass.set_vertex_buffer(0, buffer.slice(..));
                if !region.background_vertices.is_empty() {
                    pass.set_pipeline(&self.background_pipeline);
                    pass.draw(region.background_vertices.clone(), 0..1);
                }
                if !region.content_vertices.is_empty() {
                    pass.set_pipeline(&self.pipeline);
                    pass.draw(region.content_vertices.clone(), 0..1);
                }
            }
            if !frame.text.is_empty() {
                let text = self.text.as_mut().expect("text resources were initialized");
                text.render(&mut pass).map_err(RenderError::TextRender)?;
            }
        }

        drop(pass);
        Ok(encoder.finish())
    }

    /// Copy a persistent render texture to a newly acquired surface texture.
    pub fn encode_present(
        &self,
        device: &wgpu::Device,
        source: &wgpu::TextureView,
        target: &wgpu::TextureView,
        background: Color,
    ) -> wgpu::CommandBuffer {
        let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("snow-ui-flake present bind group"),
            layout: &self.present_bind_group_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::TextureView(source),
            }],
        });
        let color_attachments = [Some(wgpu::RenderPassColorAttachment {
            view: target,
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(to_wgpu_color(background)),
                store: wgpu::StoreOp::Store,
            },
        })];
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("snow-ui-flake present frame"),
        });
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("snow-ui-flake present pass"),
            color_attachments: &color_attachments,
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&self.present_pipeline);
        pass.set_bind_group(0, &bind_group, &[]);
        pass.draw(0..3, 0..1);
        drop(pass);
        encoder.finish()
    }
}

fn create_pipeline(
    device: &wgpu::Device,
    shader: &wgpu::ShaderModule,
    format: wgpu::TextureFormat,
    label: &'static str,
    blend: Option<wgpu::BlendState>,
) -> wgpu::RenderPipeline {
    device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
        label: Some(label),
        layout: None,
        vertex: wgpu::VertexState {
            module: shader,
            entry_point: Some("vs_main"),
            compilation_options: Default::default(),
            buffers: &[wgpu::VertexBufferLayout {
                array_stride: std::mem::size_of::<[f32; 18]>() as wgpu::BufferAddress,
                step_mode: wgpu::VertexStepMode::Vertex,
                attributes: &VERTEX_ATTRIBUTES,
            }],
        },
        primitive: wgpu::PrimitiveState::default(),
        depth_stencil: None,
        multisample: wgpu::MultisampleState::default(),
        fragment: Some(wgpu::FragmentState {
            module: shader,
            entry_point: Some("fs_main"),
            compilation_options: Default::default(),
            targets: &[Some(wgpu::ColorTargetState {
                format,
                blend,
                write_mask: wgpu::ColorWrites::ALL,
            })],
        }),
        multiview_mask: None,
        cache: None,
    })
}

fn to_wgpu_color(color: Color) -> wgpu::Color {
    wgpu::Color {
        r: color.red as f64,
        g: color.green as f64,
        b: color.blue as f64,
        a: color.alpha as f64,
    }
}
