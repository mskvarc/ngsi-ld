//! The iterators public collections return: each wraps the iterator of the storage the collection hides, so the
//! storage can change without changing the iterator's type.

/// Implements `Iterator` of `$item`, `DoubleEndedIterator`, `ExactSizeIterator` and `FusedIterator` for the iterator
/// newtype `$iterator`, by delegation to its field `0`, which implements them all.
///
/// `delegated_iterator!(['a, D: Direction] AttributesIter<'a, D> => (&'a AttributeName, &'a Instances<D::Slot>))`
/// expands to the four `impl` blocks, each with the generic parameters in brackets.
macro_rules! delegated_iterator {
    ([$($generics:tt)*] $iterator:ty => $item:ty) => {
        impl<$($generics)*> Iterator for $iterator {
            type Item = $item;

            fn next(&mut self) -> Option<$item> {
                self.0.next()
            }

            fn size_hint(&self) -> (usize, Option<usize>) {
                self.0.size_hint()
            }
        }

        impl<$($generics)*> DoubleEndedIterator for $iterator {
            fn next_back(&mut self) -> Option<$item> {
                self.0.next_back()
            }
        }

        impl<$($generics)*> ExactSizeIterator for $iterator {}

        impl<$($generics)*> std::iter::FusedIterator for $iterator {}
    };
}
