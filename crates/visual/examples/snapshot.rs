//! Draws the instruments without a window and saves them as pictures.
//! Run: cargo run -p rocket_visual --example snapshot -- <folder>

use egui_wgpu::{Renderer, ScreenDescriptor, wgpu};
use rocket_visual::Scene;
use std::io::Write;
use std::task::{Context, Poll, Waker};

const W: u32 = 512; // 512 × 4 bytes is a multiple of 256, which wgpu needs
const H: u32 = 1280;
/// Pixels per egui point, so the panel is 341 points wide.
const SCALE: f32 = 1.5;

/// Runs a wgpu request to its end.
fn wait<T>(future: impl Future<Output = T>) -> T {
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(value) = future.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return value;
        }
        std::thread::yield_now();
    }
}

fn main() {
    let folder = std::path::PathBuf::from(std::env::args().nth(1).expect("give a folder to save in"));
    let instance = wgpu::Instance::default();
    let adapter = wait(instance.request_adapter(&Default::default())).expect("no graphics card");
    let (device, queue) = wait(adapter.request_device(&Default::default())).expect("no device");
    let format = wgpu::TextureFormat::Rgba8Unorm;

    let starship = Scene {
        time: 4.3,
        duration: 14.0,
        level: 0.8,
        throttle: 1.0,
        engine_count: 33.0,
        jet_size: 7.5,
        exhaust_velocity: 3_200.0,
        peak_frequency: 9.0,
        rumble: 0.6,
        bass: 0.7,
        crackle: 0.5,
        shocks: 0.3,
        distance: 0.0,
    };
    for (name, scene) in [
        ("starship", starship),
        ("off", Scene { engine_count: 9.0, throttle: 0.0, level: 0.0, ..starship }),
        ("far", Scene { time: 12.0, throttle: 0.63, engine_count: 27.0, peak_frequency: 12.0, jet_size: 4.8, shocks: 1.0, distance: 7.0, ..starship }),
        ("small_motor", Scene { engine_count: 1.0, peak_frequency: 180.0, jet_size: 0.25, shocks: 0.1, ..starship }),
    ] {
        let size = wgpu::Extent3d { width: W, height: H, depth_or_array_layers: 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let view = texture.create_view(&Default::default());
        let pixels = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (W * H * 4) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });

        // Let egui turn the shapes into triangles.
        let ctx = egui::Context::default();
        ctx.set_pixels_per_point(SCALE);
        let input = || egui::RawInput {
            screen_rect: Some(egui::Rect::from_min_size(
                egui::Pos2::ZERO,
                egui::vec2(W as f32, H as f32) / SCALE,
            )),
            ..Default::default()
        };
        // The scale only takes effect after a first, empty frame.
        let mut first = ctx.run_ui(input(), |_| {});
        let mut output = ctx.run_ui(input(), |ui| rocket_visual::show(ui, &scene));
        let triangles = ctx.tessellate(std::mem::take(&mut output.shapes), output.pixels_per_point);

        let mut renderer = Renderer::new(&device, format, Default::default());
        // The letters are in a texture, which egui sends in pieces.
        for textures in [&mut first.textures_delta, &mut output.textures_delta] {
            for (id, changes) in &textures.set {
                for change in changes {
                    renderer.update_texture(&device, &queue, *id, change);
                }
            }
            textures.clear();
        }
        let screen = ScreenDescriptor { size_in_pixels: [W, H], pixels_per_point: output.pixels_per_point };
        let mut encoder = device.create_command_encoder(&Default::default());
        renderer.update_buffers(&device, &queue, &mut encoder, &triangles, &screen);
        {
            let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: Default::default(),
                })],
                ..Default::default()
            });
            renderer.render(&mut pass.forget_lifetime(), &triangles, &screen);
        }
        let layout = wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(W * 4), rows_per_image: None };
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo { buffer: &pixels, layout },
            size,
        );
        queue.submit([encoder.finish()]);
        pixels.slice(..).map_async(wgpu::MapMode::Read, |r| r.expect("could not read the picture"));
        device.poll(wgpu::PollType::wait_indefinitely()).expect("drawing failed");

        // PPM is the simplest picture format: a short header, then the colours.
        let path = folder.join(format!("{name}.ppm"));
        let mut file = std::io::BufWriter::new(std::fs::File::create(&path).expect("could not save"));
        writeln!(file, "P6 {W} {H} 255").unwrap();
        for pixel in pixels.slice(..).get_mapped_range().expect("not readable").as_chunks::<4>().0 {
            file.write_all(&pixel[..3]).unwrap();
        }
        println!("{}", path.display());
    }
}
