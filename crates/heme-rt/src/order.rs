//! Blood ordering separates lexicographic comparison from unorderedness.
//! In particular, NaNs compare equal and last, while `unordered` still
//! identifies them and signed zero compares equal to positive zero.
use core::cmp::Ordering;

pub trait BloodOrd {
    fn blood_cmp(&self, rhs: &Self) -> Ordering;
    fn blood_unordered(&self) -> bool;
}

macro_rules! ordinary {
    ($($ty:ty),* $(,)?) => {$ (
        impl BloodOrd for $ty {
            #[inline]
            fn blood_cmp(&self, rhs: &Self) -> Ordering { self.cmp(rhs) }
            #[inline]
            fn blood_unordered(&self) -> bool { false }
        }
    )*};
}
ordinary!((), bool, i8, i16, i32, i64, u8, u16, u32, u64, str, String);

macro_rules! float {
    ($($ty:ty),* $(,)?) => {$ (
        impl BloodOrd for $ty {
            #[inline]
            fn blood_cmp(&self, rhs: &Self) -> Ordering {
                self.partial_cmp(rhs).unwrap_or_else(|| self.is_nan().cmp(&rhs.is_nan()))
            }
            #[inline]
            fn blood_unordered(&self) -> bool { self.is_nan() }
        }
    )*};
}
float!(f32, f64);

impl<T: BloodOrd> BloodOrd for [T] {
    fn blood_cmp(&self, rhs: &Self) -> Ordering {
        for (a, b) in self.iter().zip(rhs) {
            let order = a.blood_cmp(b);
            if order != Ordering::Equal {
                return order;
            }
        }
        self.len().cmp(&rhs.len())
    }
    fn blood_unordered(&self) -> bool {
        self.iter().any(BloodOrd::blood_unordered)
    }
}

impl<T: BloodOrd, const N: usize> BloodOrd for [T; N] {
    fn blood_cmp(&self, rhs: &Self) -> Ordering {
        self.as_slice().blood_cmp(rhs.as_slice())
    }
    fn blood_unordered(&self) -> bool {
        self.as_slice().blood_unordered()
    }
}

impl<T: BloodOrd> BloodOrd for Vec<T> {
    fn blood_cmp(&self, rhs: &Self) -> Ordering {
        self.as_slice().blood_cmp(rhs.as_slice())
    }
    fn blood_unordered(&self) -> bool {
        self.as_slice().blood_unordered()
    }
}

impl<T: BloodOrd> BloodOrd for Option<T> {
    fn blood_cmp(&self, rhs: &Self) -> Ordering {
        match (self, rhs) {
            (None, None) => Ordering::Equal,
            (None, Some(_)) => Ordering::Less,
            (Some(_), None) => Ordering::Greater,
            (Some(a), Some(b)) => a.blood_cmp(b),
        }
    }
    fn blood_unordered(&self) -> bool {
        self.as_ref().is_some_and(BloodOrd::blood_unordered)
    }
}

impl<T: BloodOrd, E: BloodOrd> BloodOrd for Result<T, E> {
    fn blood_cmp(&self, rhs: &Self) -> Ordering {
        match (self, rhs) {
            (Ok(a), Ok(b)) => a.blood_cmp(b),
            (Err(a), Err(b)) => a.blood_cmp(b),
            (Ok(_), Err(_)) => Ordering::Less,
            (Err(_), Ok(_)) => Ordering::Greater,
        }
    }
    fn blood_unordered(&self) -> bool {
        match self {
            Ok(a) => a.blood_unordered(),
            Err(e) => e.blood_unordered(),
        }
    }
}
