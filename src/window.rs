use crate::engine::game_object::GameObject;
use crate::font::face::Face;
use crate::menu::Menu;
use crate::paths::Paths;
use crate::rectangle::Rectangle;
use crate::shader::Shader;
use crate::shader_programs::ShaderPrograms;
use freetype;
use gl;
use gl::types::{GLfloat, GLint, GLsizeiptr, GLuint, GLvoid};
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributesBuilder, PossiblyCurrentContext, Version};
use glutin::display::GetGlDisplay;
use glutin::prelude::*;
use glutin::surface::{Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::DisplayBuilder;
use nalgebra;
use std;
use std::ffi::CString;
use std::num::NonZeroU32;
use winit::dpi::LogicalSize;
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::HasWindowHandle;

pub struct Window {
    window: winit::window::Window,
    surface: Surface<WindowSurface>,
    context: PossiblyCurrentContext,
    shader_programs: ShaderPrograms,
    buffer: GLuint,
    fbo: GLuint,
    vao: GLuint,
    texture: GLuint,
    shader_program: GLuint,
    width: u32,
    height: u32,
    work: Box<dyn GameObject>,
}

impl Window {
    pub fn new(paths: &Paths, event_loop: &ActiveEventLoop) -> Window {
        let width = 1280u32;
        let height = 720u32;
        let window_attributes = winit::window::Window::default_attributes()
            .with_inner_size(LogicalSize::new(width as f64, height as f64))
            .with_title("rust-opengl-test");

        let (window, gl_config) = DisplayBuilder::new()
            .with_window_attributes(Some(window_attributes))
            .build(event_loop, ConfigTemplateBuilder::new(), |mut configs| {
                configs.next().unwrap()
            })
            .unwrap();
        let window = window.unwrap();
        let raw_window_handle = window.window_handle().unwrap().as_raw();
        let gl_display = gl_config.display();

        let context_attributes = ContextAttributesBuilder::new()
            .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
            .build(Some(raw_window_handle));
        let not_current_context = unsafe {
            gl_display
                .create_context(&gl_config, &context_attributes)
                .unwrap()
        };

        let size = window.inner_size();
        let surface_attributes = SurfaceAttributesBuilder::<WindowSurface>::new()
            .with_srgb(Some(true))
            .build(
                raw_window_handle,
                NonZeroU32::new(size.width.max(1)).unwrap(),
                NonZeroU32::new(size.height.max(1)).unwrap(),
            );
        let surface = unsafe {
            gl_display
                .create_window_surface(&gl_config, &surface_attributes)
                .unwrap()
        };
        let context = not_current_context.make_current(&surface).unwrap();
        let _ =
            surface.set_swap_interval(&context, SwapInterval::Wait(NonZeroU32::new(1).unwrap()));

        gl::load_with(|s| {
            gl_display.get_proc_address(&CString::new(s).unwrap()) as *const std::os::raw::c_void
        });

        let shader_programs = ShaderPrograms::new(&paths);

        let mut vao: GLuint = 0;
        let mut buffer: GLuint = 0;
        let mut fbo: GLuint = 0;
        let vertex_shader = Shader::new(&paths, "data/glsl/window.vert", gl::VERTEX_SHADER);
        let fragment_shader = Shader::new(&paths, "data/glsl/texture.frag", gl::FRAGMENT_SHADER);
        let shader_program;
        unsafe {
            shader_program = gl::CreateProgram();
            assert!(shader_program != 0);
            gl::AttachShader(shader_program, vertex_shader.id);
            gl::AttachShader(shader_program, fragment_shader.id);
            gl::LinkProgram(shader_program);
        }

        let freetype = freetype::Library::init().unwrap();
        let mut face = Face::new(&freetype, &paths, "Lato-Lig.otf", 48);
        let work = Box::new(Menu::new(&shader_programs, &mut face));

        let mut this = Window {
            window: window,
            surface: surface,
            context: context,
            shader_programs: shader_programs,
            buffer: buffer,
            fbo: fbo,
            vao: vao,
            texture: 0,
            shader_program: shader_program,
            width: width,
            height: height,
            work: work,
        };

        this.resize();

        unsafe {
            gl::GenVertexArrays(1, &mut vao);
            gl::BindVertexArray(vao);

            // renderbuffer
            gl::GenRenderbuffers(1, &mut buffer);
            gl::BindRenderbuffer(gl::RENDERBUFFER, buffer);
            gl::RenderbufferStorage(gl::RENDERBUFFER, gl::RGBA8, width as GLint, height as GLint);

            // framebuffer
            gl::GenFramebuffers(1, &mut fbo);
            gl::BindFramebuffer(gl::FRAMEBUFFER, fbo);
            gl::FramebufferRenderbuffer(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::RENDERBUFFER,
                buffer,
            );

            let vertexes: [GLfloat; 16] = [
                0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 1.0, 0.0, // texture coordinates
                -1.0, -1.0, -1.0, 1.0, 1.0, 1.0, 1.0, -1.0,
            ];

            let mut vbo: GLuint = 0;
            gl::GenBuffers(1, &mut vbo);
            assert!(vbo != 0);
            gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
            gl::BufferData(
                gl::ARRAY_BUFFER,
                (vertexes.len() * std::mem::size_of::<GLfloat>()) as GLsizeiptr,
                std::mem::transmute(&vertexes[0]),
                gl::STATIC_DRAW,
            );

            assert!(gl::CheckFramebufferStatus(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE);

            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
            gl::BindRenderbuffer(gl::RENDERBUFFER, 0);

            gl::BindVertexArray(vao);
            gl::UseProgram(shader_program);

            let pos_attrib =
                gl::GetAttribLocation(shader_program, CString::new("position").unwrap().as_ptr());
            assert!(pos_attrib >= 0);
            gl::VertexAttribPointer(
                pos_attrib as GLuint,
                2,
                gl::FLOAT,
                gl::FALSE,
                0,
                (8 * std::mem::size_of::<GLfloat>()) as *const GLvoid,
            );
            gl::EnableVertexAttribArray(pos_attrib as GLuint);

            let tex_attrib =
                gl::GetAttribLocation(shader_program, CString::new("texcoord").unwrap().as_ptr());
            assert!(tex_attrib >= 0);
            gl::VertexAttribPointer(
                tex_attrib as GLuint,
                2,
                gl::FLOAT,
                gl::FALSE,
                0,
                std::ptr::null(),
            );
            gl::EnableVertexAttribArray(tex_attrib as GLuint);

            gl::BindVertexArray(0);

            gl::Enable(gl::BLEND);
            gl::BlendFunc(gl::SRC_ALPHA, gl::ONE_MINUS_SRC_ALPHA);
        }

        this.buffer = buffer;
        this.fbo = fbo;
        this.vao = vao;

        this
    }

    fn resize(&mut self) {
        unsafe {
            if self.texture != 0 {
                gl::DeleteTextures(1, &mut self.texture)
            }

            gl::GenTextures(1, &mut self.texture);
            gl::BindTexture(gl::TEXTURE_2D, self.texture);
            gl::TexImage2D(
                gl::TEXTURE_2D,
                0,
                gl::RGB as i32,
                self.width as i32,
                self.height as i32,
                0,
                gl::RGB,
                gl::UNSIGNED_BYTE,
                std::ptr::null(),
            );
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MAG_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_MIN_FILTER, gl::NEAREST as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_S, gl::CLAMP_TO_EDGE as i32);
            gl::TexParameteri(gl::TEXTURE_2D, gl::TEXTURE_WRAP_T, gl::CLAMP_TO_EDGE as i32);

            gl::BindFramebuffer(gl::FRAMEBUFFER, self.fbo);
            gl::FramebufferTexture2D(
                gl::FRAMEBUFFER,
                gl::COLOR_ATTACHMENT0,
                gl::TEXTURE_2D,
                self.texture,
                0,
            );

            assert!(gl::CheckFramebufferStatus(gl::FRAMEBUFFER) == gl::FRAMEBUFFER_COMPLETE);

            gl::Viewport(0, 0, self.width as i32, self.height as i32);
            let mut projection: nalgebra::Matrix4<f32> = nalgebra::Matrix4::<f32>::identity();
            projection[(0, 0)] = self.height as f32 / self.width as f32;
            self.shader_programs.set_projection_matrix(&projection);
        }
    }

    pub fn handle_resize(&mut self, size: winit::dpi::PhysicalSize<u32>) {
        if size.width == 0 || size.height == 0 {
            return;
        }
        self.width = size.width;
        self.height = size.height;
        self.surface.resize(
            &self.context,
            NonZeroU32::new(size.width).unwrap(),
            NonZeroU32::new(size.height).unwrap(),
        );
        self.resize();
    }

    pub fn request_redraw(&self) {
        self.window.request_redraw();
    }

    pub fn render_frame(
        &mut self,
        last_time: &mut std::time::Instant,
        frames: &mut f64,
        counter: &mut f64,
    ) {
        use std::time::Instant;

        let triangle = create_triangle(&self.shader_programs);
        let rect = Rectangle::new(&self.shader_programs);

        let now = Instant::now();
        let elapsed = now.duration_since(*last_time).as_secs_f64();
        *last_time = now;

        *counter += elapsed;
        *frames += 1.0;
        if *counter >= 1.0 {
            *frames *= *counter;
            *counter -= 1.0;
            self.window
                .set_title(&format!("clew - FPS: {}", *frames as usize));
            *frames = 0.0;
        }

        unsafe {
            gl::BindRenderbuffer(gl::RENDERBUFFER, self.buffer);
            gl::BindFramebuffer(gl::FRAMEBUFFER, self.fbo);
            gl::ClearColor(0.5, 0.5, 0.5, 1.0);
            gl::Clear(gl::COLOR_BUFFER_BIT);

            gl::BindBuffer(gl::ARRAY_BUFFER, 123);
            gl::BindVertexArray(triangle.vao);
        }

        self.shader_programs.modelview.reset();
        self.shader_programs.simple.use_program();

        unsafe {
            gl::ClearColor(0.5, 0.5, 0.5, 1.0);
        }
        self.shader_programs
            .set_uniform(&self.shader_programs.modelview);
        unsafe {
            gl::DrawArrays(gl::TRIANGLES, 0, 3);
        }

        self.shader_programs.texture.use_program();
        self.shader_programs.modelview.translate(-0.5, 0.0);
        rect.draw(&mut self.shader_programs);
        self.work.draw(&mut self.shader_programs);

        unsafe {
            gl::BindRenderbuffer(gl::RENDERBUFFER, 0);
            gl::BindFramebuffer(gl::FRAMEBUFFER, 0);
            gl::UseProgram(self.shader_program);
            gl::BindVertexArray(self.vao);
            gl::ActiveTexture(gl::TEXTURE0);
            gl::BindTexture(gl::TEXTURE_2D, self.texture);
            gl::DrawArrays(gl::TRIANGLE_FAN, 0, 4);
        }

        let _ = self.surface.swap_buffers(&self.context);
    }
}

struct Triangle {
    vao: GLuint,
}

fn create_triangle(shader_programs: &ShaderPrograms) -> Triangle {
    static VERTICES: [GLfloat; 6] = [0.0, 0.2, 0.5, -0.5, -0.5, -0.5];

    unsafe {
        let mut vao: GLuint = 0;
        gl::GenVertexArrays(1, &mut vao);
        gl::BindVertexArray(vao);

        let mut vbo: GLuint = 0;
        gl::GenBuffers(1, &mut vbo);
        gl::BindBuffer(gl::ARRAY_BUFFER, vbo);
        gl::BufferData(
            gl::ARRAY_BUFFER,
            (VERTICES.len() * std::mem::size_of::<GLfloat>()) as GLsizeiptr,
            std::mem::transmute(&VERTICES[0]),
            gl::STATIC_DRAW,
        );

        shader_programs.simple.use_program();

        let pos_attrib = shader_programs.simple.get_attrib_location("position");
        gl::VertexAttribPointer(pos_attrib, 2, gl::FLOAT, gl::FALSE, 0, std::ptr::null());
        gl::EnableVertexAttribArray(pos_attrib);

        let uni_color = shader_programs.simple.get_uniform_location("triangleColor");
        gl::Uniform3f(uni_color, 1.0, 1.0, 0.0);

        Triangle { vao: vao }
    }
}
