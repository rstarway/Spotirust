//! Offline hardware check for the Windows cover budget. No native window or account.
#![cfg(all(windows, feature = "demo-memory"))]

use std::sync::Arc;
use std::time::Duration;

use eframe::egui_wgpu::Renderer;
use egui::load::{ImageLoadResult, ImageLoader, ImagePoll, SizeHint, TexturePoll};
use spotifast::images::{ArtLoader, COVER_TEXTURE};
use wgpu::{Backends, Device, Queue};

struct Thumbnail(Arc<egui::ColorImage>);

impl ImageLoader for Thumbnail {
    fn id(&self) -> &str {
        module_path!()
    }

    fn load(&self, _: &egui::Context, _: &str, _: SizeHint) -> ImageLoadResult {
        Ok(ImagePoll::Ready {
            image: self.0.clone(),
        })
    }

    fn forget(&self, _: &str) {}
    fn forget_all(&self) {}
    fn byte_size(&self) -> usize {
        32 * 32 * 4
    }
}

fn apply(ctx: &egui::Context, renderer: &mut Renderer, device: &Device, queue: &Queue) -> usize {
    let mut changes = ctx.tex_manager().write().take_delta();
    for (id, updates) in changes.set.drain() {
        for update in updates {
            renderer.update_texture(device, queue, id, &update);
        }
    }
    let freed = changes.free.len();
    for id in changes.free.drain() {
        renderer.free_texture(&id);
    }
    queue.submit([]);
    device
        .poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: Some(Duration::from_secs(30)),
        })
        .unwrap();
    freed
}

#[tokio::test]
#[ignore = "requires a hardware Direct3D 12 adapter and wgpu allocation reports"]
async fn small_covers_release_gpu_allocations_when_evicted() {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = Backends::DX12;
    desc.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
    let instance = wgpu::Instance::new(desc);
    let adapter = instance
        .enumerate_adapters(Backends::DX12)
        .await
        .into_iter()
        .find(|a| a.get_info().device_type != wgpu::DeviceType::Cpu)
        .expect("no hardware Direct3D 12 adapter");
    let (device, queue) = adapter
        .request_device(&wgpu::DeviceDescriptor {
            required_limits: wgpu::Limits {
                max_non_sampler_bindings: 32_768,
                ..Default::default()
            },
            ..Default::default()
        })
        .await
        .unwrap();
    let mut renderer = Renderer::new(&device, wgpu::TextureFormat::Bgra8Unorm, Default::default());
    let ctx = egui::Context::default();
    ctx.add_image_loader(Arc::new(Thumbnail(Arc::new(egui::ColorImage::filled(
        [32, 32],
        egui::Color32::WHITE,
    )))));
    let art = ArtLoader::new(
        spotifast::http::Http::unavailable("offline".into()),
        tokio::runtime::Handle::current(),
        std::env::temp_dir(),
    );
    art.set_dx12_textures(true);
    let allocated = || {
        device
            .generate_allocator_report()
            .expect("allocator report")
            .total_allocated_bytes
    };
    // This test never draws text. Skip egui's zero-sized atlas placeholder,
    // normally replaced by the font image on the first UI pass.
    ctx.tex_manager().write().take_delta().clear();
    // Let the renderer finish its own uploads before sampling the baseline.
    apply(&ctx, &mut renderer, &device, &queue);
    let base = allocated();
    for i in 0..640 {
        let uri = format!("bytes://thumb/{i}");
        let result = ctx
            .try_load_texture(&uri, COVER_TEXTURE, SizeHint::default())
            .unwrap();
        assert!(matches!(result, TexturePoll::Ready { .. }));
        assert!(art.note_texture(&uri, &uri, 32, 32));
    }
    apply(&ctx, &mut renderer, &device, &queue);
    let full = allocated();
    art.evict(&ctx);
    let freed = apply(&ctx, &mut renderer, &device, &queue);
    let trimmed = allocated();
    ctx.forget_all_images();
    let remaining = apply(&ctx, &mut renderer, &device, &queue);
    let end = allocated();
    eprintln!("GPU bytes: base={base} full={full} trimmed={trimmed} end={end}");
    assert_eq!((freed, remaining), (480, 160));
    assert!(full > trimmed && trimmed > end);
    assert!(
        trimmed - end <= 20 * 1024 * 1024,
        "retained covers exceed 20 MiB"
    );
}
