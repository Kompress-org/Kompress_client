// src/focus_manager/button_macro.rs

/// Every page that has buttons has to only specify name properly and this gets automatically
/// generated for the focus manager to know what button is focused and which to trigger
#[macro_export]
macro_rules! define_buttons {
    ($name:ident { $($variant:ident),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq)]
        #[repr(usize)]
        pub enum $name {
            $($variant,)*
        }

        impl $name {
            pub const COUNT: usize = {
                let mut count = 0usize;
                $(let _ = stringify!($variant); count += 1;)*
                count
            };

            pub fn from_index(i: usize) -> Option<Self> {
                if i < Self::COUNT {
                    // Safe because repr(usize) and contiguous from 0
                    Some(unsafe { std::mem::transmute::<usize, Self>(i) })
                } else {
                    None
                }
            }

            pub fn index(self) -> usize {
                self as usize
            }
        }
    };
}
