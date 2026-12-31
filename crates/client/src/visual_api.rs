#[repr(C)]
#[derive(Clone, Copy)]
pub struct Pair(pub f32, pub f32);

impl From<(f32, f32)> for Pair {
    fn from((x, y): (f32, f32)) -> Self {
        Self(x, y)
    }
}

macro_rules! visual_api {
    ($($name:ident($($arg:ident: $ty:ty),*) -> $output:ty;)*) => {
        #[repr(C)]
        #[derive(Clone, Copy)]
        pub struct Visuals {
            $(pub $name: extern "C" fn($($ty),*) -> $output,)*
        }

        impl Visuals {
            pub const BUILTIN: Self = Self {
                $($name: {
                    extern "C" fn run($($arg: $ty),*) -> $output {
                        invoke!( $name($($arg),*) ).into()
                    }
                    run
                },)*
            };
        }
    };
}

visual_api! {
    menu_tint(open: f32) -> u32;
    menu_response(seconds: f32, response_ms: f32) -> f32;
    menu_offset(x: f32, y: f32) -> Pair;
    logo_offset(x: f32, y: f32) -> Pair;
    silk(x: f32, y: f32, t: f32) -> Pair;
    row_inset(slanted: bool, difficulty: bool, selected: f32, from_middle: f32) -> f32;
    play_response(step_ms: f32) -> f32;
    play_depth(depth: f32) -> f32;
}
