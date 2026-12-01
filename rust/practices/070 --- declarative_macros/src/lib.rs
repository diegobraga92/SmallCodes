//! macro_rules! repetition, hygiene and a tiny generated API.

#[macro_export]
macro_rules! hashmap {
    () => { std::collections::HashMap::new() };
    ($($key:expr => $value:expr),+ $(,)?) => {{
        let mut map = std::collections::HashMap::new();
        $(map.insert($key, $value);)+
        map
    }};
}

#[macro_export]
macro_rules! sum_values {
    () => { 0 };
    ($($value:expr),+ $(,)?) => { 0 $(+ $value)+ };
}

#[macro_export]
macro_rules! impl_len {
    ($type:ty, $field:ident) => {
        impl $type {
            pub fn generated_len(&self) -> usize {
                self.$field.len()
            }
        }
    };
}

#[cfg(test)]
mod tests {
    struct Bucket {
        items: Vec<i32>,
    }

    impl_len!(Bucket, items);

    #[test]
    fn hashmap_repetition() {
        let map = hashmap! {"a" => 1, "b" => 2,};
        assert_eq!(map["a"], 1);
        assert_eq!(map.len(), 2);
    }

    #[test]
    fn sum_handles_empty_and_many() {
        assert_eq!(sum_values!(), 0);
        assert_eq!(sum_values!(1, 2, 3), 6);
    }

    #[test]
    fn generated_method_uses_hygiene() {
        let bucket = Bucket { items: vec![1, 2, 3] };
        assert_eq!(bucket.generated_len(), 3);
    }
}
