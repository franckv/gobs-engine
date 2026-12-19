use egui::{
    ClippedPrimitive, Event, Modifiers, MouseWheelSource, MouseWheelUnit, PointerButton, RawInput,
    Rect, TexturesDelta, TouchPhase,
};

use gobs_core::{ImageExtent2D, Input, Key, MouseButton};

const PIXEL_PER_POINT: f32 = 1.;

pub struct UIFrame {
    pub(crate) primitives: Vec<ClippedPrimitive>,
    pub(crate) textures_delta: TexturesDelta,
}

pub struct UIContext {
    ectx: egui::Context,
    pub(crate) width: f32,
    pub(crate) height: f32,
    input: Vec<Input>,
    mouse_position: (f32, f32),
    frame: Option<UIFrame>,
}

impl UIContext {
    pub fn new(extent: ImageExtent2D) -> Self {
        let ectx = egui::Context::default();
        ectx.set_pixels_per_point(PIXEL_PER_POINT);

        let (width, height): (f32, f32) = extent.into();

        Self {
            ectx,
            width,
            height,
            input: Vec::new(),
            mouse_position: (0., 0.),
            frame: None,
        }
    }

    pub fn take_frame(&mut self) -> Option<UIFrame> {
        self.frame.take()
    }

    pub fn resize(&mut self, width: u32, height: u32) {
        self.width = width as f32;
        self.height = height as f32;
    }

    fn get_key(key: Key) -> egui::Key {
        match key {
            Key::N0 => egui::Key::Num0,
            Key::N1 => egui::Key::Num1,
            Key::N2 => egui::Key::Num2,
            Key::N3 => egui::Key::Num3,
            Key::N4 => egui::Key::Num4,
            Key::N5 => egui::Key::Num5,
            Key::N6 => egui::Key::Num6,
            Key::N7 => egui::Key::Num7,
            Key::N8 => egui::Key::Num8,
            Key::N9 => egui::Key::Num9,
            Key::Minus => egui::Key::Minus,
            Key::Plus => egui::Key::Plus,
            Key::Equals => egui::Key::Equals,
            Key::A => egui::Key::A,
            Key::B => egui::Key::B,
            Key::C => egui::Key::C,
            Key::D => egui::Key::D,
            Key::E => egui::Key::E,
            Key::F => egui::Key::F,
            Key::G => egui::Key::G,
            Key::H => egui::Key::H,
            Key::I => egui::Key::I,
            Key::J => egui::Key::J,
            Key::K => egui::Key::K,
            Key::L => egui::Key::L,
            Key::M => egui::Key::M,
            Key::N => egui::Key::N,
            Key::O => egui::Key::O,
            Key::P => egui::Key::P,
            Key::Q => egui::Key::Q,
            Key::R => egui::Key::R,
            Key::S => egui::Key::S,
            Key::T => egui::Key::T,
            Key::U => egui::Key::U,
            Key::V => egui::Key::V,
            Key::W => egui::Key::W,
            Key::X => egui::Key::X,
            Key::Y => egui::Key::Y,
            Key::Z => egui::Key::Z,
            Key::Backspace => egui::Key::Backspace,
            Key::Return => egui::Key::Enter,
            Key::Space => egui::Key::Space,
            Key::Tab => egui::Key::Tab,
            Key::Left => egui::Key::ArrowLeft,
            Key::Right => egui::Key::ArrowRight,
            Key::Up => egui::Key::ArrowUp,
            Key::Down => egui::Key::ArrowDown,
            Key::PageUp => egui::Key::PageUp,
            Key::PageDown => egui::Key::PageDown,
            Key::LShift => egui::Key::ShiftLeft,
            _ => egui::Key::Escape,
        }
    }

    fn process_input(input: &mut RawInput, e: Input, mouse_position: &mut (f32, f32)) {
        match e {
            Input::KeyPressed(key) => {
                input.events.push(Event::Key {
                    key: Self::get_key(key),
                    pressed: true,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    physical_key: None,
                });
            }
            Input::KeyReleased(key) => {
                input.events.push(Event::Key {
                    key: Self::get_key(key),
                    pressed: false,
                    repeat: false,
                    modifiers: Modifiers::NONE,
                    physical_key: None,
                });
            }
            Input::Char(c) => {
                input.events.push(Event::Text(c.to_string()));
            }
            Input::MousePressed(button) => match button {
                MouseButton::Left => {
                    input.events.push(Event::PointerButton {
                        pos: (*mouse_position).into(),
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Right => {
                    input.events.push(Event::PointerButton {
                        pos: (*mouse_position).into(),
                        button: PointerButton::Secondary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Middle => {
                    input.events.push(Event::PointerButton {
                        pos: (*mouse_position).into(),
                        button: PointerButton::Middle,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    });
                }
                _ => {}
            },
            Input::MouseReleased(button) => match button {
                MouseButton::Left => {
                    input.events.push(Event::PointerButton {
                        pos: (*mouse_position).into(),
                        button: PointerButton::Primary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Right => {
                    input.events.push(Event::PointerButton {
                        pos: (*mouse_position).into(),
                        button: PointerButton::Secondary,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                MouseButton::Middle => {
                    input.events.push(Event::PointerButton {
                        pos: (*mouse_position).into(),
                        button: PointerButton::Middle,
                        pressed: false,
                        modifiers: Modifiers::NONE,
                    });
                }
                _ => {}
            },
            Input::MouseWheel(delta) => input.events.push(Event::MouseWheel {
                unit: MouseWheelUnit::Point,
                delta: (0., delta).into(),
                phase: TouchPhase::Move,
                modifiers: Modifiers::NONE,
                source: MouseWheelSource::Unknown,
            }),
            Input::CursorMoved(x, y) => {
                *mouse_position = (x as f32, y as f32);
                input
                    .events
                    .push(Event::PointerMoved((*mouse_position).into()));
            }
            _ => (),
        }
    }

    #[tracing::instrument(target = "profile", skip_all, level = "trace")]
    pub fn update<F>(&mut self, delta: f32, callback: F)
    where
        F: FnMut(&mut egui::Ui),
    {
        let mut input = RawInput {
            screen_rect: Some(Rect::from_min_size(
                Default::default(),
                [self.width, self.height].into(),
            )),
            predicted_dt: delta,
            ..Default::default()
        };

        self.input.drain(..).for_each(|e| {
            Self::process_input(&mut input, e, &mut self.mouse_position);
        });

        let output = self.ectx.run_ui(input, callback);

        let primitives = self.ectx.tessellate(output.shapes, PIXEL_PER_POINT);

        if let Some(ref mut frame) = self.frame {
            frame.textures_delta.append(output.textures_delta);
            frame.primitives = primitives;
        } else {
            self.frame = Some(UIFrame {
                primitives,
                textures_delta: output.textures_delta,
            });
        }
    }

    pub fn input(&mut self, input: Input) {
        self.input.push(input);
    }
}

impl Drop for UIContext {
    fn drop(&mut self) {
        // TexturesDelta panic on drop if not empty
        if let Some(ref mut frame) = self.frame {
            frame.textures_delta.clear();
        }
    }
}
