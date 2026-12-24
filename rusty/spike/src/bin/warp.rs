//! What does one full-window area cost in the pixel shader? Offscreen, without egui and without a window, to find out why a
//! picture is so dear on a Windows machine without a graphics card. `warp` prints ms per million pixels for shader variants.
use eframe::wgpu::{self, util::DeviceExt};
const SHADER: &str = "
struct V { @builtin(position) p: vec4<f32>, @location(0) uv: vec2<f32>, @location(1) c: vec4<f32> };
struct L { mode: u32, dither: u32, a: u32, b: u32 };
@group(0) @binding(0) var<uniform> l: L;
@group(0) @binding(1) var t: texture_2d<f32>;
@group(0) @binding(2) var s: sampler;
@vertex fn vs(@builtin(vertex_index) i: u32) -> V { let q = vec2<f32>(f32((i << 1u) & 2u), f32(i & 2u)); return V(vec4<f32>(q * 2.0 - 1.0, 0.0, 1.0), q * 0.01, vec4<f32>(0.2, 0.3, 0.4, 0.9)); }
fn noise(c: vec4<f32>, p: vec4<f32>) -> vec4<f32> { if l.dither == 1u { let n = (fract(52.9829189 * fract(0.06711056 * p.x + 0.00583715 * p.y)) - 0.5) * 0.95; return vec4<f32>(c.rgb + n / 255.0, c.a); } return c; }
@fragment fn flat_(v: V) -> @location(0) vec4<f32> { return noise(v.c, v.p); }
@fragment fn sampled(v: V) -> @location(0) vec4<f32> { return noise(v.c * textureSample(t, s, v.uv), v.p); }
@fragment fn level0(v: V) -> @location(0) vec4<f32> { return noise(v.c * textureSampleLevel(t, s, v.uv, 0.0), v.p); }
@fragment fn load1(v: V) -> @location(0) vec4<f32> { return noise(v.c * textureLoad(t, vec2<i32>(v.uv * 1024.0), 0), v.p); }
@fragment fn load4(v: V) -> @location(0) vec4<f32> { let q = v.uv * 1024.0 - 0.5; let f = fract(q); let i = vec2<i32>(floor(q)); let m = vec2<i32>(1023);
  let a = textureLoad(t, clamp(i, vec2<i32>(0), m), 0); let b = textureLoad(t, clamp(i + vec2<i32>(1, 0), vec2<i32>(0), m), 0); let c = textureLoad(t, clamp(i + vec2<i32>(0, 1), vec2<i32>(0), m), 0); let d = textureLoad(t, clamp(i + vec2<i32>(1, 1), vec2<i32>(0), m), 0);
  return noise(v.c * mix(mix(a, b, f.x), mix(c, d, f.x), f.y), v.p); }
