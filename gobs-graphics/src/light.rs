use uuid::Uuid;

use gobs_core::Color;

pub(crate) type LightId = Uuid;

#[derive(Clone, Debug)]
pub struct Light {
    pub id: LightId,
    pub colour: Color,
}

impl Light {
    pub fn new(colour: Color) -> Self {
        Light {
            id: LightId::new_v4(),
            colour,
        }
    }
}

impl Default for Light {
    fn default() -> Self {
        Self {
            id: LightId::new_v4(),
            colour: Color::WHITE,
        }
    }
}
