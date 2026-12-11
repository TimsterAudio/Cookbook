//! Pictures on screen: each kept JPEG is decoded once into a texture and
//! kept while the cookbook is open.

use std::collections::HashMap;

use cookbook_core::model::Id;
use cookbook_core::Book;
use eframe::egui::{self, vec2, Rect, Response, TextureHandle, Ui, Vec2};

use crate::theme::RADIUS;

#[derive(Default)]
pub struct Pictures {
    textures: HashMap<(Id, bool), Option<TextureHandle>>,
}

impl Pictures {
    /// The picture `id`, small (`thumb`) or full size.
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        book: &Book,
        id: Id,
        thumb: bool,
    ) -> Option<TextureHandle> {
        self.textures
            .entry((id, thumb))
            .or_insert_with(|| {
                let bytes = book.picture_bytes(id, thumb).ok().flatten()?;
                texture(ctx, &format!("pic-{id}-{thumb}"), &bytes)
            })
            .clone()
    }

    pub fn clear(&mut self) {
        self.textures.clear();
    }
}

/// A texture from JPEG (or other picture) bytes.
pub fn texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let (w, h, rgba) = cookbook_core::picture::pixels(bytes).ok()?;
    let img = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
    Some(ctx.load_texture(name, img, egui::TextureOptions::LINEAR))
}

/// Show a picture filling `size`, cropped to fit (`cover`) or whole.
pub fn show(ui: &mut Ui, tex: &TextureHandle, size: Vec2, cover: bool) -> Response {
    let [tw, th] = tex.size();
    let (tw, th) = (tw as f32, th as f32);
    if cover {
        let want = size.x / size.y;
        let have = tw / th;
        let uv = if have > want {
            let f = want / have;
            Rect::from_min_max(
                egui::pos2((1.0 - f) / 2.0, 0.0),
                egui::pos2((1.0 + f) / 2.0, 1.0),
            )
        } else {
            let f = have / want;
            Rect::from_min_max(
                egui::pos2(0.0, (1.0 - f) / 2.0),
                egui::pos2(1.0, (1.0 + f) / 2.0),
            )
        };
        ui.add(
            egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), size))
                .uv(uv)
                .corner_radius(RADIUS)
                .fit_to_exact_size(size),
        )
    } else {
        let scale = (size.x / tw).min(size.y / th);
        let s = vec2(tw * scale, th * scale);
        ui.add(
            egui::Image::from_texture(egui::load::SizedTexture::new(tex.id(), s))
                .corner_radius(RADIUS)
                .fit_to_exact_size(s),
        )
    }
}
