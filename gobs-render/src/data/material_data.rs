use gobs_graphics::{AlignMode, Attribute, MaterialDataProp};
use gobs_render_hal::{UniformData, UniformLayout};

#[derive(Clone, Debug, PartialEq)]
pub struct MaterialDataLayout {
    layout: Vec<MaterialDataProp>,
    uniform_layout: UniformLayout,
    pub material_indexing: bool,
}

impl MaterialDataLayout {
    pub fn new(material_indexing: bool) -> Self {
        let mode = if material_indexing {
            AlignMode::Std430
        } else {
            AlignMode::Std140
        };

        Self {
            layout: Vec::new(),
            uniform_layout: UniformLayout::new(mode),
            material_indexing,
        }
    }
}

impl UniformData<MaterialDataProp> for MaterialDataLayout {
    fn prop(mut self, prop: MaterialDataProp) -> Self {
        self.layout.push(prop);

        self.uniform_layout = match prop {
            MaterialDataProp::DiffuseColor => {
                self.uniform_layout.prop("diffuse color", Attribute::Vec4F)
            }
            MaterialDataProp::EmissionColor => {
                self.uniform_layout.prop("emission color", Attribute::Vec4F)
            }
            MaterialDataProp::SpecularColor => {
                self.uniform_layout.prop("specular color", Attribute::Vec4F)
            }
            MaterialDataProp::SpecularPower => {
                self.uniform_layout.prop("specular power", Attribute::F32)
            }
            MaterialDataProp::DiffuseIndex => {
                self.uniform_layout.prop("diffuse index", Attribute::U32)
            }
            MaterialDataProp::NormalIndex => {
                self.uniform_layout.prop("normal index", Attribute::U32)
            }
            MaterialDataProp::EmissionIndex => {
                self.uniform_layout.prop("emission index", Attribute::U32)
            }
            MaterialDataProp::SpecularIndex => {
                self.uniform_layout.prop("specular index", Attribute::U32)
            }
        };

        self
    }

    fn layout(&self) -> &[MaterialDataProp] {
        &self.layout
    }

    fn uniform_layout(&self) -> &UniformLayout {
        &self.uniform_layout
    }
}