";
fn main() {
    let mut compilers = vec![("FXC", wgpu::Dx12Compiler::Fxc)];
    if let Some(p) = std::env::args().nth(1) { compilers.push(("DXC", wgpu::Dx12Compiler::DynamicDxc { dxc_path: p })); }
    for (n, c) in compilers { let mut d = wgpu::InstanceDescriptor::new_without_display_handle_from_env(); d.backend_options.dx12.shader_compiler = c; run(n, wgpu::Instance::new(d)); }
}
fn run(name: &str, inst: wgpu::Instance) {
    let block = |f| pollster::block_on(f); let ad: wgpu::Adapter = block(inst.request_adapter(&Default::default())).expect("adapter"); let i = ad.get_info();
    println!("\n{name}: {} {:?} {:?}, driver {}", i.name, i.backend, i.device_type, i.driver_info);
    let (dev, q) = pollster::block_on(ad.request_device(&wgpu::DeviceDescriptor { required_limits: ad.limits(), ..Default::default() })).expect("device");
    let (w, h) = (1600u32, 900u32); let fmt = wgpu::TextureFormat::Bgra8Unorm;
    let tex = |w, h, format, usage| dev.create_texture(&wgpu::TextureDescriptor { label: None, size: wgpu::Extent3d { width: w, height: h, depth_or_array_layers: 1 }, mip_level_count: 1, sample_count: 1, dimension: wgpu::TextureDimension::D2, format, usage, view_formats: &[] });
    let out = tex(w, h, fmt, wgpu::TextureUsages::RENDER_ATTACHMENT).create_view(&Default::default());
    let font = tex(1024, 1024, wgpu::TextureFormat::Rgba8Unorm, wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST);
    q.write_texture(font.as_image_copy(), &[255u8; 4 << 20], wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(4096), rows_per_image: None }, font.size());
    let sampler = dev.create_sampler(&wgpu::SamplerDescriptor { mag_filter: wgpu::FilterMode::Linear, min_filter: wgpu::FilterMode::Linear, ..Default::default() });
    let m = dev.create_shader_module(wgpu::ShaderModuleDescriptor { label: None, source: wgpu::ShaderSource::Wgsl(SHADER.into()) });
    let f = wgpu::ShaderStages::FRAGMENT; let e = |binding, ty| wgpu::BindGroupLayoutEntry { binding, visibility: f, ty, count: None };
    let bl = dev.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor { label: None, entries: &[e(0, wgpu::BindingType::Buffer { ty: wgpu::BufferBindingType::Uniform, has_dynamic_offset: false, min_binding_size: None }), e(1, wgpu::BindingType::Texture { sample_type: wgpu::TextureSampleType::Float { filterable: true }, view_dimension: wgpu::TextureViewDimension::D2, multisampled: false }), e(2, wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering))] });
    let pl = dev.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor { bind_group_layouts: &[Some(&bl)], ..Default::default() });
    for (what, entry, dither) in [("no texture", "flat_", 0u32), ("no texture, dither", "flat_", 1), ("textureSample", "sampled", 0), ("textureSample, dither (egui)", "sampled", 1), ("textureSampleLevel 0, dither", "level0", 1), ("one textureLoad, dither", "load1", 1), ("four textureLoad, dither", "load4", 1)] {
        let u = dev.create_buffer_init(&wgpu::util::BufferInitDescriptor { label: None, contents: &[0, dither, 0, 0].iter().flat_map(|x: &u32| x.to_le_bytes()).collect::<Vec<_>>(), usage: wgpu::BufferUsages::UNIFORM });
        let bg = dev.create_bind_group(&wgpu::BindGroupDescriptor { label: None, layout: &bl, entries: &[wgpu::BindGroupEntry { binding: 0, resource: u.as_entire_binding() }, wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::TextureView(&font.create_view(&Default::default())) }, wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::Sampler(&sampler) }] });
        let p = dev.create_render_pipeline(&wgpu::RenderPipelineDescriptor { label: None, layout: Some(&pl), vertex: wgpu::VertexState { module: &m, entry_point: Some("vs"), compilation_options: Default::default(), buffers: &[] }, primitive: Default::default(), depth_stencil: None, multisample: Default::default(),
            fragment: Some(wgpu::FragmentState { module: &m, entry_point: Some(entry), compilation_options: Default::default(), targets: &[Some(wgpu::ColorTargetState { format: fmt, blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING), write_mask: wgpu::ColorWrites::ALL })] }), multiview_mask: None, cache: None });
        let mut ms = vec![];
        for _ in 0..12 {
            let t = std::time::Instant::now(); let mut enc = dev.create_command_encoder(&Default::default());
            { let mut r = enc.begin_render_pass(&wgpu::RenderPassDescriptor { color_attachments: &[Some(wgpu::RenderPassColorAttachment { view: &out, depth_slice: None, resolve_target: None, ops: wgpu::Operations { load: wgpu::LoadOp::Clear(wgpu::Color::BLACK), store: wgpu::StoreOp::Store } })], ..Default::default() });
              r.set_pipeline(&p); r.set_bind_group(0, &bg, &[]); for _ in 0..4 { r.draw(0..3, 0..1); } }
            q.submit([enc.finish()]); dev.poll(wgpu::PollType::wait_indefinitely()).unwrap(); ms.push(t.elapsed().as_secs_f64() * 1e3);
        }
        ms.remove(0); ms.sort_by(f64::total_cmp); println!("  {what:<32} {:>8.2} ms per million pixels (median of 11)", ms[ms.len() / 2] / (4.0 * w as f64 * h as f64 / 1e6));
    }
}
