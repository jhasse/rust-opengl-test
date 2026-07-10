use crate::shader_programs::ShaderPrograms;

pub trait GameObject {
    #[allow(dead_code)]
    fn step(&mut self);
    fn draw(&self, _: &mut ShaderPrograms);
}
