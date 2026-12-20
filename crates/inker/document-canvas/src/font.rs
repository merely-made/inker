pub trait FontResolver: Send + Sync {
    fn register_with_parley(&self, _font_cx: &mut parley::FontContext) {}
}

#[derive(Clone, Copy, Debug, Default)]
pub struct NoFontResolver;

impl FontResolver for NoFontResolver {}
