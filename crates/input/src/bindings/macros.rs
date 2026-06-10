macro_rules! forward_option_setters {
    ($field:ident; $($setters:tt)*) => {
        forward_option_setters!(@setters $field; $($setters)*);
    };
    (@setters $field:ident;) => {};
    (@setters $field:ident; $(#[$meta:meta])* $method:ident($arg:ident: $arg_ty:ty); $($rest:tt)*) => {
        $(#[$meta])*
        pub fn $method(
            mut self,
            $arg: $arg_ty,
        ) -> Self {
            self.$field = self.$field.$method($arg);
            self
        }

        forward_option_setters!(@setters $field; $($rest)*);
    };
    (@setters $field:ident; $(#[$meta:meta])* $method:ident() => $option_method:ident($($option_arg:expr),* $(,)?); $($rest:tt)*) => {
        $(#[$meta])*
        pub fn $method(mut self) -> Self {
            self.$field = self.$field.$option_method($($option_arg),*);
            self
        }

        forward_option_setters!(@setters $field; $($rest)*);
    };
}

macro_rules! promote_to_binding {
    ($binding:ty; $($methods:tt)*) => {
        promote_to_binding!(@methods $binding; $($methods)*);
    };
    (@methods $binding:ty;) => {};
    (@methods $binding:ty; $(#[$meta:meta])* $method:ident($arg:ident: $arg_ty:ty); $($rest:tt)*) => {
        $(#[$meta])*
        pub fn $method(
            self,
            $arg: $arg_ty,
        ) -> $binding {
            <$binding>::from(self).$method($arg)
        }

        promote_to_binding!(@methods $binding; $($rest)*);
    };
}

macro_rules! impl_from_widening_chain {
    ($source:ty => $target:ty |$value:ident| $body:block $(=> $rest:ty |$rest_value:ident| $rest_body:block)* $(;)?) => {
        impl_from_widening_chain!(@edge [] $source => $target |$value| $body $(=> $rest |$rest_value| $rest_body)*);
    };
    (@edge [$($upstream:ty),*] $source:ty => $target:ty |$value:ident| $body:block) => {
        impl From<$source> for $target {
            fn from($value: $source) -> Self $body
        }

        $(
            impl From<$upstream> for $target {
                fn from(value: $upstream) -> Self {
                    Self::from(<$source as From<$upstream>>::from(value))
                }
            }
        )*
    };
    (@edge [$($upstream:ty),*] $source:ty => $target:ty |$value:ident| $body:block => $next:ty |$next_value:ident| $next_body:block $(=> $rest:ty |$rest_value:ident| $rest_body:block)*) => {
        impl_from_widening_chain!(@edge [$($upstream),*] $source => $target |$value| $body);
        impl_from_widening_chain!(@edge [$($upstream,)* $source] $target => $next |$next_value| $next_body $(=> $rest |$rest_value| $rest_body)*);
    };
}

macro_rules! impl_from_widening_via {
    ($source:ty => $via:ty => [$($target:ty),+ $(,)?] $(;)?) => {
        $(
            impl From<$source> for $target {
                fn from(value: $source) -> Self {
                    Self::from(<$via as From<$source>>::from(value))
                }
            }
        )+
    };
}
