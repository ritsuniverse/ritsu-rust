/// Backend-independent 2D scene graph. Coordinates and sizes are logical pixels.
use std::collections::HashMap;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
}

impl Rect {
    pub const fn new(x: f32, y: f32, width: f32, height: f32) -> Self {
        Self {
            x,
            y,
            width,
            height,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Color(pub u8, pub u8, pub u8, pub u8);

impl Color {
    pub const WHITE: Self = Self(255, 255, 255, 255);
    pub fn with_opacity(self, opacity: f32) -> Self {
        Self(
            self.0,
            self.1,
            self.2,
            (self.3 as f32 * opacity.clamp(0.0, 1.0)).round() as u8,
        )
    }
}

/// Normalised point inside a rectangle, for either parent anchoring or local origin.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Anchor(pub f32, pub f32);

impl Anchor {
    pub const TOP_LEFT: Self = Self(0.0, 0.0);
    pub const CENTER_LEFT: Self = Self(0.0, 0.5);
    pub const CENTER: Self = Self(0.5, 0.5);
    pub const CENTER_RIGHT: Self = Self(1.0, 0.5);
    pub const BOTTOM_RIGHT: Self = Self(1.0, 1.0);

    pub fn point(self, rect: Rect) -> (f32, f32) {
        (rect.x + self.0 * rect.width, rect.y + self.1 * rect.height)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Layout {
    pub anchor: Anchor,
    pub origin: Anchor,
    pub offset: [f32; 2],
    pub size: [f32; 2],
    /// Relative dimensions are added to the absolute logical size.
    pub relative_size: [f32; 2],
}

impl Layout {
    pub const FILL: Self = Self {
        anchor: Anchor::TOP_LEFT,
        origin: Anchor::TOP_LEFT,
        offset: [0.0; 2],
        size: [0.0; 2],
        relative_size: [1.0; 2],
    };

    pub const fn fixed(width: f32, height: f32) -> Self {
        Self {
            size: [width, height],
            relative_size: [0.0; 2],
            ..Self::FILL
        }
    }

    pub fn resolve(self, parent: Rect) -> Rect {
        let (x, y) = self.anchor.point(parent);
        let width = (parent.width * self.relative_size[0] + self.size[0]).max(0.0);
        let height = (parent.height * self.relative_size[1] + self.size[1]).max(0.0);
        Rect::new(
            x + self.offset[0] - width * self.origin.0,
            y + self.offset[1] - height * self.origin.1,
            width,
            height,
        )
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Easing {
    #[default]
    Linear,
    OutExpo,
    SmoothStep,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Animation {
    pub start: f64,
    pub duration: f64,
    pub from: f32,
    pub to: f32,
    pub easing: Easing,
}

impl Animation {
    pub fn sample(self, time: f64) -> f32 {
        if time < self.start {
            return self.from;
        }
        if self.duration <= 0.0 || time >= self.start + self.duration {
            return self.to;
        }
        let t = ((time - self.start) / self.duration) as f32;
        let t = match self.easing {
            Easing::Linear => t,
            Easing::OutExpo => 1.0 - 2.0_f32.powf(-10.0 * t),
            Easing::SmoothStep => t * t * (3.0 - 2.0 * t),
        };
        self.from + (self.to - self.from) * t
    }

    pub fn active(self, time: f64) -> bool {
        time < self.start + self.duration.max(0.0)
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct RenderStats {
    pub draw_calls: usize,
    pub sprites: usize,
    pub texts: usize,
    pub missing_textures: usize,
    pub animating: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TextureId(pub u64);

/// Retains backend-specific resources while the scene uses opaque logical IDs.
pub struct TextureCache<T> {
    entries: HashMap<TextureId, T>,
}

impl<T> Default for TextureCache<T> {
    fn default() -> Self {
        Self {
            entries: HashMap::new(),
        }
    }
}

impl<T> TextureCache<T> {
    pub fn get(&self, id: TextureId) -> Option<&T> {
        self.entries.get(&id)
    }
    pub fn get_or_insert_with(&mut self, id: TextureId, load: impl FnOnce() -> T) -> &T {
        self.entries.entry(id).or_insert_with(load)
    }
    pub fn remove(&mut self, id: TextureId) -> Option<T> {
        self.entries.remove(&id)
    }
    pub fn len(&self) -> usize {
        self.entries.len()
    }
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

pub trait Renderer {
    fn sprite(&mut self, rect: Rect, sprite: &Sprite, opacity: f32);
    fn text(&mut self, rect: Rect, text: &SpriteText, opacity: f32);
    fn animation_active(&mut self);
    fn stats(&self) -> RenderStats;
}

/// A node renders into its parent's logical rectangle at the given scene time.
pub trait Drawable {
    fn render(&self, renderer: &mut dyn Renderer, parent: Rect, time: f64, opacity: f32);
}

pub struct Container {
    pub layout: Layout,
    pub opacity: f32,
    pub fade: Option<Animation>,
    pub move_x: Option<Animation>,
    pub move_y: Option<Animation>,
    pub children: Vec<Box<dyn Drawable>>,
}

impl Default for Container {
    fn default() -> Self {
        Self {
            layout: Layout::FILL,
            opacity: 1.0,
            fade: None,
            move_x: None,
            move_y: None,
            children: Vec::new(),
        }
    }
}

impl Container {
    pub fn add(&mut self, drawable: impl Drawable + 'static) {
        self.children.push(Box::new(drawable));
    }
}

impl Drawable for Container {
    fn render(&self, renderer: &mut dyn Renderer, parent: Rect, time: f64, opacity: f32) {
        let mut rect = self.layout.resolve(parent);
        let mut sample = |animation: Option<Animation>, fallback| {
            animation.map_or(fallback, |animation| {
                if animation.active(time) {
                    renderer.animation_active();
                }
                animation.sample(time)
            })
        };
        rect.x += sample(self.move_x, 0.0);
        rect.y += sample(self.move_y, 0.0);
        let opacity = opacity * self.opacity * sample(self.fade, 1.0).clamp(0.0, 1.0);
        if opacity <= 0.0 {
            return;
        }
        for child in &self.children {
            child.render(renderer, rect, time, opacity);
        }
    }
}

pub struct Sprite {
    pub layout: Layout,
    pub color: Color,
    pub texture: Option<TextureId>,
}

impl Drawable for Sprite {
    fn render(&self, renderer: &mut dyn Renderer, parent: Rect, _time: f64, opacity: f32) {
        renderer.sprite(self.layout.resolve(parent), self, opacity);
    }
}

pub struct SpriteText {
    pub layout: Layout,
    pub value: String,
    pub font_size: f32,
    pub color: Color,
    pub align: Anchor,
}

impl Drawable for SpriteText {
    fn render(&self, renderer: &mut dyn Renderer, parent: Rect, _time: f64, opacity: f32) {
        renderer.text(self.layout.resolve(parent), self, opacity);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn anchors_resolve_inside_offset_parent() {
        let layout = Layout {
            anchor: Anchor::CENTER,
            origin: Anchor::CENTER,
            ..Layout::fixed(20.0, 40.0)
        };
        assert_eq!(
            layout.resolve(Rect::new(10.0, 30.0, 100.0, 200.0)),
            Rect::new(50.0, 110.0, 20.0, 40.0)
        );
    }

    #[test]
    fn animation_is_deterministic_at_boundaries() {
        let animation = Animation {
            start: 5.0,
            duration: 2.0,
            from: 0.0,
            to: 10.0,
            easing: Easing::SmoothStep,
        };
        assert_eq!(animation.sample(1.0), 0.0);
        assert_eq!(animation.sample(6.0), 5.0);
        assert_eq!(animation.sample(7.0), 10.0);
        assert!(!animation.active(7.0));
    }

    #[test]
    fn cache_deduplicates_resources_and_can_invalidate() {
        let mut cache = TextureCache::default();
        assert_eq!(*cache.get_or_insert_with(TextureId(3), || 42), 42);
        assert_eq!(
            *cache.get_or_insert_with(TextureId(3), || panic!("duplicate load")),
            42
        );
        assert_eq!(cache.remove(TextureId(3)), Some(42));
        assert!(cache.is_empty());
    }
}
