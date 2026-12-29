use gobs_graphics::TextureDataProp;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextureDataLayout {
    pub(crate) layout: Vec<TextureDataProp>,
    pub texture_indexing: bool,
}

impl TextureDataLayout {
    pub fn new(texture_indexing: bool) -> Self {
        Self {
            layout: Vec::new(),
            texture_indexing,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.layout.is_empty()
    }

    pub fn layout(&self) -> &[TextureDataProp] {
        &self.layout
    }

    pub fn prop(mut self, prop: TextureDataProp) -> Self {
        self.layout.push(prop);

        self
    }
}
