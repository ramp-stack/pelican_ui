pub use prism::*;
pub use ptsd::{colors, utils, navigation};
pub use ptsd::{Validate, Validator, Watched};
pub use image;
pub mod task;
pub use task::Task;
pub mod components;
pub mod interface;
pub mod theme;
use theme::Theme;

extern crate self as pelican_ui;

macro_rules! closure_trait {
    ($name:ident, $($signature:tt)+) => {
        pub trait $name: $($signature)+ + 'static {
            fn clone_box(&self) -> Box<dyn $name>;
        }

        impl<F: $($signature)+ + Clone + 'static> $name for F {
            fn clone_box(&self) -> Box<dyn $name> { Box::new(self.clone()) }
        }

        impl Clone for Box<dyn $name> {
            fn clone(&self) -> Self { self.as_ref().clone_box() }
        }

        impl PartialEq for dyn $name { fn eq(&self, _: &Self) -> bool { true } }

        impl std::fmt::Debug for dyn $name {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                write!(f, "{}", stringify!($name))
            }
        }
    };
}

use closure_trait;

closure_trait!(Callback, FnMut(&mut Context, &Theme));
